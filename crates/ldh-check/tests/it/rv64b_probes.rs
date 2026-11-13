//! Review rv64b's probes of 0d3a48c (kill of an unnarrowed optional
//! reference; a ring's `T?` held in a local) and 45c096f (`none` as an
//! operand). Each red probe is ignored with its finding's number and
//! states the behavior the rulings ask for in both checkers.

use ldh_check::core_lang::debug::elaborated;

fn parse(src: &str) -> ldh_syntax::Parse {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}\n{src}", p.errors());
    p
}

/// Today's checker's errors, each `CODE [text] message | remedy`, the
/// elaborator probe's format.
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

/// The elaborator's errors, the resolver's and desugarer's, and its
/// defects marked `DEFECT`.
fn core(src: &str) -> Vec<String> {
    let p = elaborated(&[parse(src)]);
    p.diags
        .iter()
        .cloned()
        .chain(p.earlier.iter().cloned())
        .chain(p.defects.iter().map(|d| format!("DEFECT {d}")))
        .collect()
}

fn both(src: &str) -> String {
    format!("{src}\n  today: {:?}\n  core:  {:?}", today(src), core(src))
}

/// The cases of `srcs` where either checker gives no `code`.
fn missing_in_either(code: &str, srcs: &[String]) -> Vec<String> {
    srcs.iter()
        .filter(|s| {
            !today(s).iter().any(|d| d.starts_with(code))
                || !core(s).iter().any(|d| d.starts_with(code))
        })
        .map(|s| both(s))
        .collect()
}

const BALL: &str = "actor Ball 8x8 {\n  hp: u8 = 1\n  mate: Ball? = none\n}\npool bs: Ball[4]\nvar g: Ball? = none\nvar keep: ring<Ball, 4>\nfn pick() -> Ball? {\n  return g\n}\n";
const HIST: &str = "var n: u8 = 0\nvar hist: ring<u8, 4>\nvar xs: u8[4]\n";
const BOX: &str = "actor Box 8x8 {\n  q: ring<u8, 4>\n  k: u8 = 0\n  wait 1\n";

// ---- F1: a ring's T? through `self` in an actor's script --------------------

/// Ruling 7 (question 425 (a)) in today's checker: `self.q.pop()` in an
/// actor's script is typed Unknown (ring_method.rs ▸ receiver_type has no
/// case for `self`), so a local holds the `T?` and an assignment or an
/// operand takes it unrefused; the elaborator refuses each.
#[test]
#[ignore = "rv64b F1: today types self.q.pop() Unknown, so ring T? via self slips"]
fn a_ring_result_through_self_is_refused_in_both() {
    let cases: Vec<String> = [
        "  let m = self.q.pop()\n",
        "  var m = self.q.top()\n",
        "  k = self.q.top()\n",
        "  k = self.q.top() + 1\n",
    ]
    .iter()
    .map(|s| format!("{BOX}{s}}}\n"))
    .collect();
    let missing = missing_in_either("D-OPTIONAL-RESULT", &cases);
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}

// ---- F2: kill of an optional reference by another route ---------------------

/// Ruling 6 (question 392 (a)): any kill of a value that may be none is
/// D-OPTIONAL-UNCHECKED. A ring of references' `top`, a callable returning
/// `Ball?`, a `??` whose default is optional and an `if` of optionals all
/// give a `Ball?`; today's of_kill (optional_judge.rs, the `_ => return
/// None` arm) takes only names, fields, subscripts and chains, so these
/// check clean.
#[test]
#[ignore = "rv64b F2: kill of a call, a ?? or an if giving Ball? is accepted"]
fn a_kill_of_any_optional_value_is_unchecked() {
    let cases: Vec<String> = [
        "proc a() {\n  kill keep.top()\n}\n",
        "proc a() {\n  kill pick()\n}\n",
        "proc a(c: Ball?) {\n  kill c ?? g\n}\n",
        "proc a(c: Ball?, t: bool) {\n  kill if t { c } else { g }\n}\n",
    ]
    .iter()
    .map(|s| format!("{BALL}{s}"))
    .collect();
    let missing: Vec<String> = cases
        .iter()
        .filter(|s| {
            !today(s)
                .iter()
                .any(|d| d.starts_with("D-OPTIONAL-UNCHECKED"))
        })
        .map(|s| both(s))
        .collect();
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}

// ---- F3: the elaborator lets a local hold a ring's T? through an `if` -------

/// Ruling 7 in the elaborator: elab/stmt_leaves.rs ▸ untyped_local refuses
/// only a value whose node is the ring call itself, and untyped_value only
/// a chain or a `??`, so an `if` whose value is the ring's `T?` is held.
/// Today's checker refuses both (chain_misuse.rs ▸ optional_result).
#[test]
#[ignore = "rv64b F3: the elaborator stores an if of a ring's T? in a local"]
fn a_ring_result_through_an_if_is_refused_in_both() {
    let cases: Vec<String> = [
        "  let m = if n > 0 { hist.top() } else { 0 }\n",
        "  var m = if n > 0 { hist.top() } else { hist.top() }\n",
    ]
    .iter()
    .map(|s| format!("{HIST}proc a() {{\n{s}}}\n"))
    .collect();
    let missing = missing_in_either("D-OPTIONAL-RESULT", &cases);
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}

// ---- F4: the elaborator's hidden temporary and `_` ---------------------------

/// 0d3a48c routed every untyped `let` through untyped_local with the name
/// `_` for any pattern that is not a name (elab/stmts.rs ▸ let_stmt), so
/// the desugarer's hidden temporary for an effectful right side (`m +=
/// hist.pop()`, `xs[i] = hist.pop()`; desugar/assign.rs ▸ hidden_let) is
/// refused as "stored in _" with a remedy naming `let _ = …`, plus a
/// defect; today's words name the real use.
#[test]
#[ignore = "rv64b F4: core says 'stored in _' for a hidden temporary, with a defect"]
fn a_pop_through_a_hidden_temporary_is_worded_as_today() {
    for stmt in [
        "  var m: u8 = 0\n  m += hist.pop()\n",
        "  xs[0] = hist.pop()\n",
    ] {
        let src = format!("{HIST}proc a() {{\n{stmt}}}\n");
        let (t, c) = (today(&src), core(&src));
        assert_eq!(t, c, "{}", both(&src));
    }
}

/// `let _ = hist.pop()` binds no local, as the statement `hist.pop()`
/// does not: today accepts it, the elaborator refuses it as "stored in _"
/// (same cause as above).
#[test]
#[ignore = "rv64b F4: core refuses let _ = hist.pop(), today accepts"]
fn a_pop_bound_to_underscore_agrees() {
    let src = format!("{HIST}proc a() {{\n  let _ = hist.pop()\n}}\n");
    assert_eq!(today(&src), core(&src), "{}", both(&src));
}

// ---- F5: none among an `if`'s literal values, the forms today misses -------

/// 45c096f: "Each `none` among an `if`'s literal values is reported." Today
/// misses it beside another `if` of literals (none_operand.rs ▸ none_values
/// passes the partner's Unknown type to none_expect, which then returns
/// None), under `&&`, `||` and the shifts (none_values returns early), and
/// as a compound assignment's value; the elaborator refuses each.
#[test]
#[ignore = "rv64b F5: none in an if of literals accepted by today in five forms"]
fn none_among_an_ifs_values_is_refused_in_both() {
    let cases: Vec<String> = [
        "  m = (if b { none } else { 1 }) + (if b { 2 } else { 3 })\n",
        "  t = (if b { none } else { 1 }) == (if b { 2 } else { none })\n",
        "  t = b && (if b { none } else { none })\n",
        "  m = n << (if b { none } else { 1 })\n",
        "  m += (if b { none } else { 1 })\n",
    ]
    .iter()
    .map(|s| format!("proc a(n: u8, b: bool) {{\n  var m: u8 = 0\n  var t = false\n{s}}}\n"))
    .collect();
    let refused_by_both: Vec<String> = cases
        .iter()
        .filter(|s| today(s).is_empty() || core(s).is_empty())
        .map(|s| both(s))
        .collect();
    assert!(refused_by_both.is_empty(), "{}", refused_by_both.join("\n"));
}

// ---- F6: none as a unary operand, an argument or an element ----------------

/// `none` where no optional meets it, outside a binary operator: today's
/// none_operand.rs judges binary operands only, so each checks clean there;
/// the elaborator refuses each, three with D-ANNOTATION-NEEDED's remedy
/// `let w: Walker? = none`, which names a type the program does not have.
#[test]
#[ignore = "rv64b F6: -none, ~none, !none, abs(none), min(n, none), [n, none] accepted by today"]
fn none_outside_a_binary_operator_is_refused_in_both() {
    let cases: Vec<String> = [
        "  let x = -none\n",
        "  let x = ~none\n",
        "  let x = !none\n",
        "  m = abs(none)\n",
        "  let x = min(n, none)\n",
        "  let x = [n, none]\n",
        "  let x = if n > 0 { none } else { 1 }\n",
    ]
    .iter()
    .map(|s| format!("proc a(n: u8) {{\n  var m: u8 = 0\n{s}}}\n"))
    .collect();
    let slipped: Vec<String> = cases
        .iter()
        .filter(|s| today(s).is_empty() || core(s).iter().any(|d| d.contains("Walker")))
        .map(|s| both(s))
        .collect();
    assert!(slipped.is_empty(), "{}", slipped.join("\n"));
}

// ---- F7: `n ?? none` reported twice by the elaborator -----------------------

/// A `??` whose left is never none and whose default is `none`: today
/// gives D-NEVER-NONE alone; the elaborator gives it and a D-TYPE-MISMATCH
/// at the `none` (elab/chains.rs ▸ coalesce checks the default after
/// default_never_used). The fix (drop `?? none`) settles both, so one
/// report is the agreement.
#[test]
#[ignore = "rv64b F7: core reports n ?? none twice"]
fn a_never_used_none_default_is_one_error_in_both() {
    let src = "proc a(n: u8) {\n  let x = n ?? none\n}\n";
    assert_eq!(today(src).len(), 1, "{}", both(src));
    assert_eq!(core(src).len(), 1, "{}", both(src));
}

// ---- F8: the kill remedy's binder can be refused ----------------------------

/// The remedy `if let b = … { kill b }` (optional_judge.rs ▸
/// unspawned_remedy, through binder) always names `b`, so where `b` is
/// already a parameter or local the remedy, followed, is D-SHADOWS-LOCAL.
#[test]
#[ignore = "rv64b F8: kill remedy's binder shadows a b in scope"]
fn the_kill_remedy_can_be_followed() {
    let src = format!("{BALL}proc a(b: Ball) {{\n  kill b.mate?.mate\n}}\n");
    let got = today(&src);
    assert_eq!(got.len(), 1, "{}", both(&src));
    let remedy = got[0].split(" | ").nth(1).unwrap().to_owned();
    let followed = format!(
        "{BALL}proc a(b: Ball) {{\n  {}\n}}\n",
        remedy
            .trim_start_matches("unwrap it: ")
            .replace("{ kill", "{\n    kill")
            .replace(" }", "\n  }")
    );
    assert!(
        today(&followed).is_empty(),
        "remedy refused:\n{}",
        both(&followed)
    );
}

// ---- Side: a core false refusal met on the way (not these commits) --------

/// An `if` whose branches are `Ball?` and `Ball` is a `Ball?`; the
/// elaborator refuses the `Ball` branch (`expected Ball? in else value of
/// if, found Ball`), today accepts. Met while probing kills; predates
/// these commits.
#[test]
#[ignore = "rv64b S1: elaborator refuses Ball beside Ball? in an if"]
fn an_if_of_an_optional_and_a_reference_is_legal_in_both() {
    let src = format!(
        "{BALL}proc a(c: Ball?, d: Ball) {{\n  let x = if c != none {{ c }} else {{ d }}\n}}\n"
    );
    assert!(
        today(&src).is_empty() && core(&src).is_empty(),
        "{}",
        both(&src)
    );
}

// ---- Controls: what holds today --------------------------------------------

#[test]
fn controls_narrowed_kills_and_legal_none_comparisons_stay_clean() {
    for body in [
        "proc a(inout c: Ball?) {\n  if let c {\n    kill c\n  }\n}\n",
        "proc a(c: Ball?) {\n  if let c, c.hp > 0 {\n    kill c\n  }\n}\n",
        "proc a(c: Ball?) {\n  let k = c else {\n    return\n  }\n  kill k\n}\n",
        "proc a(c: Ball?) {\n  if c == none {\n    return\n  } else {\n    kill c\n  }\n}\n",
        "proc a(c: Ball?) {\n  for i in 0..2 {\n    if c != none {\n      kill c\n    }\n  }\n}\n",
        "proc a() {\n  if let b = bs[0]?.mate {\n    kill b\n  }\n}\n",
        "proc a(c: Ball?, d: Ball) {\n  kill c ?? d\n}\n",
        "proc a(c: Ball?) {\n  var t = c == none\n  t = none != c\n  t = bs[0] == none\n  t = bs[0]?.hp == none\n}\n",
    ] {
        let src = format!("{BALL}{body}");
        assert!(today(&src).is_empty(), "{}", both(&src));
    }
    for body in [
        "  var t = hist.top() == none\n  t = none != hist.top()\n",
        "  let m = hist.top() else {\n    return\n  }\n  let k = m\n  n = k\n",
        "  xs[0] = hist.pop() ?? 0\n",
    ] {
        let src = format!("{HIST}proc a() {{\n{body}}}\n");
        assert!(
            today(&src).is_empty() && core(&src).is_empty(),
            "{}",
            both(&src)
        );
    }
}
