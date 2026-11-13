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
/// accepts all four.
#[test]
#[ignore = "rv64a F1: an own relay only one binder type admits waits for its binder and is refused"]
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

// ---- F2: an integer literal beside fx or px in min, max and clamp -------------

/// 04 ▸ 6: one type for every argument, and D-LITERAL-RANGE at a literal
/// argument that type does not hold. 200 is no `fx` and 40000 no `px`
/// (`p + 40000` is refused in both). one_type_args.rs's literal loop
/// (lines 88-103) has arms for an integer type beside an integer literal
/// and a fixed-point type beside a fixed-point literal, none for a
/// fixed-point type beside an integer literal, so today's checker accepts
/// each; the elaborator refuses each, and ldh-interp stops the run ("a
/// literal its type cannot hold, which the checker refuses"; rv64a_probes
/// there).
#[test]
#[ignore = "rv64a F2: today's checker accepts an integer literal fx or px cannot hold in min, max and clamp"]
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
/// today's checker reports the first.
#[test]
#[ignore = "rv64a F3: the elaborator words min, max and clamp's literal refusals unlike today's checker"]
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

// ---- F4: a pool passed as an event's value ------------------------------------

const ROCK: &str = "actor Rock 8x8 {\n  hp: u8 = 1\n}\npool rocks: Rock[2]\n";

/// 03 ▸ Pool parameters: "`pool P` is a parameter's type only ... so a
/// pool value never outlives the call it was passed to"; Revision 123: a
/// local whose inferred type is a pool is refused, the rule being where a
/// pool can live. An `emit` queues its values past the call, and the
/// handler's binder keeps them, yet both checkers accept a pool, a pool
/// parameter or an array of pools as an event's value, and the handler
/// walks and kills through it.
#[test]
#[ignore = "rv64a F4: a pool passed as an event's value is accepted in both"]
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

// ---- F5: a member type of a declaration that has no such member ---------------

/// symbols.rs ▸ resolve_type (the `path.len() > 1` branch) checks only a
/// dotted type's head: `foes.Nope`, `R.Index` and `tb.Nope` type Unknown
/// and pass. Both checkers accept them as a `var`'s type; as a record's,
/// a protocol's or a union payload's field today's checker accepts them
/// and the elaborator records a defect ("a field with no type"). 74f87e0
/// says an unknown type in a protocol field or a payload is D-UNKNOWN-NAME
/// in both.
#[test]
#[ignore = "rv64a F5: a dotted type naming no member of its head is accepted"]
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
