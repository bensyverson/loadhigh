//! The neighbors of review rv64b's findings (leaf Zz6Vi8): the forms next
//! to each probe in rv64b_probes.rs, held in both checkers. A ring's `T?`
//! through `self` by any path; a kill of a value no flow narrows, and of
//! an `if` whose values flow does narrow; `none` outside a binary operator
//! in each position, worded alike; a remedy's binder fresh in its item.

use ldh_check::core_lang::debug::elaborated;

fn parse(src: &str) -> ldh_syntax::Parse {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}\n{src}", p.errors());
    p
}

/// Today's checker's errors, each `CODE [text] message | remedy`.
fn today(src: &str) -> Vec<String> {
    ldh_check::check(&[parse(src)])
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| {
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

/// The elaborator's diagnostics (the probe's format) and its defects.
fn core(src: &str) -> (Vec<String>, Vec<String>) {
    let p = elaborated(&[parse(src)]);
    (p.diags.clone(), p.defects.clone())
}

/// Both checkers give exactly `want`, and the elaborator no defect.
fn both_give(src: &str, want: &[&str]) {
    let (diags, defects) = core(src);
    assert_eq!(today(src), want, "today\n{src}");
    assert_eq!(diags, want, "core\n{src}");
    assert!(defects.is_empty(), "{defects:?}\n{src}");
}

const BALL: &str = "actor Ball 8x8 {\n  hp: u8 = 1\n  mate: Ball? = none\n}\npool bs: Ball[4]\nvar g: Ball? = none\nvar keep: ring<Ball, 4>\n";
const BOX: &str = "actor Box 8x8 {\n  q: ring<u8, 4>\n  k: u8 = 0\n  wait 1\n";

// ---- F1: a ring through `self`, by every path -------------------------------

#[test]
fn a_ring_result_through_self_and_a_record_is_refused() {
    let src = "record R {\n  q: ring<u8, 4>\n}\nactor Box 8x8 {\n  r: R = R(q: [])\n  wait 1\n  let m = self.r.q.pop()\n}\n";
    both_give(
        src,
        &[
            "D-OPTIONAL-RESULT [self.r.q.pop()] self.r.q.pop() may be none, so it cannot be stored in m | unwrap it: let m = self.r.q.pop() else { … }, or give a default: let m = self.r.q.pop() ?? 0",
        ],
    );
}

#[test]
fn a_ring_through_self_unwrapped_or_defaulted_stays_clean() {
    let body = "  let m = self.q.top() else {\n    return\n  }\n  k = m\n  k = self.q.pop() ?? 0\n  self.q.push(1)\n";
    both_give(&format!("{BOX}{body}}}\n"), &[]);
}

/// `self.q.push(…)`'s argument is held to the element type now that the
/// receiver through `self` is typed (newly reachable, ring_method.rs ▸
/// pushed_variant).
#[test]
fn a_push_through_self_holds_its_argument_to_the_element_type() {
    both_give(
        &format!("{BOX}  self.q.push(none)\n}}\n"),
        &[
            "D-TYPE-MISMATCH [none] expected u8 in argument of self.q.push, found none (none) | write a value of u8, or change the declaration",
        ],
    );
    both_give(
        &format!("{BOX}  self.q.push(1.5)\n}}\n"),
        &[
            "D-TYPE-MISMATCH [1.5] expected u8 in argument of self.q.push, found fx (1.5) | write an integer: 1.5 rounds to 2",
        ],
    );
}

// ---- F2: kills ---------------------------------------------------------------

#[test]
fn a_kill_of_a_call_in_parentheses_is_refused_alike() {
    both_give(
        &format!("{BALL}proc a() {{\n  kill (keep.top())\n}}\n"),
        &[
            "D-OPTIONAL-UNCHECKED [keep.top()] keep.top() may be none here (its type is Ball?) | unwrap it: if let b = keep.top() { kill b }",
        ],
    );
}

/// An `if`'s values are each judged, narrowed by its condition, and a
/// `??`'s default alone may be none: these kill no none.
#[test]
fn a_kill_of_an_if_or_a_coalesce_that_cannot_be_none_stays_clean() {
    for body in [
        "proc a(b: Ball, c: Ball?) {\n  kill if c != none { c } else { b }\n}\n",
        "proc a(b: Ball) {\n  kill g ?? b\n}\n",
        "proc a(b: Ball, c: Ball?) {\n  if c != none {\n    kill if b.hp > 0 { c } else { b }\n  }\n}\n",
    ] {
        let src = format!("{BALL}{body}");
        assert_eq!(today(&src), Vec::<String>::new(), "{src}");
        // The elaborator leaves an `if`'s and a `??`'s kill to the flow
        // walk, as it does a name's: a defect, never a refusal.
        assert!(core(&src).0.is_empty(), "{:?}\n{src}", core(&src));
    }
}

#[test]
fn a_kill_of_an_if_reports_each_value_that_may_be_none() {
    let src = format!("{BALL}proc a(c: Ball?, t: bool) {{\n  kill if t {{ c }} else {{ g }}\n}}\n");
    assert_eq!(
        today(&src),
        [
            "D-OPTIONAL-UNCHECKED [c] c may be none here (its type is Ball?) | unwrap it: if let c { … }, or guard let c else { … }",
            "D-OPTIONAL-UNCHECKED [g] g may be none here (its type is Ball?) | bind it to a local first, since anything may write a field between statements: if let t2 = g { … }",
        ]
    );
}

// ---- F3 and F4 ---------------------------------------------------------------

#[test]
fn an_if_of_a_chain_held_in_a_local_is_refused_alike() {
    let src = format!(
        "{BALL}proc a(b: Ball, t: bool) {{\n  let m = if t {{ b.mate?.hp }} else {{ 0 }}\n}}\n"
    );
    both_give(
        &src,
        &[
            "D-OPTIONAL-RESULT [if t { b.mate?.hp } else { 0 }] if t { b.mate?.hp } else { 0 } may be none, so it cannot be stored in m | give a default: if t { b.mate?.hp } else { 0 } ?? 0, or unwrap it: if let v = if t { b.mate?.hp } else { 0 } { … }",
        ],
    );
}

#[test]
fn a_defaulted_ring_result_and_an_underscore_stay_clean() {
    let src = "var hist: ring<u8, 4>\nvar n: u8 = 0\nproc a() {\n  n += hist.top() ?? 0\n  let m = if n > 0 { hist.top() ?? 1 } else { 0 }\n  let _ = hist.top()\n  let _ = n\n}\n";
    both_give(src, &[]);
}

// ---- F5 and F6: `none` in every position, worded alike ----------------------

#[test]
fn none_outside_a_binary_operator_is_worded_alike() {
    const NUMBER: &str = "write a number here; none is no number";
    let number = |place: &str| {
        format!("D-TYPE-MISMATCH [none] expected a number in {place}, found none (none) | {NUMBER}")
    };
    let typed = |place: &str| {
        format!(
            "D-TYPE-MISMATCH [none] expected u8 in {place}, found none (none) | write a value of u8, or change the declaration"
        )
    };
    let cases: Vec<(&str, String)> = vec![
        ("  m = (if b { none } else { 1 }) << n\n", "D-TYPE-MISMATCH [none] expected an integer in operand of <<, found none (none) | write an integer here; none is no number".to_owned()),
        ("  m <<= (if b { none } else { 1 })\n", "D-TYPE-MISMATCH [none] expected an unsigned integer in count of <<=, found none (none) | write an unsigned integer here; none is no number".to_owned()),
        ("  m = n >> (if b { 1 } else { none })\n", "D-TYPE-MISMATCH [none] expected an unsigned integer in count of >>, found none (none) | write an unsigned integer here; none is no number".to_owned()),
        ("  let x = min(3, none)\n", number("operand of min")),
        ("  let x = min(none, none)\n", number("operand of min")),
        ("  let x = max(none, n)\n", typed("operand of max")),
        ("  m = min(n, if b { none } else { 1 })\n", typed("operand of min")),
        ("  let x = -(if b { none } else { 1 })\n", number("operand of -")),
        ("  let x = -(none)\n", number("operand of -")),
        ("  let x = sign(none)\n", number("argument of sign")),
        ("  let x = floor(none)\n", number("argument of floor")),
        ("  let x = if b { none } else { -1 }\n", number("then value of if")),
        ("  let x = if b { 1 } else { if n > 2 { none } else { 2 } }\n", number("then value of if")),
        ("  var x = (if b { 1 } else { none })\n", number("else value of if")),
        ("  let x = [none, n]\n", typed("array element 0")),
    ];
    for (stmt, want) in cases {
        let src = format!("proc a(n: u8, b: bool) {{\n  var m: u8 = 0\n{stmt}}}\n");
        both_give(&src, &[want.as_str()]);
    }
}

#[test]
fn none_in_a_return_or_a_push_is_one_error() {
    both_give(
        "fn f(n: u8) -> u8 {\n  return -none\n}\n",
        &[
            "D-TYPE-MISMATCH [none] expected a number in operand of -, found none (none) | write a number here; none is no number",
        ],
    );
    both_give(
        "var hist: ring<u8, 4>\nproc a() {\n  hist.push(-none)\n}\n",
        &[
            "D-TYPE-MISMATCH [none] expected a number in operand of -, found none (none) | write a number here; none is no number",
        ],
    );
}

/// `none` with nothing to type it: the elaborator's example names a kind
/// the program declares, else `Dir`, never an undeclared `Walker?`.
#[test]
fn an_untyped_none_names_a_type_the_program_has() {
    let (diags, _) = core("proc a() {\n  let x = none\n}\n");
    assert_eq!(
        diags,
        [
            "D-ANNOTATION-NEEDED [none] the type of none is not known here: nothing here expects a type | write the type: let w: Dir? = none"
        ]
    );
    let (diags, _) = core(&format!("{BALL}proc a() {{\n  let x = none\n}}\n"));
    assert_eq!(
        diags,
        [
            "D-ANNOTATION-NEEDED [none] the type of none is not known here: nothing here expects a type | write the type: let w: Ball? = none"
        ]
    );
}

// ---- S1: a reference and its optional, or `none`, meet in the optional ------

#[test]
fn an_if_of_a_reference_and_none_is_its_optional() {
    let src = "actor Ball 8x8 {\n  hp: u8 = 1\n}\nproc a(d: Ball, t: bool) {\n  var x = if t { d } else { none }\n  x = d\n  let y = if t { x } else { d }\n}\n";
    both_give(src, &[]);
}

// ---- F8: every remedy's binder is fresh in its item ---------------------------

#[test]
fn a_remedys_binder_is_fresh_in_its_item() {
    let src = format!(
        "{BALL}proc hurt(x: Ball) {{\n  x.hp = 0\n}}\nproc a(b: Ball) {{\n  hurt(b.mate?.mate)\n}}\n"
    );
    assert_eq!(
        today(&src),
        [
            "D-OPTIONAL-UNCHECKED [b.mate?.mate] b.mate?.mate may be none here (its type is Ball?) | unwrap it: if let b2 = b.mate?.mate { … }"
        ]
    );
    let src = format!("{BALL}proc a(b: Ball) {{\n  let n = bs[0].hp\n}}\n");
    assert_eq!(
        today(&src),
        [
            "D-OPTIONAL-UNCHECKED [bs[0]] bs[0] may be none here (its type is Ball?) | unwrap it: if let b2 = bs[0] { … }, or give a default: bs[0]?.hp ?? 0"
        ]
    );
    let src = "actor Ball 8x8 {\n  hp: u8 = 1\n  t: u8 = 0\n  target: Ball? = none\n  wait 1\n  target.hp = 1\n}\n";
    assert_eq!(
        today(src),
        [
            "D-OPTIONAL-UNCHECKED [target] target may be none here (its type is Ball?) | bind it to a local first, since anything may write a field between statements: if let t2 = target { … }"
        ]
    );
    let src = format!("{BALL}proc a(b: Ball) {{\n  kill keep.top()\n}}\n");
    both_give(
        &src,
        &[
            "D-OPTIONAL-UNCHECKED [keep.top()] keep.top() may be none here (its type is Ball?) | unwrap it: if let b2 = keep.top() { kill b2 }",
        ],
    );
}

#[test]
fn a_lend_through_a_chain_binds_a_fresh_name() {
    let src = format!(
        "{BALL}proc inc(inout n: u8) {{\n  n += 1\n}}\nproc a(s: u8) {{\n  inc(&bs[0]?.hp)\n}}\n"
    );
    both_give(
        &src,
        &[
            "D-OPTIONAL-RESULT [bs[0]?.hp] bs[0]?.hp may be none, so it cannot be lent to inc | unwrap it: if let s2 = bs[0] { inc(&s2.hp) }",
        ],
    );
}
