//! A ring's writing method called inside an expression (`1 + (hist.pop()
//! ?? 0)`) writes state from an expression, which 03 ▸ Where a proc may be
//! called keeps pure: it is D-PROC-IN-EXPRESSION, hoisted by the same fix
//! where the hoist keeps meaning (leaf `FmVzKb`; question 415, built
//! provisionally). As a statement or a whole right-hand side, including
//! the head of a `??` that is one, it stands as a proc call does.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    parse
}

fn full(src: &str) -> Vec<ldh_diag::Diagnostic> {
    ldh_check::check(&[parse_ok(src)]).diagnostics
}

fn codes(src: &str) -> Vec<String> {
    full(src)
        .iter()
        .map(|d| {
            format!(
                "{} :{}:{} {}",
                d.code.name(),
                d.primary.line,
                d.primary.col,
                d.message
            )
        })
        .collect()
}

#[track_caller]
fn clean(src: &str) {
    let got = codes(src);
    assert!(got.is_empty(), "want nothing, got {got:#?}\n{src}");
}

/// The one diagnostic of `src`, which must be D-PROC-IN-EXPRESSION.
#[track_caller]
fn the_hoist(src: &str) -> ldh_diag::Diagnostic {
    let ds = full(src);
    assert!(
        ds.len() == 1 && ds[0].code.name() == "D-PROC-IN-EXPRESSION",
        "want one D-PROC-IN-EXPRESSION, got {:#?}\n{src}",
        codes(src)
    );
    ds.into_iter().next().unwrap()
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

const HIST: &str = "var n: u8 = 0\nvar hist: ring<u8, 4>\n";

fn in_proc(body: &str) -> String {
    format!("{HIST}proc w() {{\n{body}}}\n")
}

#[test]
fn a_pop_inside_arithmetic_is_refused_and_hoisted() {
    let src = in_proc("  n = 1 + (hist.pop() ?? 0)\n");
    let d = the_hoist(&src);
    assert_eq!(
        (d.primary.line, d.primary.col),
        (4, 12),
        "at the call: {d:?}"
    );
    assert!(
        d.message.starts_with(
            "hist.pop() is a proc call inside the expression n = 1 + (hist.pop() ?? 0)"
        ),
        "got {:?}",
        d.message
    );
    assert!(!d.fixes.is_empty(), "the hoist keeps meaning here");
    let fixed = apply(&src, &[d]);
    assert!(
        fixed.contains("  let p = hist.pop()\n  n = 1 + (p ?? 0)\n"),
        "got {fixed}"
    );
    clean(&fixed);
}

#[test]
fn a_pop_in_an_if_let_is_refused_as_a_proc_there_is() {
    let src = in_proc("  if let m = hist.pop() {\n    n = m\n  }\n");
    let d = the_hoist(&src);
    assert!(!d.fixes.is_empty(), "the clause always runs");
    clean(&apply(&src, &[d]));
}

#[test]
fn a_pop_on_the_right_of_and_is_refused_without_a_fix() {
    let src = in_proc("  if n > 0 && (hist.pop() ?? 0) > 1 {\n    n = 0\n  }\n");
    let d = the_hoist(&src);
    assert!(d.fixes.is_empty(), "it runs only when n > 0: {:?}", d.fixes);
}

#[test]
fn a_pop_after_a_read_of_its_ring_is_not_moved_ahead_of_it() {
    let src = in_proc("  n = (hist.top() ?? 0) + (hist.pop() ?? 0)\n");
    let d = the_hoist(&src);
    assert!(
        d.fixes.is_empty(),
        "the top would read the popped ring: {:?}",
        d.fixes
    );
}

#[test]
fn a_pop_in_a_template_hole_is_refused_without_a_fix() {
    let src = in_proc("  text \"{hist.pop() ?? 0}\" at (0, 0)\n");
    let d = the_hoist(&src);
    assert!(d.fixes.is_empty());
}

#[test]
fn a_pop_of_an_actors_ring_field_inside_an_expression_is_refused() {
    let src = "var n: u8 = 0\nactor K 8x8 {\n  trail: ring<u8, 4>\n  every frame {\n    n = 2 * (trail.pop() ?? 0)\n  }\n}\n";
    the_hoist(src);
}

#[test]
fn a_pop_as_a_whole_right_hand_side_stands() {
    clean(&in_proc(
        "  let t = hist.pop() else {\n    return\n  }\n  n = t\n",
    ));
    clean(&in_proc("  n = hist.pop() ?? 0\n"));
    clean(&in_proc(
        "  let m = hist.pop()\n  if let m {\n    n = m\n  }\n",
    ));
}

#[test]
fn a_write_as_a_statement_and_a_read_in_an_expression_stand() {
    clean(&in_proc(
        "  hist.push(1)\n  hist.clear()\n  n = (hist.top() ?? 0) + 1\n",
    ));
}

#[test]
fn a_push_inside_an_expression_is_no_result_alone() {
    let got = codes(&in_proc("  n = 1 + hist.push(3)\n"));
    assert!(
        got.iter().all(|c| !c.starts_with("D-PROC-IN-EXPRESSION")),
        "one diagnostic per cause: {got:#?}"
    );
}

#[test]
fn a_proc_named_pop_does_not_lend_its_facts_to_a_ring_pop() {
    // A ring pop in a finally reaches no stop, whatever a proc of the same
    // name does.
    let src = format!(
        "{HIST}scene T {{\n  yield\n}}\nproc pop() {{\n  goto T\n}}\nscene S {{\n  pop()\n  race {{\n    wait 1\n  }} with {{\n    wait 2\n  }} finally {{\n    n = hist.pop() ?? 0\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    clean(&src);
}
