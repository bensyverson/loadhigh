//! Review rv64a's probes of 63f77c7 and 74f87e0: min, max and clamp with
//! literals, own relays one width up, pools in types, `for` binders over
//! pools, test and stream seeds, and protocol and payload field types.
//! Each red probe is ignored with its finding's number.

use ldh_check::core_lang::debug::elaborated;

fn parses(files: &[(&str, &str)]) -> Vec<ldh_syntax::Parse> {
    let out: Vec<_> = files.iter().map(|(n, s)| ldh_syntax::check(n, s)).collect();
    for p in &out {
        assert!(p.errors().is_empty(), "{:?}\n{files:?}", p.errors());
    }
    out
}

/// Today's checker's errors, each `CODE [text] message | remedy`.
fn today_files(files: &[(&str, &str)]) -> Vec<String> {
    let ps = parses(files);
    ldh_check::check(&ps)
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| {
            let src = files
                .iter()
                .find(|(n, _)| *n == d.primary.file)
                .map_or("", |(_, s)| *s);
            let at = src
                .get(d.primary.start..d.primary.end)
                .unwrap_or("?")
                .trim();
            format!(
                "{} [{at}] {} | {}",
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

/// The elaborator's errors, the resolver's and desugarer's, and its
/// defects marked `DEFECT`.
fn core_files(files: &[(&str, &str)]) -> Vec<String> {
    let p = elaborated(&parses(files));
    p.diags
        .iter()
        .cloned()
        .chain(p.earlier.iter().cloned())
        .chain(p.defects.iter().map(|d| format!("DEFECT {d}")))
        .collect()
}

fn today(src: &str) -> Vec<String> {
    today_files(&[("t.ldh", src)])
}

fn core(src: &str) -> Vec<String> {
    core_files(&[("t.ldh", src)])
}

fn both(src: &str) -> String {
    format!("{src}\n  today: {:?}\n  core:  {:?}", today(src), core(src))
}

/// The cases of `srcs` that either checker refuses, or the elaborator
/// records a defect in.
fn refused_in_either(srcs: &[String]) -> Vec<String> {
    srcs.iter()
        .filter(|s| !today(s).is_empty() || !core(s).is_empty())
        .map(|s| both(s))
        .collect()
}

/// The cases of `srcs` that either checker leaves without `code`.
fn missing_in_either(code: &str, srcs: &[String]) -> Vec<String> {
    srcs.iter()
        .filter(|s| {
            !today(s).iter().any(|d| d.starts_with(code))
                || !core(s).iter().any(|d| d.starts_with(code))
        })
        .map(|s| both(s))
        .collect()
}

/// The cases of `srcs` where the two checkers' errors differ.
fn different(srcs: &[String]) -> Vec<String> {
    srcs.iter()
        .filter(|s| today(s) != core(s))
        .map(|s| both(s))
        .collect()
}

// ---- F1: own relays the wider run refuses, or whose type carries the widest --

/// A scene relaying A into B with `value`, B's handler writing `store` =
/// b, and a proc emitting `A(a)` and `B(7)`: B's literal 7 types B in step
/// 3 unless the relay's own type reaches B first (rv63 F3's shape).
fn relay(decls: &str, value: &str, a: &str, store: &str) -> String {
    format!(
        "{decls}scene S {{\n  on A(a) {{\n    yield\n    emit B({value})\n  }}\n  on B(b) {{\n    yield\n    {store} = b\n  }}\n  loop {{ yield }}\n}}\nproc p() {{\n  emit A({a})\n  emit B(7)\n}}\n"
    )
}

/// Each value has a type of its own whatever its binder (a `u16` or `i16`
/// call result, or a `u32` or `px` global read), and only one binder type
/// admits it, so no pair agrees: infer_event_own.rs asks one width up only
/// when the narrower run passed nothing, and then needs the wider run to
/// agree (`Votes::wider`: `(Some(w), None)` keeps a single answer that
/// counts for nothing alone), and counts a widest type's lone answer by
/// itself only when it does not carry that type (`lone_widest` ▸
/// `carries`). So the position waits, step 3 types B by its literal 7 as a
/// `u8`, and the elaborator refuses the relay with D-EMIT-MISMATCH (and,
/// for the `px`, B's handler with D-TYPE-MISMATCH); today's checker
/// accepts all four. Fixed by a run with the binders read as a `v2` where
/// one probe type alone gave an answer (rv64a F1).
#[test]
fn rv64a_f1_own_relays_only_one_binder_type_admits() {
    let g16 = "var w: u16 = 0\nfn g(x: u16) -> u16 {\n  return x\n}\n";
    let h16 = "var s: i16 = 0\nfn h(x: i16) -> i16 {\n  return x\n}\n";
    let srcs = [
        relay(g16, "if a > 300 { g(a) } else { w }", "500", "w"),
        relay(h16, "if a > -200 { h(a) } else { s }", "-300", "s"),
        relay(
            "var k: u32 = 0\n",
            "if a > 3000000000 { k } else { k }",
            "3000000001",
            "k",
        ),
        relay(
            "var q: px = 0.0\n",
            "if a > 200.5 { q } else { q }",
            "250.5",
            "q",
        ),
    ];
    let bad = refused_in_either(&srcs);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Controls that hold today: the call alone (`g(a)`, settled by the first
/// pair) and a `u32` own value the `i32` run also gives.
#[test]
fn rv64a_f1_controls() {
    let g16 = "var w: u16 = 0\nfn g(x: u16) -> u16 {\n  return x\n}\n";
    let srcs = [
        relay(g16, "g(a)", "500", "w"),
        relay(
            "var k: u32 = 0\n",
            "if a > 70000 { k } else { k }",
            "80000",
            "k",
        ),
    ];
    let bad = refused_in_either(&srcs);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// F1's fixer: the same at the narrower type of a pair, whose wider type
/// refuses the value (`gf` takes an `fx`, so the `px` run passes nothing):
/// one answer, an `fx`, which only an `fx` binder gives. B's literal 1
/// types B a `u8` in step 3 unless the relay's `fx` reaches B first.
#[test]
fn rv64a_f1_own_relay_only_the_narrower_type_of_a_pair_admits() {
    let gf = "var v: fx = 0.0\nfn gf(x: fx) -> fx {\n  return x\n}\n";
    let src = relay(gf, "if a > 0.5 { gf(a) } else { v }", "0.75", "v").replace("B(7)", "B(1)");
    let bad = refused_in_either(&[src]);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A ring of `n` actors, each relaying its event into the next with an own
/// value only a `u16` binder admits, so every handler runs every pair, one
/// width up and as a `v2` (infer_event_own.rs).
fn v2_own_ring(n: usize) -> String {
    let mut s = String::from("var w: u16 = 0\nfn g(x: u16) -> u16 {\n  return x\n}\n");
    for i in 0..n {
        let to = (i + 1) % n;
        s.push_str(&format!(
            "actor K{i} 8x8 {{\n  on E{i}(v) {{\n    yield\n    emit E{to}(if v > 300 {{ g(v) }} else {{ w }})\n  }}\n  loop {{ yield }}\n}}\n"
        ));
    }
    s.push_str("proc p() {\n  emit E0(500)\n}\n");
    s
}

/// F1's fix runs a handler at most nine more times, so a ring of own
/// relays that each need the run as a `v2` stays linear.
#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_rv64a_own_relays_read_as_v2_stay_linear() {
    let time = |n: usize| {
        let src = v2_own_ring(n);
        let t = std::time::Instant::now();
        let c = core(&src);
        let secs = t.elapsed().as_secs_f64();
        assert!(c.is_empty(), "{:?}", &c[..c.len().min(3)]);
        secs
    };
    let (small, large) = (time(250), time(1000));
    eprintln!("v2 own ring: 250 {small:.3}s, 1000 {large:.3}s");
    assert!(large / small < 8.0, "250 {small:.3}s, 1000 {large:.3}s");
}

// ---- F2: an integer literal beside fx or px in min, max and clamp -------------

/// 04 ▸ 6: one type for every argument, and D-LITERAL-RANGE at a literal
/// argument that type does not hold. 200 is no `fx` and 40000 no `px`
/// (`p + 40000` is refused in both). one_type_args.rs's literal loop
/// (lines 88-103) has arms for an integer type beside an integer literal
/// and a fixed-point type beside a fixed-point literal, none for a
/// fixed-point type beside an integer literal, so today's checker accepts
/// each; the elaborator refuses each, and ldh-interp stops the run ("a
/// literal its type cannot hold, which the checker refuses"; rv64a_probes
/// there). Fixed by that arm (one_type_args.rs).
#[test]
fn rv64a_f2_integer_literal_beside_fixed_point_is_refused_in_both() {
    let srcs: Vec<String> = [
        "f = max(f, 200)",
        "f = clamp(f, 200, f)",
        "p = max(p, 40000)",
        "p = max(f, 40000, p)",
        "p = clamp(f, -40000, p)",
        "p = max(p, 32768, p)",
    ]
    .iter()
    .map(|s| format!("var f: fx = 0.0\nvar p: px = 0.0\nproc q() {{\n  {s}\n}}\n"))
    .collect();
    let bad = missing_in_either("D-LITERAL-RANGE", &srcs);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

// ---- F3: the elaborator's words for min, max and clamp's literals -------------

/// The two checkers word these differently. A px literal out of range in
/// min_max_n.rs (n-ary) and clamp_literals keeps the catalog's remedy "use
/// px, or a smaller value", which names the type it already is (two
/// arguments and today's checker say "use a value px holds"); a clamp's
/// integer literal is "an argument of max", the call the desugarer made
/// (clamp_literals leaves integers to the pairs, "which word its refusals
/// already"); and the elaborator reports every literal out of range where
/// today's checker reports the first. Fixed by min_max_n.rs ▸
/// fit_arguments, which n-ary calls and a clamp's literals share.
#[test]
fn rv64a_f3_literal_refusals_in_min_max_clamp_are_worded_alike() {
    let srcs: Vec<String> = [
        "p = max(f, 40000.0, p)",
        "p = clamp(f, 33000.5, p)",
        "x = clamp(x, 300, 255)",
        "p = max(f, 200.5, 300.5)",
        "x = max(x, 300, 400)",
    ]
    .iter()
    .map(|s| format!("var x: u8 = 0\nvar f: fx = 0.0\nvar p: px = 0.0\nproc q() {{\n  {s}\n}}\n"))
    .collect();
    let bad = different(&srcs);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// F2's and F3's fixers: F2's refusals, and their neighbors at a clamp's
/// integer literals and an `if` argument, worded alike in both: `px`'s
/// remedy names a value it holds, a negative literal beside a `u8` names
/// the type holding both, a fixed-point literal beside a `u8` clamp is
/// D-MIXED-TYPES, and only the first literal out of range is reported.
#[test]
fn rv64a_f2_f3_neighbors_are_worded_alike() {
    let srcs: Vec<String> = [
        "f = max(f, 200)",
        "f = clamp(f, 200, f)",
        "p = max(p, 40000)",
        "p = max(f, 40000, p)",
        "p = clamp(f, -40000, p)",
        "p = max(p, 32768, p)",
        "p = max(f, 40000, 50000)",
        "f = min(f, 300, 200.5)",
        "x = clamp(x, -1, 5)",
        "x = clamp(x, 1, 300)",
        "x = clamp(x, 300, 400)",
        "x = clamp(x, 1.5, 5)",
        "x = min(x, 1, 300)",
        "p = max(f, if f > 0.0 { 40000 } else { 1 }, p)",
        "p = max(p, if f > 0.0 { 40000.5 } else { 1.0 })",
        "p = p + (if f > 0.0 { 40000.5 } else { 1.0 })",
        "p += 40000.5",
        "p = 40000.5",
    ]
    .iter()
    .map(|s| format!("var x: u8 = 0\nvar f: fx = 0.0\nvar p: px = 0.0\nproc q() {{\n  {s}\n}}\n"))
    .collect();
    let bad = different(&srcs);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

// ---- F4: a pool passed as an event's value ------------------------------------

const ROCK: &str = "actor Rock 8x8 {\n  hp: u8 = 1\n}\npool rocks: Rock[2]\n";

/// 03 ▸ Pool parameters: "`pool P` is a parameter's type only ... so a
/// pool value never outlives the call it was passed to"; Revision 123: a
/// local whose inferred type is a pool is refused, the rule being where a
/// pool can live. An `emit` queues its values past the call, and the
/// handler's binder keeps them, yet both checkers accept a pool, a pool
/// parameter or an array of pools as an event's value, and the handler
/// walks and kills through it. Ruled refused (rulings ▸ Seventy-fifth
/// round 1) and built in both (pool_param.rs, elab/pool_params.rs).
#[test]
fn rv64a_f4_a_pool_as_an_events_value_is_refused() {
    let handler = "scene S {\n  on E(r) {\n    yield\n    for b in r {\n      kill b\n    }\n  }\n  loop { yield }\n}\n";
    let srcs: Vec<String> = [
        "proc q() {\n  emit E(rocks)\n}\n",
        "proc q(into: pool Rock) {\n  emit E(into)\n}\n",
    ]
    .iter()
    .map(|e| format!("{ROCK}{handler}{e}"))
    .chain(std::iter::once(format!(
        "{ROCK}scene S {{\n  on E(r) {{\n    yield\n  }}\n  loop {{ yield }}\n}}\nproc q() {{\n  emit E([rocks, rocks])\n}}\n"
    )))
    .collect();
    let bad = missing_in_either("D-POOL-TYPE-PLACE", &srcs);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// F4's builder: the refusal reads alike in both, once, at the value, its
/// place `value N of emit E`: a pool as the second value, an optional's
/// or a ring's pools, and an event whose handler only binds it. A member
/// of the pool, an actor reference, is no pool and stays clean.
#[test]
fn rv64a_f4_a_pool_as_an_events_value_reads_alike_once() {
    let handler2 = "scene S {\n  on E(n, r) {\n    yield\n  }\n  loop { yield }\n}\n";
    let handler1 = "scene S {\n  on E(r) {\n    yield\n  }\n  loop { yield }\n}\n";
    let srcs: Vec<String> = [
        format!("{ROCK}{handler2}proc q() {{\n  emit E(1, rocks)\n}}\n"),
        format!("{ROCK}{handler1}proc q(into: pool Rock) {{\n  emit E(into)\n}}\n"),
        format!("{ROCK}{handler1}proc q() {{\n  emit E([[rocks]])\n}}\n"),
    ]
    .to_vec();
    let bad: Vec<String> = srcs
        .iter()
        .filter(|s| {
            let (t, c) = (today(s), core(s));
            t != c
                || t.len() != 1
                || !t[0].starts_with("D-POOL-TYPE-PLACE")
                || !t[0].contains("value ")
        })
        .map(|s| both(s))
        .collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    let member = format!(
        "{ROCK}scene S {{\n  on E(r) {{\n    yield\n    kill r\n  }}\n  loop {{ yield }}\n}}\nproc q() {{\n  for b in rocks {{\n    emit E(b)\n  }}\n}}\n"
    );
    let bad = refused_in_either(&[member]);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

// ---- F5: a member type of a declaration that has no such member ---------------

/// symbols.rs ▸ resolve_type (the `path.len() > 1` branch) checks only a
/// dotted type's head: `foes.Nope`, `R.Index` and `tb.Nope` type Unknown
/// and pass. Both checkers accept them as a `var`'s type; as a record's,
/// a protocol's or a union payload's field today's checker accepts them
/// and the elaborator records a defect ("a field with no type"). 74f87e0
/// says an unknown type in a protocol field or a payload is D-UNKNOWN-NAME
/// in both. Fixed in symbols.rs, which both checkers resolve through.
#[test]
fn rv64a_f5_a_dotted_type_naming_no_member_is_unknown() {
    let decls =
        "record R { k: u8 }\nvar foes: u8[4] = [1, 2, 3, 4]\ntable tb: R (k) {\n  ONE: 1\n}\n";
    let mut srcs = Vec::new();
    for t in ["foes.Nope", "R.Index", "tb.Nope"] {
        srcs.push(format!("{decls}var q: {t} = 0\n"));
        srcs.push(format!("{decls}record Q {{ e: {t} }}\n"));
        srcs.push(format!("{decls}protocol P {{\n  e: {t}\n}}\n"));
        srcs.push(format!("{decls}union U {{ V(e: {t}), W }}\n"));
    }
    let bad = missing_in_either("D-UNKNOWN-NAME", &srcs);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

const F5_DECLS: &str = "record R { k: u8 }\nvar foes: u8[4] = [1, 2, 3, 4]\nvar n: u8 = 0\ntable tb: R (k) {\n  ONE: 1\n}\ntiles forest (grass, tree)\nactor Rock 8x8 {\n  hp: u8 = 1\n}\npool rocks: Rock[2]\n";

/// F5's fixer: every other place a written type stands, and other heads
/// with no such member (a scalar global's `Index`, a tileset's, a kind's,
/// a dotted type three deep), give D-UNKNOWN-NAME worded alike in both,
/// once.
#[test]
fn rv64a_f5_every_place_a_dotted_type_stands_is_refused_alike() {
    let mut srcs = Vec::new();
    for t in [
        "foes.Nope",
        "R.Index",
        "n.Index",
        "forest.Index",
        "Rock.Index",
        "foes.Index.X",
    ] {
        srcs.push(format!("{F5_DECLS}var q: {t}[2] = [0, 0]\n"));
        srcs.push(format!("{F5_DECLS}var q: {t}? = none\n"));
        srcs.push(format!("{F5_DECLS}proc f(i: {t}) {{\n}}\n"));
        srcs.push(format!("{F5_DECLS}fn f() -> {t} {{\n  return 0\n}}\n"));
        srcs.push(format!("{F5_DECLS}proc f() {{\n  let l: {t} = 0\n}}\n"));
        srcs.push(format!("{F5_DECLS}proc f() {{\n  n = 1 as {t}\n}}\n"));
        srcs.push(format!("{F5_DECLS}actor A 8x8 {{\n  e: {t} = 0\n}}\n"));
        srcs.push(format!(
            "{F5_DECLS}scene S {{\n  var e: {t} = 0\n  loop {{ yield }}\n}}\n"
        ));
    }
    let bad: Vec<String> = srcs
        .iter()
        .filter(|s| {
            let (t, c) = (today(s), core(s));
            t != c || t.iter().filter(|d| d.starts_with("D-UNKNOWN-NAME")).count() != 1
        })
        .map(|s| both(s))
        .collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Controls for F5's fix: a dotted type that names a member stays typed
/// (an array's index, a table's row, a tileset's tile kind and map, the
/// index of an array declared after the type that names it), and a member
/// of a module ldh-std does not embed stays unknown unreported. `tb.Index`
/// (a table) and `rocks.Index` (a pool), whose standing as types is not
/// settled, type Unknown and are named unknown by neither checker. As a
/// `var`'s type each was accepted, the global typed by its value; since
/// review rv76 F3 (part 12 Revision 71) the declaration is the checker's
/// gap, D-CHECKER-GAP its one report, as a record's field of either is.
#[test]
fn rv64a_f5_controls_members_that_exist_stay_typed() {
    let srcs: Vec<String> = [
        "var q: foes.Index = 0\n",
        "var q: tb.Row = tb.ONE\n",
        "var q: forest.Tile = forest.grass\n",
        "var q: later.Index = 0\nvar later: u8[3] = [1, 2, 3]\n",
    ]
    .iter()
    .map(|s| format!("{F5_DECLS}{s}"))
    .collect();
    let bad = refused_in_either(&srcs);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    for s in ["var q: tb.Index = 0\n", "var q: rocks.Index = 0\n"] {
        let src = format!("{F5_DECLS}{s}");
        let t = today(&src);
        assert!(
            t.len() == 1 && t[0].starts_with("D-CHECKER-GAP"),
            "{}",
            both(&src)
        );
    }
    // The elaborator records a defect for the parameter of an opaque
    // module's type, as it did before; neither names it unknown.
    let opaque = format!("{F5_DECLS}use std.topdown\nproc f(c: topdown.Cell) {{\n}}\n");
    let named = |ds: Vec<String>| ds.iter().any(|d| d.starts_with("D-UNKNOWN-NAME"));
    assert!(
        !named(today(&opaque)) && !named(core(&opaque)),
        "{}",
        both(&opaque)
    );
}
