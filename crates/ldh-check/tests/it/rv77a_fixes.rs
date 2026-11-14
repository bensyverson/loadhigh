//! Review rv77a's findings, each form a finding reaches beyond its probe
//! (rv77a_probes.rs). F1: a pooled kind's field through the kind's name is
//! D-NOT-SINGLE-KIND at every place, read or written, spanning the place
//! as the walk did. F2: a call whose argument is refused keeps its
//! callee's declared result type (an Error node of that type, as a cast's
//! and an index's are), so what meets it is judged. F3: `let` and `for`
//! patterns are judged against their value's and element's type.

use ldh_diag::Diagnostic;

fn check(src: &str) -> (Vec<Diagnostic>, bool) {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let files = [parse];
    let checked = ldh_check::check(&files);
    let runnable = checked.runnable().is_some();
    (checked.diagnostics, runnable)
}

/// Every diagnostic of `src`, as `CODE :line message`.
fn diags(src: &str) -> Vec<String> {
    check(src)
        .0
        .iter()
        .map(|d| format!("{} :{} {}", d.code.name(), d.primary.line, d.message))
        .collect()
}

const POOLED: &str = "actor Ball 8x8 {
  vx: i8 = 0
  mate: Ball? = none
  at: v2 = (0, 0)
  xs: u8[3] = [0, 0, 0]
  q: ring<u8, 4>
}
pool balls: Ball[4]
proc bump(inout x: i8) { x += 1 }
";

/// The D-NOT-SINGLE-KIND diagnostics of `src`, as `:line text-of-span`.
fn not_single(src: &str) -> Vec<String> {
    check(src)
        .0
        .iter()
        .filter(|d| d.code.name() == "D-NOT-SINGLE-KIND")
        .map(|d| {
            format!(
                ":{} {}",
                d.primary.line,
                &src[d.primary.start..d.primary.end]
            )
        })
        .collect()
}

/// A write through a pooled kind's name, in every form a place takes, is
/// one D-NOT-SINGLE-KIND spanning the place (the walk's write.rs ▸
/// place); a read in an expression (`kill Ball.mate`, the right side)
/// spans the kind, as the elaborator's read always did, and the hidden
/// read a `?.` write desugars to spans its place.
/// The ring method's receiver (`Ball.q.push(1)`) was accepted by the walk
/// too, since no place of the walk's reached it.
#[test]
fn every_write_through_a_pooled_kinds_name_is_refused_once() {
    let cases = [
        ("Ball.vx = 1", vec![":11 Ball.vx"]),
        ("Ball.vx += 1", vec![":11 Ball.vx"]),
        ("bump(&Ball.vx)", vec![":11 Ball.vx"]),
        ("Ball.at.x = 1", vec![":11 Ball.at.x"]),
        ("Ball.mate = none", vec![":11 Ball.mate"]),
        ("Ball.xs[0] = 1", vec![":11 Ball.xs[0]"]),
        ("Ball.q.push(1)", vec![":11 Ball.q"]),
        ("Ball.vx = Ball.vx", vec![":11 Ball.vx", ":11 Ball"]),
        ("kill Ball.mate", vec![":11 Ball"]),
        ("Ball.mate?.vx = 1", vec![":11 Ball.mate"]),
        ("Ball.mate?.vx += 1", vec![":11 Ball.mate"]),
    ];
    let mut wrong = Vec::new();
    for (stmt, want) in &cases {
        let src = format!("{POOLED}proc p() {{\n  {stmt}\n}}\n");
        let got = not_single(&src);
        if &got != want {
            wrong.push(format!("{stmt}: want {want:?}, got {got:?}"));
        }
    }
    // A single kind (no pool) is still written through its name, guarded.
    let single =
        "actor C 8x8 {\n  hp: u8 = 0\n}\nproc p() {\n  if C.alive {\n    C.hp = 1\n  }\n}\n";
    let got = diags(single);
    if !got.is_empty() {
        wrong.push(format!("a single kind's guarded write: got {got:?}"));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// `&Ball.mate?.vx` is refused for its chain (D-OPTIONAL-RESULT) and for
/// its pooled kind, both, as the walk gave.
#[test]
fn a_lend_through_a_chain_on_a_pooled_kind_is_refused_for_both() {
    let src = format!("{POOLED}proc p() {{\n  bump(&Ball.mate?.vx)\n}}\n");
    let ds = diags(&src);
    let mut codes: Vec<&str> = ds
        .iter()
        .map(|d| d.split(' ').next().unwrap_or(""))
        .collect();
    codes.sort_unstable();
    assert_eq!(codes, ["D-NOT-SINGLE-KIND", "D-OPTIONAL-RESULT"], "{ds:?}");
}

/// The place is still typed past a pooled kind's base, so a fault further
/// along it is its own report, as the walk gave both.
#[test]
fn a_place_past_a_pooled_kinds_base_keeps_its_own_fault() {
    let src = format!("{POOLED}proc p() {{\n  Ball.mate.vx = 1\n}}\n");
    let ds = diags(&src);
    let mut codes: Vec<&str> = ds
        .iter()
        .map(|d| d.split(' ').next().unwrap_or(""))
        .collect();
    codes.sort_unstable();
    assert_eq!(
        codes,
        ["D-NOT-SINGLE-KIND", "D-OPTIONAL-UNCHECKED"],
        "{ds:?}"
    );
}

/// A test's `set` may set what a body may not, but a pooled kind still has
/// no single slot to set.
#[test]
fn a_tests_set_of_a_pooled_kinds_field_is_refused() {
    let src = format!("{POOLED}test T \"t\" {{\n  set Ball.vx = 1\n}}\n");
    assert_eq!(not_single(&src), [":11 Ball.vx"]);
}

const DECLS: &str = "union Action { Fight(target: u8), Fire, Heal(target: u8), Run }
enum Mood { calm, angry }
record R { a: u8, m: Mood }
";

/// Each source's diagnostics must hold its line, and the program must not
/// run.
fn assert_each_holds(cases: &[(String, &str)]) {
    let mut wrong = Vec::new();
    for (src, want) in cases {
        let (ds, runnable) = check(src);
        let ds: Vec<String> = ds
            .iter()
            .map(|d| format!("{} :{} {}", d.code.name(), d.primary.line, d.message))
            .collect();
        if !ds.iter().any(|d| d == want) || runnable {
            wrong.push(format!("{src}want {want}\ngot {ds:?} runnable {runnable}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

/// A call's type is its callee's declared result whatever its arguments:
/// a record construction, a union variant with a refused payload, a call
/// with too many arguments, and a value stored from such a call is judged
/// where it lands.
#[test]
fn a_call_with_a_refused_argument_keeps_its_declared_type() {
    let cases = [
        (
            format!(
                "{DECLS}fn g() -> u8 {{\n  let r = R(true, Mood.calm)\n  match r.m {{\n    .calm => {{ return 1 }}\n  }}\n  return 0\n}}\n"
            ),
            "D-MATCH-NOT-EXHAUSTIVE :6 match on Mood misses angry",
        ),
        (
            format!(
                "{DECLS}fn g() -> u8 {{\n  let a = Action.Heal(true)\n  match a {{\n    .Fire => {{ return 1 }}\n  }}\n  return 0\n}}\n"
            ),
            "D-MATCH-NOT-EXHAUSTIVE :6 match on Action misses Fight, Heal, Run",
        ),
        (
            format!(
                "{DECLS}fn ok(x: u8) -> Mood {{ return Mood.calm }}\nfn g() -> u8 {{\n  match ok(1, 2) {{\n    .calm => {{ return 1 }}\n  }}\n  return 0\n}}\n"
            ),
            "D-MATCH-NOT-EXHAUSTIVE :6 match on Mood misses angry",
        ),
        (
            format!(
                "{DECLS}fn ok(x: u8) -> Mood {{ return Mood.calm }}\nfn g() -> u8 {{\n  let b: bool = ok(true)\n  return 0\n}}\n"
            ),
            "D-TYPE-MISMATCH :6 expected bool in local b, found Mood (ok(true))",
        ),
    ];
    assert_each_holds(&cases);
    // A callee with no known result stays poison: one report, no rule
    // judged against a guess.
    let src = format!(
        "{DECLS}fn g() -> u8 {{\n  match nosuch(1) {{\n    .calm => {{ return 1 }}\n  }}\n  return 0\n}}\n"
    );
    assert_eq!(diags(&src), ["D-UNKNOWN-NAME :5 nosuch is not declared"]);
}

const LOOPS: &str = "union Action { Fight(target: u8), Fire, Heal(target: u8), Run }
enum Mood { calm, angry }
enum Dir2 { up, down }
actor Ball 8x8 {
  vx: i8 = 0
}
pool balls: Ball[4]
var acts: Action[2]
var moods: Mood[3]
record Q { a: u8 }
table tb: Q (a) {
  X: 1
}
protocol Hit { vx: i8 }
";

/// A `for` pattern is judged against the loop's element (I5Z9Su): a
/// range's, a pool's, an array's, a table's row and a protocol's, the
/// index and element of a pair each against its own; the walk's reports,
/// where a user error was worded as the checker's gap.
#[test]
fn a_for_pattern_is_judged_against_its_element() {
    let cases = [
        (
            "for .calm in 0..3 { }",
            "D-UNKNOWN-NAME :16 u8.calm is not declared",
        ),
        (
            "for Mood.calm in 0..3 { }",
            "D-TYPE-MISMATCH :16 expected u8 in a for pattern, found Mood (Mood.calm)",
        ),
        (
            "for Mood.calm in balls { }",
            "D-TYPE-MISMATCH :16 expected Ball in a for pattern, found Mood (Mood.calm)",
        ),
        (
            "for .Heal in acts { }",
            "D-PATTERN-MISSING-PAYLOAD :16 pattern .Heal matches no value: Action.Heal carries a payload (target: u8)",
        ),
        (
            "for (i, .Heal) in acts { }",
            "D-PATTERN-MISSING-PAYLOAD :16 pattern .Heal matches no value: Action.Heal carries a payload (target: u8)",
        ),
        (
            "for (i, Mood.calm) in acts { }",
            "D-TYPE-MISMATCH :16 expected Action in a for pattern, found Mood (Mood.calm)",
        ),
        (
            "for Mood.calm in tb { }",
            "D-TYPE-MISMATCH :16 expected Q in a for pattern, found Mood (Mood.calm)",
        ),
        (
            "for (k, Mood.calm) in tb { }",
            "D-TYPE-MISMATCH :16 expected Q in a for pattern, found Mood (Mood.calm)",
        ),
        (
            "for Mood.calm in Hit { }",
            "D-TYPE-MISMATCH :16 expected Hit in a for pattern, found Mood (Mood.calm)",
        ),
    ];
    let mut wrong = Vec::new();
    for (stmt, want) in &cases {
        let src = format!("{LOOPS}proc p() {{\n  {stmt}\n}}\n");
        let ds = diags(&src);
        if ds != [*want] {
            wrong.push(format!("{stmt}: want [{want}], got {ds:?}"));
        }
    }
    // Plain binders in every `for` form stay clean once judged by type.
    let clean = format!(
        "{LOOPS}proc p() {{\n  for (i, m) in moods {{ }}\n  for m in moods {{ }}\n  for b in balls {{ }}\n  for (k, r) in tb {{ }}\n  for i in 0..3 {{ }}\n  for h in Hit {{ }}\n  for _ in acts {{ }}\n}}\n"
    );
    let ds = diags(&clean);
    if !ds.is_empty() {
        wrong.push(format!("plain binders: got {ds:?}"));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A `let` pattern with a written type is judged against that type; one
/// whose value is refused is judged against nothing; plain binders and a
/// tuple of them stay clean.
#[test]
fn a_let_pattern_is_judged_against_its_type() {
    let typed =
        format!("{LOOPS}fn g(d: Dir2) -> u8 {{\n  let Mood.calm: Dir2 = d\n  return 0\n}}\n");
    let ds = diags(&typed);
    assert!(
        ds.iter()
            .any(|d| d
                == "D-TYPE-MISMATCH :16 expected Dir2 in a let pattern, found Mood (Mood.calm)"),
        "{ds:?}"
    );
    let refused = format!("{LOOPS}fn g() -> u8 {{\n  let Mood.calm = nosuch\n  return 0\n}}\n");
    let codes: Vec<String> = diags(&refused)
        .iter()
        .map(|d| d.split(' ').next().unwrap_or("").to_owned())
        .collect();
    assert_eq!(codes, ["D-LET-REFUTABLE", "D-UNKNOWN-NAME"]);
    // A written type is the binding's whatever its value, as the walk read
    // it.
    let written =
        format!("{LOOPS}fn g() -> u8 {{\n  let Mood.calm: Dir2 = nosuch\n  return 0\n}}\n");
    let ds = diags(&written);
    assert!(
        ds.iter()
            .any(|d| d
                == "D-TYPE-MISMATCH :16 expected Dir2 in a let pattern, found Mood (Mood.calm)"),
        "{ds:?}"
    );
    let clean = format!(
        "{LOOPS}fn g(m: Mood) -> u8 {{\n  let x = m\n  let (a, b) = (1, m)\n  let calm = m\n  return a\n}}\n"
    );
    assert_eq!(diags(&clean), Vec::<String>::new());
}

/// D-RESERVED-NAME carries no item label wherever it is reported, the
/// pattern rule's included (rv77a nit): the walk's form.
#[test]
fn a_reserved_name_in_a_let_pattern_names_no_item() {
    let src = "fn g(n: u8) -> u8 {\n  let true = n\n  return 0\n}\n";
    let (ds, _) = check(src);
    let reserved: Vec<&Diagnostic> = ds
        .iter()
        .filter(|d| d.code.name() == "D-RESERVED-NAME")
        .collect();
    assert_eq!(reserved.len(), 1, "{ds:?}");
    assert!(reserved.iter().all(|d| d.item.is_none()), "{reserved:?}");
}
