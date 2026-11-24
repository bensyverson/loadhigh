//! Review rv195's probes of 71f550d2 (a walk copies its array where the
//! rewrite cannot show nothing writes it), b21be672 (a raster entry
//! re-raising STAT) and d46532a5 (a nested union's payload).

use crate::rv114_probes::{agrees_or_is_refused, must_agree, ticks};

/// The lowered program of `source`, which must check.
fn lowered(name: &str, source: &str) -> Result<ldh_ir::lir::Program, String> {
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), source)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    let checked = ldh_check::check(&parses);
    let errs: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{:?} {}", d.code, d.message))
        .collect();
    assert!(errs.is_empty(), "{name}: checker errors {errs:?}");
    ldh_lower::lower(&checked).map_err(|e| e.to_string())
}

/// The checker's errors for `source`.
fn checker_errors(name: &str, source: &str) -> Vec<String> {
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), source)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{:?} {}", d.code, d.message))
        .collect()
}

/// A walk over a top-level `var` (Root::Global) whose body writes it
/// through an `inout` parameter the caller bound to that `var`:
/// for_arrays.rs ▸ Walked::reaches matches a global only by its own name
/// and would read in place. D-EXCLUSIVITY is what keeps it sound, in the
/// direct form (`walk(&a)` while `walk` reads `a`) and, here, one call
/// further down (`walk` forwards `&q` to the proc that walks `a`), and in
/// a record holding the walked array.
const ALIASES: [(&str, &str); 3] = [
    (
        "rv195-alias",
        r"game Rv195Alias { target: dmg, edition: 1 }
var a: u8[3] = [1, 2, 3]
var s: u16 = 0
proc walk(inout q: u8[3]) {
  s = 0
  for (i, x) in a {
    if i == 0 { q[2] +%= 10 }
    s += x as u16
  }
}
scene S {
  every frame { walk(&a) }
  loop { yield }
}
start S
",
    ),
    (
        "rv195-alias-fwd",
        r"game Rv195AliasFwd { target: dmg, edition: 1 }
var a: u8[3] = [1, 2, 3]
var s: u16 = 0
proc inner(inout r: u8[3]) {
  s = 0
  for (i, x) in a {
    if i == 0 { r[2] +%= 10 }
    s += x as u16
  }
}
proc walk(inout q: u8[3]) { inner(&q) }
scene S {
  every frame { walk(&a) }
  loop { yield }
}
start S
",
    ),
    (
        "rv195-alias-rec",
        r"game Rv195AliasRec { target: dmg, edition: 1 }
record R { xs: u8[3], n: u8 }
var g: R = R(xs: [1, 2, 3], n: 0)
var s: u16 = 0
proc walk(inout r: R) {
  s = 0
  for (i, x) in g.xs {
    if i == 0 { r.xs[2] +%= 10 }
    s += x as u16
  }
}
scene S {
  every frame { walk(&g) }
  loop { yield }
}
start S
",
    ),
];

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv195_a_global_walked_while_written_through_an_alias_is_refused_or_agrees() {
    for (name, src) in ALIASES {
        let errs = checker_errors(name, src);
        if errs.is_empty() {
            eprintln!("{name}: checks; comparing");
            must_agree(name, src, &ticks(4));
        } else {
            assert!(
                errs.iter().any(|e| e.starts_with("Exclusivity")),
                "{name}: {errs:?}"
            );
            eprintln!("{name}: refused {errs:?}");
        }
    }
}

/// A callable's local `let` array is read in place (Root::Stable): it
/// must be a copy of its value, not an alias of the `var` it was bound
/// from, which the body writes.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv195_walk_over_a_local_let_bound_from_a_written_var() {
    must_agree(
        "rv195-let",
        r"game Rv195Let { target: dmg, edition: 1 }
var a: u8[3] = [1, 2, 3]
var s: u16 = 0
proc walk() {
  let b = a
  s = 0
  for (i, x) in b {
    if i == 0 { a[2] +%= 10 }
    s += x as u16
  }
}
scene S {
  every frame { walk() }
  loop { yield }
}
start S
",
        &ticks(4),
    );
}

/// A write reached through a record field's default: the body builds a
/// record whose left-out field's default calls a proc writing the array.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv195_write_reached_through_a_record_default() {
    must_agree(
        "rv195-recdefault",
        r"game Rv195RecDefault { target: dmg, edition: 1 }
var a: u8[3] = [1, 2, 3]
var s: u16 = 0
var t: u8 = 0
proc bump() -> u8 {
  a[2] +%= 10
  return 1
}
record P { x: u8 = bump(), y: u8 }
scene S {
  every frame {
    s = 0
    for (i, x) in a {
      if i == 0 {
        let p = P(y: 2)
        t +%= p.x
      }
      s += x as u16
    }
  }
  loop { yield }
}
start S
",
        &ticks(4),
    );
}

/// A scene field array walked in a scene handler that writes it through
/// a proc taking it `inout`.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv195_scene_field_written_through_an_inout_call() {
    must_agree(
        "rv195-field",
        r"game Rv195Field { target: dmg, edition: 1 }
var s: u16 = 0
proc bump(inout q: u8[3]) { q[2] +%= 10 }
scene S {
  xs: u8[3] = [1, 2, 3]
  every frame {
    s = 0
    for (i, x) in xs {
      if i == 0 { bump(&xs) }
      s += x as u16
    }
  }
  loop { yield }
}
start S
",
        &ticks(4),
    );
}

/// Two waiting walks in one scene, one in a `par` branch each, over one
/// written array: each has its own buffer.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv195_two_waiting_walks_in_par_branches() {
    must_agree(
        "rv195-par",
        r"game Rv195Par { target: dmg, edition: 1 }
var a: u8[3] = [1, 2, 3]
var b: u8[3] = [7, 8, 9]
var s: u16 = 0
var u: u16 = 0
scene S {
  every frame {
    a[2] +%= 1
    b[0] +%= 3
  }
  loop {
    par {
      for x in a {
        s +%= x as u16
        wait 1
      }
    } with {
      for y in b {
        u +%= y as u16
        wait 2
      }
    }
  }
}
start S
",
        &ticks(16),
    );
}

/// A waiting walk in a scene whose `goto` to itself restarts the walk
/// mid-way: the buffer is taken afresh.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv195_waiting_walk_restarted_by_goto() {
    must_agree(
        "rv195-goto",
        r"game Rv195Goto { target: dmg, edition: 1 }
var a: u8[4] = [1, 2, 3, 4]
var s: u16 = 0
var n: u8 = 0
scene S {
  every frame { a[3] +%= 1 }
  loop {
    for (i, x) in a {
      s +%= x as u16
      n +%= 1
      if n % 3 == 0 { goto S }
      wait 1
    }
  }
}
start S
",
        &ticks(14),
    );
}

/// A pooled kind's handler walk that copies (no wait) runs once per slot
/// from one `emit`, each slot reusing the one buffer in turn.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv195_pooled_handler_walk_copies_per_slot() {
    must_agree(
        "rv195-poolh",
        r"game Rv195PoolH { target: dmg, edition: 1 }
var a: u8[3] = [1, 2, 3]
var s: u16 = 0
actor K 8x8 {
  on ping {
    for (i, x) in a {
      if i == 0 { a[2] +%= 5 }
      s +%= x as u16
    }
  }
  loop { yield }
}
pool ks: K[3]
scene S {
  spawn K in ks
  spawn K in ks
  spawn K in ks
  every frame { emit ping }
  loop { yield }
}
start S
",
        &ticks(5),
    );
}

/// A pooled kind's waiting walk inside a task the kind awaits: the
/// task's frame, not a buffer, holds the copy, so the refusal of a
/// pooled `await` (code.rs) is what must catch it, or it must agree.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv195_pooled_kind_awaits_a_task_with_a_waiting_walk() {
    let src = r"game Rv195PoolTask { target: dmg, edition: 1 }
var a: u8[3] = [1, 2, 3]
var s: u16 = 0
task tally() {
  for x in a {
    s +%= x as u16
    wait 1
  }
}
actor K 8x8 {
  loop { await tally() }
}
pool ks: K[2]
scene S {
  spawn K in ks
  every frame { a[2] +%= 1 }
  loop {
    wait 1
    spawn K in ks
    wait 999
  }
}
start S
";
    match lowered("rv195-pool-task", src) {
        Err(e) => eprintln!("refused: {e}"),
        Ok(_) => must_agree("rv195-pool-task", src, &ticks(12)),
    }
}

/// A walk in a pooled kind's script with no wait reads a copy in one
/// static buffer; another slot's script runs only after this one's turn
/// ends, so the shared buffer holds.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv195_pooled_script_walk_without_wait() {
    must_agree(
        "rv195-pools",
        r"game Rv195PoolS { target: dmg, edition: 1 }
var a: u8[3] = [1, 2, 3]
var s: u16 = 0
actor K 8x8 {
  n: u8 = 0
  loop {
    for (i, x) in a {
      if i == 0 { a[2] +%= n }
      s +%= x as u16
    }
    n +%= 1
    yield
  }
}
pool ks: K[3]
scene S {
  spawn K in ks
  spawn K in ks
  spawn K in ks
  loop { yield }
}
start S
",
        &ticks(5),
    );
}

/// A walk over a by-value parameter whose body writes the global the
/// caller passed: D-EXCLUSIVITY refuses the direct write ("a is written
/// by walk"), so the write here is reached only through a record field's
/// default, which the walk judges by type (Root::Param) and so copies.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv195_by_value_param_aliasing_a_global_written_through_a_default() {
    let src = r"game Rv195ByVal { target: dmg, edition: 1 }
var a: u8[3] = [1, 2, 3]
var s: u16 = 0
var t: u8 = 0
proc bump() -> u8 {
  a[2] +%= 10
  return 1
}
record P { x: u8 = bump(), y: u8 }
proc walk(xs: u8[3]) {
  s = 0
  for (i, x) in xs {
    if i == 0 {
      let p = P(y: 2)
      t +%= p.x
    }
    s += x as u16
  }
}
scene S {
  every frame { walk(a) }
  loop { yield }
}
start S
";
    let errs = checker_errors("rv195-byval", src);
    if errs.is_empty() {
        must_agree("rv195-byval", src, &ticks(4));
    } else {
        assert!(
            errs.iter().any(|e| e.starts_with("Exclusivity")),
            "{errs:?}"
        );
        eprintln!("rv195-byval refused: {errs:?}");
    }
}

/// Nine script walks over a 2 KiB array, each written by its body, need
/// nine 2 KiB buffers, 18 KiB, past WRAM: the lowering must refuse the
/// program by name, not overflow `at` (statics.rs ▸ place adds to a
/// `u16` from 0xC000, which passes 0xFFFF after 16 KiB). F2: five walks
/// are refused ("past WRAM"), nine panic in a debug build ("attempt to
/// add with overflow", statics.rs:147) and in a release `ldh build` stop
/// as "malformed LIR: wSnap0 crosses $D000", a compiler defect.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv195_snapshot_buffers_past_wram_are_refused() {
    for n in [5, 9] {
        let r = std::panic::catch_unwind(|| lowered("rv195-wram", &many_walks(n)));
        match r {
            Ok(Err(e)) => assert!(e.contains("WRAM"), "{n}: {e}"),
            Ok(Ok(_)) => panic!("{n} walks' buffers past WRAM lowered"),
            Err(_) => panic!("{n} walks: the lowering panicked"),
        }
    }
}

/// d46532a5: twin inner unions of one type at one name under two outer
/// variants, three levels (a union in a record in a union in a union),
/// an array of nested unions walked and indexed, and a scene field and
/// an actor field holding them, changing every frame.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv195_nested_union_payloads_agree() {
    must_agree(
        "rv195-nest",
        r"game Rv195Nest { target: dmg, edition: 1 }
union In { A(a: u8), B(b: u16, c: u8) }
record R { tag: u8, inner: In }
union Mid { X(r: R), Y(i: In), Z }
union Out { L(m: Mid), M(i: In, k: u8), N(m: Mid, q: u8) }
var o: Out
var os: Out[3]
var n: u8 = 0
var got: u16 = 0
actor H 8x8 {
  h: Out = .M(i: .B(b: 300, c: 4), k: 9)
  loop {
    h = os[n % 3]
    yield
  }
}
scene S {
  f: Out
  spawn H
  every frame {
    n +%= 1
    match n % 5 {
      0 => { o = .L(m: .X(r: R(tag: n, inner: .B(b: (n as u16) * 7, c: n)))) }
      1 => { o = .L(m: .Y(i: .A(a: n))) }
      2 => { o = .M(i: .B(b: 1000 + (n as u16), c: 3), k: n) }
      3 => { o = .N(m: .Y(i: .B(b: 77, c: n)), q: n) }
      _ => { o = .N(m: .X(r: R(tag: 1, inner: .A(a: n))), q: 2) }
    }
    os[n % 3] = o
    f = os[(n + 1) % 3]
    got = 0
    for v in os {
      match v {
        .L(.X(r)) => { if let .B(b, _) = r.inner { got +%= b } }
        .N(.Y(.B(b, c)), q) => { got +%= b + (c as u16) + (q as u16) }
        .M(.A(a), _) => { got +%= a as u16 }
        _ => { got +%= 1 }
      }
    }
  }
  loop { yield }
}
start S
",
        &ticks(12),
    );
}

/// The actor field of the probe above alone, set from a `var` of the
/// nested union each frame.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv195_nested_union_in_an_actor_field_agrees() {
    must_agree(
        "rv195-nest-actor",
        r"game Rv195NestActor { target: dmg, edition: 1 }
union In { A(a: u8), B(b: u16, c: u8) }
record R { tag: u8, inner: In }
union Mid { X(r: R), Y(i: In), Z }
union Out { L(m: Mid), M(i: In, k: u8), N(m: Mid, q: u8) }
var o: Out
var n: u8 = 0
actor H 8x8 {
  h: Out
  loop {
    h = o
    yield
  }
}
scene S {
  spawn H
  every frame {
    n +%= 1
    match n % 4 {
      0 => { o = .L(m: .X(r: R(tag: n, inner: .B(b: 35, c: n)))) }
      1 => { o = .L(m: .Y(i: .A(a: n))) }
      2 => { o = .N(m: .X(r: R(tag: 1, inner: .A(a: n))), q: 2) }
      _ => { o = .M(i: .B(b: 77, c: n), k: n) }
    }
  }
  loop { yield }
}
start S
",
        &ticks(10),
    );
}

/// Why the actor field diverged: an actor's fields are sorted by offset
/// (statics.rs, `lir.sort_by_key(|f| f.offset)`), so variant N's twin
/// `h.m` lands between L's `h.m` and L's `h.m.r.*`. ldh-oracle's plan
/// marked as a tag the last earlier field at a payload's tag path, which
/// was N's twin, and decode never saw L's tag. Each payload now names its
/// own tag, so the ROM's bytes decode to the variant they hold, whichever
/// order the layout lists the twins in.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv195_actor_twin_tag_order() {
    let src = r"game Rv195NestOrder { target: dmg, edition: 1 }
union In { A(a: u8), B(b: u16, c: u8) }
record R { tag: u8, inner: In }
union Mid { X(r: R), Y(i: In), Z }
union Out { L(m: Mid), M(i: In, k: u8), N(m: Mid, q: u8) }
actor H 8x8 {
  h: Out
  loop { yield }
}
scene S {
  spawn H
  loop { yield }
}
start S
";
    let lir = lowered("rv195-nest-order", src).expect("lowers");
    let layout = ldh_lower::layout_map(&lir);
    let sym: String = lir
        .memory
        .symbols
        .iter()
        .map(|s| format!("00:{:04X} {}\n", s.address, s.name))
        .collect();
    let syms = ldh_oracle::gbcli::Symbols::parse(&sym);
    let plan = ldh_oracle::gbcli::Plan::new(&layout, &syms).expect("plans");
    for (outer, extra) in [(0u8, None), (2, Some(("h.q", 2)))] {
        // `h`, `h.m` = X, `r.tag`, `r.inner` = B (b: 35, c: 5), N's `q`.
        let mut memory = std::collections::BTreeMap::new();
        for (at, v) in [
            (0xC03Eu16, outer),
            (0xC03F, 0),
            (0xC040, 7),
            (0xC041, 1),
            (0xC042, 35),
            (0xC044, 5),
            (0xC045, 2),
        ] {
            memory.insert(at, v);
        }
        let mut values: Vec<i64> = Vec::new();
        for (_, spec) in layout.fields() {
            let at = syms.resolve(&spec.address).expect("resolves");
            let width = match &spec.ty {
                ldh_ir::FieldType::Scalar(s) => s.bytes(),
                ldh_ir::FieldType::Enum(_) => 1,
            };
            values
                .extend((0..width as u16).map(|i| i64::from(*memory.get(&(at + i)).unwrap_or(&0))));
        }
        // The kind byte `$live` reads: nonzero, bit 7 clear.
        values.resize(plan.read_count(), 1);
        let rec = plan.decode(&values).expect("decodes");
        let h = &rec.actors[0].fields;
        let get = |p: &str| h.get(p).copied();
        assert_eq!(get("h"), Some(i64::from(outer)), "{h:?}");
        assert_eq!(get("h.m"), Some(0), "{h:?}");
        assert_eq!(get("h.m.r.tag"), Some(7), "{h:?}");
        assert_eq!(get("h.m.r.inner"), Some(1), "{h:?}");
        assert_eq!(get("h.m.r.inner.b"), Some(35), "{h:?}");
        assert_eq!(get("h.m.r.inner.c"), Some(5), "{h:?}");
        assert_eq!(
            extra.map(|(p, _)| get(p)),
            extra.map(|(_, v)| Some(v)),
            "{h:?}"
        );
    }
}

/// The same union in a scene field and a `var`, no actor.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv195_nested_union_in_a_var_and_scene_field_agrees() {
    must_agree(
        "rv195-nest-var",
        r"game Rv195NestVar { target: dmg, edition: 1 }
union In { A(a: u8), B(b: u16, c: u8) }
record R { tag: u8, inner: In }
union Mid { X(r: R), Y(i: In), Z }
union Out { L(m: Mid), M(i: In, k: u8), N(m: Mid, q: u8) }
var o: Out
var p: Out
var n: u8 = 0
scene S {
  f: Out
  every frame {
    f = o
    p = f
    n +%= 1
    match n % 4 {
      0 => { o = .L(m: .X(r: R(tag: n, inner: .B(b: 35, c: n)))) }
      1 => { o = .L(m: .Y(i: .A(a: n))) }
      2 => { o = .N(m: .X(r: R(tag: 1, inner: .A(a: n))), q: 2) }
      _ => { o = .M(i: .B(b: 77, c: n), k: n) }
    }
  }
  loop { yield }
}
start S
",
        &ticks(10),
    );
}

/// Fewer walks over the same 2 KiB array, whose buffers fit WRAM, must
/// build and agree (or be refused by name), not stop as a malformed LIR.
/// F1: one walk already stops at emit, "malformed LIR: wSnap0 crosses
/// $D000": snapshots.rs ▸ place keeps a buffer off a page boundary but
/// not off WRAM's halves (ldh-gb lib.rs ▸ WRAMX), which glyphs.rs and
/// sprites.rs keep their wide buffers clear of.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv195_snapshot_buffers_that_fit_wram_build() {
    must_agree("rv195-wram1", &many_walks(1), &ticks(2));
    // Two walks' 4 KiB and the 2 KiB array fit 8 KiB only if no buffer
    // wasted space below $D000; three, 8 KiB with the state, cannot. Each
    // builds and agrees or is refused by name, never a malformed LIR.
    for n in 2..=3 {
        agrees_or_is_refused(&format!("rv195-wram{n}"), &many_walks(n), &ticks(2), "WRAM");
    }
}

/// `n` script walks over a 2 KiB record array, each writing it.
fn many_walks(n: usize) -> String {
    let walk =
        "    for (i, p) in big {\n      if i == 0 { big[255].a +%= 1 }\n      s +%= p.a\n    }\n";
    format!(
        r"game Rv195Wram {{ target: dmg, edition: 1 }}
record P {{ a: u16, b: u16, c: u16, d: u16 }}
var big: P[256]
var s: u16 = 0
scene S {{
  every frame {{
{}  }}
  loop {{ yield }}
}}
start S
",
        walk.repeat(n)
    )
}

/// Plan::place chooses the field a poke writes among twins of one path
/// by the tags the record holds: an actor holding N's nested union, whose
/// `h.m.r.*` twins sit under L's tag and N's, takes the poke at N's.
#[test]
fn rv195_poke_into_an_actors_twin_nested_union_agrees() {
    must_agree(
        "rv195-nest-poke",
        r"game Rv195NestPoke { target: dmg, edition: 1 }
union In { A(a: u8), B(b: u16, c: u8) }
record R { tag: u8, inner: In }
union Mid { X(r: R), Y(i: In), Z }
union Out { L(m: Mid), M(i: In, k: u8), N(m: Mid, q: u8) }
actor H 8x8 {
  h: Out
  loop {
    h = .N(m: .X(r: R(tag: 1, inner: .B(b: 5, c: 6))), q: 2)
    loop { yield }
  }
}
scene S {
  spawn H
  loop { yield }
}
start S
",
        r#"{"ticks": 8, "keys": [], "pokes": [[3, [["actors.H[0].h.m.r.tag", 9], ["actors.H[0].h.m.r.inner.c", 33], ["actors.H[0].h.q", 7]]]]}"#,
    );
}
