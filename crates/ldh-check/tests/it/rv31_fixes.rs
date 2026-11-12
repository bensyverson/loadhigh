//! What the fixes of review rv31 (leaf iszpwA) built beyond the reviewer's
//! probes (rv31_probes.rs): the other consumers that refuse a chain's
//! optional value, the messages and remedies of the new refusals, and the
//! named optional that stays the flow walk's.

const DECLS: &str = "actor Ball 8x8 {
  vx: i8 = 0
  hp: u8 = 3
  target: Foe? = none
  xs: u8[4]
}
actor Foe 8x8 {
  hp: u8 = 1
  next: Foe? = none
}
pool bs: Ball[4]
var g: u8 = 0
var flag: bool = false
scene Main {
  yield
}
";

fn diags(body: &str) -> Vec<ldh_diag::Diagnostic> {
    let src = format!("{DECLS}{body}");
    let parse = ldh_syntax::check("t.ldh", &src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    ldh_check::check(&[parse]).diagnostics
}

/// Each diagnostic as `CODE :line message | remedy`, its line counted
/// within `body`.
fn shown(body: &str) -> Vec<String> {
    let lines = DECLS.lines().count() as u32;
    diags(body)
        .iter()
        .map(|d| {
            format!(
                "{} :{} {} | {}",
                d.code.name(),
                d.primary.line - lines,
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

fn codes(body: &str) -> Vec<String> {
    let lines = DECLS.lines().count() as u32;
    diags(body)
        .iter()
        .map(|d| format!("{} :{}", d.code.name(), d.primary.line - lines))
        .collect()
}

#[track_caller]
fn result_use(body: &str, use_words: &str) {
    let got = shown(body);
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(
        got[0].starts_with("D-OPTIONAL-RESULT ") && got[0].contains(use_words),
        "{got:?}"
    );
}

#[test]
fn each_new_consumer_names_its_use() {
    result_use(
        "proc p(b: Ball?) {\n  flag = b?.alive || flag\n}\n",
        "combined with ||",
    );
    result_use(
        "proc p(b: Ball?) {\n  flag = flag && b?.alive\n}\n",
        "combined with &&",
    );
    result_use(
        "proc p(b: Ball?) {\n  for i in 0..=b?.hp {\n    g = 1\n  }\n}\n",
        "used as a range bound",
    );
    result_use(
        "proc p(b: Ball?) {\n  flag = !b?.alive\n}\n",
        "negated with !",
    );
    result_use(
        "proc p(b: Ball?) {\n  let v: i8 = -b?.vx\n}\n",
        "an operand of -",
    );
    result_use(
        "proc p(b: Ball?) {\n  let w = b?.hp as u16\n}\n",
        "converted with as",
    );
    result_use(
        "proc p(b: Ball?, c: Ball) {\n  g = c.xs[b?.hp]\n}\n",
        "used as an index",
    );
    result_use(
        "proc p(b: Ball?) {\n  text \"{b?.hp}\" at (0, 0)\n}\n",
        "cannot be printed",
    );
}

#[test]
fn each_condition_refuses_a_chained_value() {
    let cases = [
        "task p(b: Ball?) {\n  while b?.alive max 8 {\n    yield\n  }\n}\n",
        "task p(b: Ball?) {\n  wait until b?.alive\n}\n",
        "proc p(b: Ball?) {\n  g = if b?.alive { 1 } else { 2 }\n}\n",
        "test t \"x\" {\n  expect within 4: bs[0]?.alive\n}\n",
        "proc p(b: Ball?) {\n  guard b?.alive else { return }\n}\n",
    ];
    for body in cases {
        result_use(body, "used as a condition");
    }
}

/// An `if` expression with a chained branch is optional: refused where it
/// is stored, legal under `??`.
#[test]
fn an_if_expression_with_a_chained_branch_is_optional() {
    result_use(
        "proc p(b: Ball?) {\n  g = if flag { 0 } else { b?.hp }\n}\n",
        "stored in g",
    );
    assert_eq!(
        codes("proc p(b: Ball?) {\n  g = (if flag { b?.hp } else { 0 }) ?? 1\n}\n"),
        Vec::<String>::new()
    );
}

#[test]
fn a_pool_subscript_where_a_reference_is_wanted_says_unwrap_it() {
    assert_eq!(
        shown("proc hurt(b: Ball) {\n  b.hp = 1\n}\nproc p() {\n  hurt(bs[0])\n}\n"),
        [
            "D-OPTIONAL-UNCHECKED :5 bs[0] may be none here (its type is Ball?) | unwrap it: if let b = bs[0] { … }"
        ]
    );
    assert_eq!(
        shown("proc p(b: Ball?) {\n  var k: Foe = b?.target\n}\n"),
        [
            "D-OPTIONAL-UNCHECKED :2 b?.target may be none here (its type is Foe?) | unwrap it: if let f = b?.target { … }"
        ]
    );
}

/// A named optional passed where a plain reference is wanted stays the
/// flow walk's (03 ▸ Optional references, Revision 59: `f(b)` tests `b`),
/// and a narrowed one is fine.
#[test]
fn a_named_optional_reference_is_not_refused_by_the_type_rule() {
    assert_eq!(
        codes(
            "proc hurt(b: Ball) {\n  b.hp = 1\n}\nproc p(b: Ball?) {\n  if let b {\n    hurt(b)\n  }\n  var k: Ball? = bs[0]\n}\n"
        ),
        Vec::<String>::new()
    );
}

#[test]
fn a_parenthesized_chain_says_where_it_ends() {
    assert_eq!(
        shown("proc p(b: Ball?) {\n  g = (b?.xs)[0]\n}\n"),
        [
            "D-OPTIONAL-UNCHECKED :2 (b?.xs) may be none here (its type is u8[4]?) | chain it without the parentheses: b?.xs[…], or unwrap it: if let v = b?.xs { … }"
        ]
    );
    assert_eq!(
        codes("proc p(c: Ball?) {\n  g = (c).hp\n}\n"),
        ["D-OPTIONAL-UNCHECKED :2"]
    );
}

#[test]
fn a_lend_through_a_subscripts_chain_binds_a_name() {
    assert_eq!(
        shown("proc inc(inout n: u8, k: u8) {\n  n += k\n}\nproc p() {\n  inc(&bs[0]?.hp, 1)\n}\n"),
        [
            "D-OPTIONAL-RESULT :5 bs[0]?.hp may be none, so it cannot be lent to inc | unwrap it: if let s = bs[0] { inc(&s.hp, …) }"
        ]
    );
}

/// A long unchecked place reports its first unchecked link, once.
#[test]
fn a_place_reports_its_first_unchecked_link() {
    assert_eq!(
        codes("proc p(b: Ball?) {\n  b?.target.next.hp = 1\n}\n"),
        ["D-OPTIONAL-UNCHECKED :2"]
    );
}
