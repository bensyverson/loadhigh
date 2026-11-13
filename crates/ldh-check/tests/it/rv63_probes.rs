//! Review rv63's probes of d8ffb3b, f02b210, 73dc449 and df39c0e: pools in
//! written fields and kept values, `none` as an operand, own-typed relays
//! of literals only a wide binder holds, `max` of `fx` and `px`, a test's
//! and a stream's seeds past their range, and types written in protocol
//! fields and union payloads. Each red probe is ignored with its finding's
//! number; the unignored ones are controls that hold today.

use ldh_check::core_lang::debug::elaborated;

fn parses(files: &[(&str, &str)]) -> Vec<ldh_syntax::Parse> {
    let out: Vec<_> = files.iter().map(|(n, s)| ldh_syntax::check(n, s)).collect();
    for p in &out {
        assert!(p.errors().is_empty(), "{:?}\n{files:?}", p.errors());
    }
    out
}

/// Today's checker's errors, each `CODE [text] message | remedy`, the
/// elaborator probe's format.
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

/// The cases of `srcs` that either checker refuses, or the elaborator
/// records a defect in.
fn refused_in_either(srcs: &[String]) -> Vec<String> {
    srcs.iter()
        .filter(|s| !today(s).is_empty() || !core(s).is_empty())
        .map(|s| both(s))
        .collect()
}

const GAME: &str = "game G { target: dmg, edition: 1 }\n";
const ROCK: &str = "actor Rock 8x8 {\n  hp: u8 = 1\n}\npool rocks: Rock[2]\n";

// ---- F1: an array of pools written as a field, a payload or a result --------

/// `pool Rock[2]` keeps pools as surely as `pool Rock` does (03 ▸ Pool
/// parameters; Revision 130: "the rule being where a pool can live"), but
/// both checkers judge only the written shape `pool P` (pool_param.rs ▸
/// written_pool), so the array spelling passed everywhere. Fixed (leaf
/// `4xjnId`).
#[test]
fn rv63_f1_a_pool_array_written_as_a_field_or_result_is_refused() {
    let srcs: Vec<String> = [
        "actor Ship 8x8 {\n  targets: pool Rock[2]\n}\n",
        "scene Main {\n  targets: pool Rock[2]\n}\n",
        "record Aim { targets: pool Rock[2] }\n",
        "protocol Hit {\n  hp: pool Rock[2]\n}\n",
        "union U { A(x: pool Rock[2]), B }\n",
        "fn f(into: pool Rock) -> pool Rock[2] {\n  return [into, into]\n}\n",
    ]
    .iter()
    .map(|b| format!("{ROCK}{b}"))
    .collect();
    let bad = missing_in_either("D-POOL-TYPE-PLACE", &srcs);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

// ---- F2: max of fx and px holds its literals to px ----------------------------

/// 04 ▸ 6: "min, max and clamp take one type for every argument, literals
/// adapting, ... (fx with px is px)". `max(f, 200.5, p)` is one px call,
/// and 200.5 fits px; today's checker holds the literal to the first typed
/// argument's type, fx, and refuses it, while the elaborator accepts it.
#[test]
fn rv63_f2_max_of_fx_and_px_holds_literals_to_px() {
    let srcs: Vec<String> = [
        "p = max(f, 200.5, p)",
        "p = max(200.5, f, p)",
        "p = max(f, p, 200.5)",
        "p = min(f, -200.5, p)",
        "p = clamp(f, 200.5, p + 300.0)",
        // The fixer's additions: two literals before the px (the brief's
        // known difference), an `if` of literals, the px between them.
        "p = clamp(200, 1.5, p)",
        "p = clamp(f, -200.5, p)",
        "p = max(f, if f > 0.0 { 200.5 } else { 1.0 }, p)",
        "p = max(f, f, p, -300.25)",
    ]
    .iter()
    .map(|s| format!("var f: fx = 0.0\nvar p: px = 0.0\nproc q() {{\n  {s}\n}}\n"))
    .collect();
    let bad = refused_in_either(&srcs);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Controls: the px argument first is accepted, and an fx call alone holds
/// the literal to fx in both.
#[test]
fn rv63_f2_controls_px_first_and_fx_alone() {
    let ok = "var f: fx = 0.0\nvar p: px = 0.0\nproc q() {\n  p = max(p, 200.5, f)\n}\n";
    assert!(
        refused_in_either(&[ok.to_owned()]).is_empty(),
        "{}",
        both(ok)
    );
    let fx_alone = "var f: fx = 0.0\nvar p: px = 0.0\nproc q() {\n  p = max(f, 200.5)\n}\n";
    assert!(
        missing_in_either("D-LITERAL-RANGE", &[fx_alone.to_owned()]).is_empty(),
        "{}",
        both(fx_alone)
    );
}

// ---- F3: own-typed relays of literals only one wide binder type holds --------

/// rv61_fixes.rs's relay: a scene relaying A into B with `value`, B's
/// handler writing `w` (a `u16`), and a proc emitting `A(a)` and `B(b)`,
/// after core_elab_stmts's DECLS.
fn relay(value: &str, a: &str, b: &str) -> String {
    format!(
        "{}scene S {{\n  on A(a) {{\n    yield\n    emit B({value})\n  }}\n  on B(b) {{\n    yield\n    w = b\n  }}\n  loop {{ yield }}\n}}\nproc p() {{\n  emit A({a})\n  emit B({b})\n}}\n",
        super::core_elab_stmts::DECLS
    )
}

/// rv61 F1 again, for a literal only the wide member of one probe pair
/// holds: `a > 200.5` and `a > -200.5` (px alone), `a > 40000` (u16
/// alone). Each pair gives at most one answer, only one pair gives any,
/// and Votes::verdict needs two agreeing single answers
/// (infer_event_own.rs), so B's own `u16` is lost and step 3 types B by
/// its literal 7: the elaborator refuses with D-EMIT-MISMATCH, today's
/// checker accepts.
#[test]
fn rv63_f3_own_relays_of_literals_only_one_wide_type_holds() {
    let srcs: Vec<String> = [
        ("if a > 200.5 { 1 } else { 300 }", "250.5", "7"),
        ("if a > -200.5 { 1 } else { 300 }", "-250.5", "7"),
        ("if a > 40000 { 1 } else { 300 }", "50000", "7"),
        ("if a > 200.5 { w } else { w }", "250.5", "1"),
        ("if a > 40000 { w } else { w }", "50000", "1"),
    ]
    .iter()
    .map(|(v, a, b)| relay(v, a, b))
    .collect();
    let bad = refused_in_either(&srcs);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Controls: literals two pairs hold (`-129` in i16 and px) and rv61's own
/// cases stay clean.
#[test]
fn rv63_f3_controls_literals_two_pairs_hold() {
    let srcs: Vec<String> = [
        ("if a > -129 { 1 } else { 300 }", "-130", "7"),
        ("if a > 0.25 { 1 } else { 300 }", "0.5", "7"),
    ]
    .iter()
    .map(|(v, a, b)| relay(v, a, b))
    .collect();
    let bad = refused_in_either(&srcs);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Controls for F3's fix: a value that follows its binder and that only the
/// wide type of one pair allows still waits for its binder. `a + 40000`
/// with a `u32` binder is a `u32` (it would be a `u16` were the `u16`
/// probe's lone answer taken), and `a * 200.5` with a `v2` binder is a
/// `v2` (the `px` probe's answer is a `px`): both stay clean.
#[test]
fn rv63_f3_controls_values_that_follow_their_binder_wait_for_it() {
    let follow = |decl: &str, value: &str, a: &str, store: &str| {
        format!(
            "{decl}scene S {{\n  on A(a) {{\n    yield\n    emit B({value})\n  }}\n  on B(b) {{\n    yield\n    {store} = b\n  }}\n  loop {{ yield }}\n}}\nproc p() {{\n  emit A({a})\n}}\n"
        )
    };
    let srcs = [
        follow("var k: u32 = 0\n", "a + 40000", "70000", "k"),
        follow("var q: v2 = (0, 0)\n", "a * 200.5", "q", "q"),
        follow("var q: v2 = (0, 0)\n", "[a * 200.5, a][0]", "q", "q"),
    ];
    let bad = refused_in_either(&srcs);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// F3 one width further, found by its fixer: a literal only `u32` or
/// `i32` holds leaves no answer in any pair, so the elaborator refused as
/// in F3 until a family's widest type was asked too.
#[test]
fn rv63_f3_own_relays_of_literals_only_u32_or_i32_holds() {
    let srcs: Vec<String> = [
        ("if a > 70000 { 1 } else { 300 }", "80000", "7"),
        ("if a > -40000 { 1 } else { 300 }", "-50000", "7"),
        ("if a > 70000 { w } else { w }", "80000", "1"),
    ]
    .iter()
    .map(|(v, a, b)| relay(v, a, b))
    .collect();
    let bad = refused_in_either(&srcs);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A ring of `n` actors, each relaying its event into the next with an own
/// value only the `u16` probe holds, so every handler runs one width up
/// too (infer_event_own.rs).
fn wide_own_ring(n: usize) -> String {
    let mut s = String::from("var w: u16 = 0\n");
    for i in 0..n {
        let to = (i + 1) % n;
        s.push_str(&format!(
            "actor K{i} 8x8 {{\n  on E{i}(v) {{\n    yield\n    emit E{to}(if v > 40000 {{ w }} else {{ w }})\n  }}\n  loop {{ yield }}\n}}\n"
        ));
    }
    s.push_str("proc p() {\n  emit E0(50000)\n}\n");
    s
}

/// F3's fix runs a handler at most eight more times (nine since rv64a F1's
/// run as a `v2`, which rv64a_probes times), so a ring of own
/// relays that each need the run one width up stays linear.
#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_rv63_own_relays_one_width_up_stay_linear() {
    let time = |n: usize| {
        let src = wide_own_ring(n);
        let t = std::time::Instant::now();
        let c = core(&src);
        let secs = t.elapsed().as_secs_f64();
        assert!(c.is_empty(), "{:?}", &c[..c.len().min(3)]);
        secs
    };
    let (small, large) = (time(250), time(1000));
    eprintln!("own ring: 250 {small:.3}s, 1000 {large:.3}s");
    assert!(large / small < 8.0, "250 {small:.3}s, 1000 {large:.3}s");
}

// ---- F4: none beside a value that is no number --------------------------------

const PARTNERS: &str = "tiles forest (grass, tree)\nmap lv cell 8 ram tiles forest legend { '.': grass } \"\"\"\n.\n\"\"\"\nsprite hero 8x8 (f0, f1) {\n  run: [f0, f1] every 8\n}\nrecord R { k: u8 }\nunion U { A, B(k: u8) }\nenum Mode { on_, off_ }\nvar n: u8 = 0\nvar b: bool = false\nvar t: forest.Tile = forest.grass\nvar m: forest.Map = lv\nvar d: Dir = Dir.up\nvar r: R = R(k: 1)\nvar u: U = U.A\nvar e: Mode = Mode.on_\nvar a: u8[2] = [1, 2]\nvar f: fx = 0.0\nvar s: i8 = 0\nvar p: v2 = (1, 2)\n";

/// Where `none` beside a known value that is no optional gives different
/// diagnostics in the two checkers.
fn none_differences(stmts: &[&str]) -> Vec<String> {
    stmts
        .iter()
        .filter_map(|stmt| {
            let src = format!("{PARTNERS}proc q() {{\n  {stmt}\n}}\n");
            let (t, c) = (today(&src), core(&src));
            (t != c || t.is_empty()).then(|| format!("{stmt}\n  today: {t:?}\n  core:  {c:?}"))
        })
        .collect()
}

/// 73dc449 says `n == none` is refused in today's checker "worded as the
/// elaborator words" it, and 08 Revision 119 lists the comparison row.
/// That holds for a number partner only: beside a bool, an enum, `Dir`, a
/// record, a union, text, an array, a vector, a tile kind, a map or an
/// animation, today's checker gives D-TYPE-MISMATCH ("expected bool in a
/// comparison with b") and the elaborator D-ANNOTATION-NEEDED with the
/// remedy `write the type: let w: Walker? = none`, which names a kind the
/// program never declared and cannot be followed for a `bool`. Beside a
/// union today's checker also gives D-UNION-EQUALITY, two errors to one.
#[test]
fn rv63_f4_none_beside_a_non_number_is_refused_alike() {
    let out = none_differences(&[
        "b = b == none",
        "b = none != b",
        "b = true == none",
        "b = d == none",
        "b = Dir.up == none",
        "b = e == none",
        "b = r == none",
        "b = R(k: 1) == none",
        "b = u == none",
        "b = \"hi\" == none",
        "b = a == none",
        "b = p == none",
        "b = t == none",
        "b = forest.grass == none",
        "b = m == none",
        "b = lv == none",
        "b = hero.run == none",
    ]);
    assert!(out.is_empty(), "{}", out.join("\n"));
}

/// Controls: beside a number the two agree, as none_operands.rs pins.
#[test]
fn rv63_f4_controls_none_beside_a_number_agrees() {
    let out = none_differences(&["b = n == none", "b = f == none", "b = s < none"]);
    assert!(out.is_empty(), "{}", out.join("\n"));
}

// ---- F5: none on the left of a shift, none beside none ------------------------

const NONE_HEAD: &str = "var n: u8 = 0\nvar b: bool = false\n";

/// none_operand.rs leaves `none << n` and `none == none` "to the
/// elaborator, which asks for an annotation there", so the default build,
/// whose `ldh check` is today's checker, accepts both; and the
/// elaborator's words for the shift are wrong: "none << n shifts a
/// fixed-point literal, whose raw bits depend on its type | write the
/// literal's type: (none as fx) << n", which describes no literal here and
/// gives a remedy that is itself refused.
#[test]
fn rv63_f5_none_shifted_or_beside_none_is_refused_in_both_with_true_words() {
    let mut bad = Vec::new();
    for stmt in [
        "n = none << n",
        "n = none >> n",
        "b = none == none",
        "n = none + none",
    ] {
        let src = format!("{NONE_HEAD}proc q() {{\n  {stmt}\n}}\n");
        let (t, c) = (today(&src), core(&src));
        if t.is_empty() || c.is_empty() || c.iter().any(|d| d.contains("fixed-point literal")) {
            bad.push(both(&src));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

// ---- F6: none beside a literal, or a shift's count ----------------------------

/// `3 + none`: today's checker names the literal as the expected type
/// ("expected 3 in operand of +", "expected -1 in a comparison with -1",
/// remedy "write a value of 3"), the elaborator gives D-ANNOTATION-NEEDED
/// with the `Walker?` remedy. And `n << none`'s remedy is 08's "convert it
/// (as), or change the declaration", which cannot be followed for the same
/// reason 73dc449 gave `&&` its own: no `as` turns `none` into a number.
#[test]
fn rv63_f6_none_beside_a_literal_or_as_a_count_has_followable_words() {
    let mut bad = Vec::new();
    for stmt in ["n = 3 + none", "b = 3 == none", "b = -1 == none"] {
        let src = format!("{NONE_HEAD}proc q() {{\n  {stmt}\n}}\n");
        let (t, c) = (today(&src), core(&src));
        if t != c
            || t.iter()
                .any(|d| d.contains("expected 3") || d.contains("expected -1"))
        {
            bad.push(both(&src));
        }
    }
    let shift = format!("{NONE_HEAD}proc q() {{\n  n = n << none\n}}\n");
    if today(&shift).iter().any(|d| d.contains("convert it (as)")) {
        bad.push(both(&shift));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

// ---- F7: none reaching an operand through an if, or after ?? ------------------

/// `n + (if b { none } else { none })`: the elaborator refuses each `none`
/// (D-TYPE-MISMATCH, `expected u8 in operand of +`), today's checker,
/// which looks for the literal `none` itself (none_operand.rs ▸ unparen),
/// gives nothing. `n = h?.hp ?? none` likewise: the elaborator gives
/// D-OPTIONAL-RESULT, today's checker nothing.
#[test]
fn rv63_f7_none_through_an_if_or_a_default_is_refused_in_today() {
    let head = "actor Rock 8x8 {\n  hp: u8 = 1\n}\nvar n: u8 = 0\nvar b: bool = false\nvar h: Rock? = none\n";
    let mut bad = Vec::new();
    for stmt in ["n = n + (if b { none } else { none })", "n = h?.hp ?? none"] {
        let src = format!("{head}proc q() {{\n  {stmt}\n}}\n");
        if today(&src).is_empty() || core(&src).is_empty() {
            bad.push(both(&src));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

// ---- F8: a for binder over an array of pools ----------------------------------

/// `for x in [into, into]` binds `x` to a pool on each turn, a local
/// whose type is a pool (03 ▸ Pool parameters, Revision 130), and neither
/// checker refused it; `let a = [into, into]` is refused in both. Fixed
/// (leaf `4xjnId`).
#[test]
fn rv63_f8_a_for_binder_over_pools_is_refused() {
    let src = format!("{ROCK}proc q(into: pool Rock) {{\n  for x in [into, rocks] {{\n  }}\n}}\n");
    let bad = missing_in_either("D-POOL-TYPE-PLACE", &[src]);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

// ---- F9: a seed past i64, and a stream's seed past u16 ------------------------

/// 73dc449 made `seed 65536` D-LITERAL-RANGE in both, but a seed past i64
/// fails crate::expr::parse_int, and test_seeds.rs returns None for it, so
/// today's checker accepts it and the elaborator records a defect ("a
/// part dropped with no diagnostic"). `rng bag seeded 70000` was never
/// judged: today's checker accepts it, the elaborator records a defect.
/// Fixed (leaf `4xjnId`).
#[test]
fn rv63_f9_seeds_past_their_range_are_literal_range_in_both() {
    let srcs = [
        format!("{GAME}test T \"t\" {{\n  seed 99999999999999999999\n  tick 1\n}}\n"),
        format!("{GAME}rng bag seeded 70000\n"),
        format!("{GAME}rng bag seeded 99999999999999999999\n"),
    ];
    let bad = missing_in_either("D-LITERAL-RANGE", &srcs);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Control: 73dc449's own case.
#[test]
fn rv63_f9_control_a_seed_just_past_u16() {
    let src = format!("{GAME}test T \"t\" {{\n  seed 65536\n  tick 1\n}}\n");
    let bad = missing_in_either("D-LITERAL-RANGE", &[src]);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

// ---- F10: types written in protocol fields and union payloads -----------------

/// A protocol's field or a union payload written with a type nothing
/// declares (`Nope`), or with `sound.Env` in a file without `use
/// std.sound` (rulings ▸ Seventieth round 1: `use` is per file), is
/// accepted by today's checker; the elaborator records a defect for
/// `Nope` ("a field with no type") and nothing for `sound.Env`.
/// decl_types.rs ▸ declared_types skipped both kinds of item. Fixed (leaf
/// `4xjnId`).
#[test]
fn rv63_f10_types_in_protocol_fields_and_payloads_are_resolved() {
    let mut bad = Vec::new();
    for body in [
        "protocol P {\n  e: Nope\n}\n",
        "union U { V(e: Nope), W }\n",
    ] {
        let src = format!("{GAME}{body}");
        if !today(&src).iter().any(|d| d.starts_with("D-UNKNOWN-NAME"))
            || !core(&src).iter().any(|d| d.starts_with("D-UNKNOWN-NAME"))
        {
            bad.push(both(&src));
        }
    }
    for body in [
        "protocol P {\n  e: sound.Env\n}\n",
        "union U { V(e: sound.Env), W }\n",
    ] {
        let a = format!("{GAME}use std.sound\n");
        let files = [("a.ldh", a.as_str()), ("b.ldh", body)];
        let (t, c) = (today_files(&files), core_files(&files));
        if !t.iter().any(|d| d.starts_with("D-UNKNOWN-NAME"))
            || !c.iter().any(|d| d.starts_with("D-UNKNOWN-NAME"))
        {
            bad.push(format!("{body}\n  today: {t:?}\n  core:  {c:?}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Fixed (leaf `4xjnId`): a protocol's field and a union's payload field
/// are resolved as a record's are, so a `let` field, an array of an
/// unknown type and a type written `T?` on a value type (D-OPTIONAL-VALUE,
/// which today's checker now reaches there) give one diagnostic, alike.
#[test]
fn rv63_f10_member_types_have_the_records_words_in_both() {
    let unknown = "D-UNKNOWN-NAME [Nope] Nope is not declared | declare it, or fix the spelling";
    let optional = "D-OPTIONAL-VALUE [u8?] u8? is not a type; only actor references and Dir are optional | use a union or a sentinel";
    for (body, want) in [
        ("protocol P {\n  let e: Nope\n}\n", unknown),
        ("union U { V(e: Nope[2]), W }\n", unknown),
        ("union U { V(k: u8, e: Nope), W }\n", unknown),
        ("protocol P {\n  e: u8?\n}\n", optional),
        ("union U { V(e: u8?), W }\n", optional),
    ] {
        let src = format!("{GAME}{body}");
        assert_eq!(today(&src), [want], "{}", both(&src));
        assert_eq!(core(&src), [want], "{}", both(&src));
    }
    let used = format!("{GAME}use std.sound\n");
    for body in [
        "protocol P {\n  e: sound.Env\n}\n",
        "union U { V(e: sound.Env), W }\n",
    ] {
        let files = [("a.ldh", used.as_str()), ("b.ldh", body)];
        let want = "D-UNKNOWN-NAME [sound] sound is not declared | add use std.sound to this file: a use reaches only its own file";
        let (t, c) = (today_files(&files), core_files(&files));
        assert_eq!(t, [want], "{body}\n  core: {c:?}");
        assert_eq!(c.len(), 1, "{body}\n  core: {c:?}");
        assert!(c[0].starts_with(want), "{body}\n  core: {c:?}");
        let own = format!("use std.sound\n{body}");
        let files = [("a.ldh", used.as_str()), ("b.ldh", own.as_str())];
        assert!(
            today_files(&files).is_empty() && core_files(&files).is_empty(),
            "{own}\n  today: {:?}\n  core: {:?}",
            today_files(&files),
            core_files(&files)
        );
    }
}

/// Fixed (leaf `4xjnId`): a type two modules bring, written as a
/// protocol's field or a union's payload field, is used there as a
/// record's field's is, so each checker says of it what it says of the
/// record's.
#[test]
fn rv63_f10_an_ambiguous_member_type_reads_as_a_records() {
    let head = "use std.grid { Cell }\nuse std.topdown { Cell }\n";
    let words = |v: Vec<String>| -> Vec<String> {
        v.iter()
            .map(|d| d.split(" [").next().unwrap_or("").to_owned())
            .collect()
    };
    let record = format!("{GAME}{head}record R {{ c: Cell }}\n");
    let (t, c) = (words(today(&record)), words(core(&record)));
    assert!(
        t.contains(&"D-AMBIGUOUS-NAME".to_owned()),
        "{}",
        both(&record)
    );
    for body in [
        "protocol P {\n  c: Cell\n}\n",
        "union U { V(c: Cell), W }\n",
    ] {
        let src = format!("{GAME}{head}{body}");
        assert_eq!(words(today(&src)), t, "{}", both(&src));
        assert_eq!(words(core(&src)), c, "{}", both(&src));
    }
}

/// Fixed (leaf `4xjnId`): a type written `T?` on a value type in any
/// declaration is D-OPTIONAL-VALUE in the elaborator as in today's
/// checker, where the elaborator accepted it (a field, a top-level `var`)
/// or recorded a defect (a parameter, a result).
#[test]
fn rv63_optional_value_types_in_declarations_are_refused_alike() {
    let want = "D-OPTIONAL-VALUE [u8?] u8? is not a type; only actor references and Dir are optional | use a union or a sentinel";
    for body in [
        "record R { e: u8? }\n",
        "actor A 8x8 {\n  e: u8?\n}\n",
        "scene S {\n  e: u8?\n}\n",
        "var g: u8? = 1\n",
        "fn f(x: u8?) -> u8 {\n  return 1\n}\n",
        "fn f() -> u8? {\n  return 1\n}\n",
    ] {
        let src = format!("{GAME}{body}");
        assert_eq!(today(&src), [want], "{}", both(&src));
        assert_eq!(core(&src), [want], "{}", both(&src));
    }
}

const POOL_WORDS: &str = ": a pool can be a parameter's type only | take the pool as a parameter, proc f(into: pool Rock), and pass it at each call";

/// Fixed (leaf `4xjnId`): a written type that holds a pool, an array's or
/// a ring's element at any depth, is refused where `pool P` is, with its
/// words, at the field's name or the written result, in both.
#[test]
fn rv63_f1_types_holding_a_pool_read_as_a_pool_in_both() {
    for (body, place) in [
        (
            "actor Ship 8x8 {\n  targets: pool Rock[2]\n}\n",
            "[targets] field targets",
        ),
        (
            "actor Ship 8x8 {\n  targets: ring<pool Rock, 2>\n}\n",
            "[targets] field targets",
        ),
        (
            "scene Main {\n  targets: pool Rock[2]\n}\n",
            "[targets] field targets",
        ),
        (
            "record Aim { targets: pool Rock[2][3] }\n",
            "[targets] field targets",
        ),
        (
            "protocol Hit {\n  let hp: pool Rock[2]\n}\n",
            "[hp] field hp",
        ),
        (
            "union U { A(k: u8, x: ring<pool Rock, 2>), B }\n",
            "[x] field x",
        ),
        (
            "fn f() -> pool Rock[2] {\n  return [rocks, rocks]\n}\n",
            "[pool Rock[2]] return of f",
        ),
    ] {
        let src = format!("{ROCK}{body}");
        let want = format!("D-POOL-TYPE-PLACE {place}: pool Rock{POOL_WORDS}");
        assert!(today(&src).contains(&want), "{want}\n{}", both(&src));
        assert!(core(&src).contains(&want), "{want}\n{}", both(&src));
    }
}

/// Fixed (leaf `4xjnId`; review rv63 S1): a parameter may be `pool P`
/// only (03 ▸ Pool parameters), so one whose type holds pools is refused
/// as their element, in both; a `pool P` parameter stays clean.
#[test]
fn rv63_s1_a_parameter_holding_pools_is_refused_in_both() {
    for ty in ["pool Rock[2]", "ring<pool Rock, 2>", "pool Rock[2][2]"] {
        let src = format!("{ROCK}proc f(xs: {ty}) {{\n}}\n");
        let want = format!("D-POOL-TYPE-PLACE [xs] element of parameter xs: pool Rock{POOL_WORDS}");
        assert_eq!(today(&src), [want.as_str()], "{}", both(&src));
        assert_eq!(core(&src), [want], "{}", both(&src));
    }
    let ok = format!("{ROCK}proc f(into: pool Rock) {{\n}}\nproc g() {{\n  f(rocks)\n}}\n");
    assert!(
        refused_in_either(std::slice::from_ref(&ok)).is_empty(),
        "{}",
        both(&ok)
    );
}

/// Fixed (leaf `4xjnId`): a `for` binder whose element is or holds a pool
/// is a local that keeps one, with the local's words; a pool's own members,
/// and a discarded element, are not.
#[test]
fn rv63_f8_for_binders_over_pools_read_as_locals_in_both() {
    let want = "D-POOL-TYPE-PLACE [x] local x: pool Rock: a pool can be a parameter's type only | name the pool itself where x is used: a pool is passed, never kept";
    for head in [
        "x in [into, rocks]",
        "(i, x) in [into, rocks]",
        "x in [[into]]",
    ] {
        let src = format!("{ROCK}proc q(into: pool Rock) {{\n  for {head} {{\n  }}\n}}\n");
        assert_eq!(today(&src), [want], "{}", both(&src));
        assert_eq!(core(&src), [want], "{}", both(&src));
    }
    let ok: Vec<String> = [
        "x in into",
        "(i, x) in into",
        "x in rocks",
        "_ in [into, rocks]",
        "(i, _) in [into, rocks]",
    ]
    .iter()
    .map(|h| format!("{ROCK}proc q(into: pool Rock) {{\n  for {h} {{\n  }}\n}}\n"))
    .collect();
    let bad = refused_in_either(&ok);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Fixed (leaf `4xjnId`; rulings ▸ Thirty-fourth round 4: a seed is 1 to
/// 65535): an rng's seed past a `u16`, and a test's or an rng's seed past
/// what any integer holds, read as the test's seed past a `u16` does, in
/// both; 0 stays D-RNG-SEED-ZERO alone.
#[test]
fn rv63_f9_seeds_past_u16_have_the_test_seeds_words_in_both() {
    for (src, at) in [
        (format!("{GAME}rng bag seeded 70000\n"), "70000"),
        (format!("{GAME}rng bag seeded 65536\n"), "65536"),
        (
            format!("{GAME}rng bag seeded 99999999999999999999\n"),
            "99999999999999999999",
        ),
        (
            format!("{GAME}test T \"t\" {{\n  seed 99999999999999999999\n  tick 1\n}}\n"),
            "99999999999999999999",
        ),
    ] {
        let want = format!(
            "D-LITERAL-RANGE [{at}] {at} does not fit u16 (max 65535) in seed | write a seed from 1 to 65535"
        );
        assert_eq!(today(&src), [want.as_str()], "{}", both(&src));
        assert_eq!(core(&src), [want], "{}", both(&src));
    }
    let ok: Vec<String> = ["1", "65535"]
        .iter()
        .map(|s| format!("{GAME}rng bag seeded {s}\n"))
        .collect();
    let bad = refused_in_either(&ok);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    let zero = format!("{GAME}rng bag seeded 0\n");
    let t = today(&zero);
    assert!(
        t.len() == 1 && t[0].starts_with("D-RNG-SEED-ZERO"),
        "{}",
        both(&zero)
    );
    assert!(
        !core(&zero).iter().any(|d| d.starts_with("D-LITERAL-RANGE")),
        "{}",
        both(&zero)
    );
}

// ---- Controls that hold -------------------------------------------------------

/// Spellings of a kept pool that both checkers already refuse alike.
#[test]
fn rv63_kept_pools_refused_alike() {
    let srcs: Vec<String> = [
        "proc q(into: pool Rock) {\n  let (a, c) = (1, into)\n}\n",
        "proc q(into: pool Rock) {\n  let a = if true { into } else { into }\n}\n",
        "proc q(into: pool Rock) {\n  let a = [[into]]\n}\n",
        "proc q(into: pool Rock) {\n  var a = [into, into]\n}\n",
        "proc q(into: pool Rock) {\n  let a = (into)\n}\n",
        "proc q() {\n  let a = [rocks, rocks]\n}\n",
    ]
    .iter()
    .map(|b| format!("{ROCK}{b}"))
    .collect();
    let bad: Vec<String> = srcs
        .iter()
        .filter(|s| {
            let (t, c) = (today(s), core(s));
            t != c || t.len() != 1 || !t[0].starts_with("D-POOL-TYPE-PLACE")
        })
        .map(|s| both(s))
        .collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A legend kind of its own tileset with a spawn, and a `point` entry,
/// pass both; a kind of another tileset is refused alike.
#[test]
fn rv63_legend_kinds_beside_spawns_and_points() {
    let sets = "actor Hero 8x8 { }\ntiles forest (grass, tree)\ntiles cave (rock, mud)\n";
    let map = |legend: &str| {
        format!(
            "{GAME}{sets}map lv cell 8 ram tiles forest legend {{ {legend} }} \"\"\"\n.\n\"\"\"\n"
        )
    };
    let ok = map("'.': grass spawn Hero, '#': tree, 'p': point Start");
    assert!(
        refused_in_either(std::slice::from_ref(&ok)).is_empty(),
        "{}",
        both(&ok)
    );
    let bad = map("'@': rock spawn Hero");
    let want =
        ["D-UNKNOWN-NAME [rock] forest.rock is not declared | declare it, or fix the spelling"];
    assert_eq!(today(&bad), want, "{}", both(&bad));
    assert_eq!(core(&bad), want, "{}", both(&bad));
}

/// `n` nested list literals around `inner`.
fn nested_lists(n: usize, inner: &str) -> String {
    format!("{}{inner}{}", "[".repeat(n), "]".repeat(n))
}

/// list_by_elements (chain_misuse.rs) recurses once a nesting level from
/// an `emit` and a `let`; deep lists stay within the test thread's stack
/// in both checkers.
#[test]
fn rv63_deep_lists_in_an_emit_and_a_let_stay_within_the_stack() {
    for n in [64, 128, 250] {
        let emit = format!(
            "var w: u16 = 0\nscene S {{\n  on E(e) {{\n    yield\n  }}\n  loop {{ yield }}\n}}\nproc p() {{\n  emit E({})\n}}\n",
            nested_lists(n, "w")
        );
        let _ = today(&emit);
        let _ = core(&emit);
        let kept = format!(
            "actor Rock 8x8 {{ }}\nproc p(into: pool Rock) {{\n  let a = {}\n}}\n",
            nested_lists(n, "into")
        );
        let _ = today(&kept);
        let _ = core(&kept);
    }
}
