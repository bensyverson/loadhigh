//! D-PROC-IN-EXPRESSION's hoist moves the call together with its
//! arguments, and offers fixes that keep meaning when applied together
//! (08 ▸ Style guide 5): a hoist nested in another's arguments is folded
//! into the outer one's fix.

fn full(src: &str) -> Vec<ldh_diag::Diagnostic> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    ldh_check::check(&parses).diagnostics
}

fn hoists(src: &str) -> Vec<ldh_diag::Diagnostic> {
    full(src)
        .into_iter()
        .filter(|d| d.code.name() == "D-PROC-IN-EXPRESSION")
        .collect()
}

/// The hoist diagnostic whose message starts with `call`.
fn hoist(src: &str, call: &str) -> ldh_diag::Diagnostic {
    hoists(src)
        .into_iter()
        .find(|d| d.message.starts_with(call))
        .unwrap_or_else(|| panic!("no hoist of {call}"))
}

fn apply(src: &str, ds: &[ldh_diag::Diagnostic]) -> String {
    let mut edits: Vec<_> = ds
        .iter()
        .flat_map(|d| d.fixes.iter())
        .map(|e| (e.span.start, e.span.end, e.replacement.clone()))
        .collect();
    edits.sort_by_key(|e| std::cmp::Reverse(e.0));
    let mut out = src.to_owned();
    for (s, e, r) in edits {
        out.replace_range(s..e, &r);
    }
    out
}

fn fix_all(src: &str) -> String {
    apply(src, &full(src))
}

const PROCS: &str = "var g: u8 = 0\nvar h: u8 = 0\nvar k: u8 = 0\nproc pa(x: u8) -> u8 {\n  h = x\n  return x\n}\nproc pb() -> u8 {\n  g = 1\n  return 2\n}\nproc pc() -> u8 {\n  k = 3\n  return 3\n}\n";

#[test]
fn nested_hoist_folds_into_the_outer_fix() {
    let src = format!("{PROCS}proc q() {{\n  let y = 1 + pa(pb())\n  g = y\n}}\n");
    assert!(hoist(&src, "pb()").fixes.is_empty());
    let outer = hoist(&src, "pa(pb())");
    assert!(!outer.fixes.is_empty());
    // The outer fix alone keeps meaning: pb, then pa, each once.
    let out = apply(&src, &[outer]);
    assert!(
        out.contains("  let p = pb()\n  let p2 = pa(p)\n  let y = 1 + p2\n"),
        "{out}"
    );
}

#[test]
fn three_deep_nest_is_one_fix_in_evaluation_order() {
    let src = format!(
        "{PROCS}proc pd(a: u8, b: u8) -> u8 {{\n  return a\n}}\nproc q() {{\n  let y = 1 + pd(pa(pb()), pc())\n  g = y\n}}\n"
    );
    let out = fix_all(&src);
    assert!(hoists(&out).is_empty(), "{out}");
    let at = |s: &str| out.find(s).unwrap_or_else(|| panic!("{s} in {out}"));
    assert!(
        at("= pb()") < at("= pa(") && at("= pa(") < at("= pc()"),
        "{out}"
    );
    assert!(at("= pc()") < at("= pd("), "{out}");
    // The declaration and the one call.
    assert_eq!(out.matches("pb()").count(), 2, "{out}");
}

#[test]
fn an_inner_call_that_cannot_move_stays_in_the_outer_let() {
    // pb writes g, which pa's first argument reads before pb runs: pb may
    // not run first, but pa(g, pb()) may move whole.
    let src = "var g: u8 = 0\nproc pa(x: u8, z: u8) -> u8 {\n  return x\n}\nproc pb() -> u8 {\n  g = 1\n  return 2\n}\nproc q() {\n  let y = 1 + pa(g, pb())\n  g = y\n}\n";
    assert!(hoist(src, "pb()").fixes.is_empty());
    let out = fix_all(src);
    assert!(out.contains(" = pa(g, pb())\n  let y = 1 + p"), "{out}");
}

#[test]
fn hoist_withheld_when_an_argument_reads_what_an_earlier_call_writes() {
    let src = format!(
        "{PROCS}proc pe(x: u8) -> u8 {{\n  return x\n}}\nproc q() {{\n  let y = pb() + pe(g)\n  h = y\n}}\n"
    );
    assert!(hoist(&src, "pe(g)").fixes.is_empty());
}

#[test]
fn hoist_offered_when_an_argument_reads_what_no_earlier_call_writes() {
    let src = format!(
        "{PROCS}proc pe(x: u8) -> u8 {{\n  return x\n}}\nproc q() {{\n  let y = pc() + pe(g)\n  g = y\n}}\n"
    );
    // One fix per statement (hoist.rs): pe(g) moves in the fix of pc(),
    // the statement's first hoisted call, after it.
    let out = apply(&src, &[hoist(&src, "pc()")]);
    assert!(
        out.contains("  let p = pc()\n  let p2 = pe(g)\n  let y = p + p2\n"),
        "{out}"
    );
}

#[test]
fn hoist_offered_after_a_read_the_inout_argument_does_not_touch() {
    // Writing through a parameter is withheld only against what came
    // before; with nothing before, the hoist stays.
    let src = "var g: u8 = 0\nproc w(inout a: u8) -> u8 {\n  a += 1\n  return a\n}\nproc q() {\n  let y = 1 + w(&g)\n  g = y\n}\n";
    assert!(!hoist(src, "w(&g)").fixes.is_empty());
}

#[test]
fn compound_assignment_to_an_element_reads_it() {
    let src = "var xs: u8[2] = [0, 0]\nproc p() -> u8 {\n  xs[0] = 1\n  return 1\n}\nproc q() {\n  xs[1] += 1 + p()\n}\n";
    assert!(hoist(src, "p()").fixes.is_empty());
}

#[test]
fn plain_assignment_does_not_read_its_target() {
    let src =
        "var g: u8 = 0\nproc p() -> u8 {\n  g += 1\n  return g\n}\nproc q() {\n  g = 1 + p()\n}\n";
    assert!(!hoist(src, "p()").fixes.is_empty());
}

#[test]
fn compound_assignment_records_the_read_in_the_facts() {
    let src = "var g: u8 = 0\nproc q() {\n  g += 1\n}\n";
    let parses = [ldh_syntax::check("t.ldh", src)];
    let checked = ldh_check::check(&parses);
    let e = checked.program.effects.callable("q").unwrap();
    assert_eq!(
        e.reads().collect::<Vec<_>>(),
        [&ldh_check::Target::Global("g".to_owned())]
    );
}
