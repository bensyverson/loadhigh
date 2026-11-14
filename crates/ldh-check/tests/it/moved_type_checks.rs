//! Type-dependent checks the walk over the CST gave alone, moved out of it
//! (question 428 (c), leaf `n3OK3g`, fifth slice; design part 12 ▸ Where
//! the checks no judge owns live): each keeps the walk's wording, span,
//! item and severity. What each move newly reaches: a report beside
//! another error, which must stay one report, and the forms near it that
//! must stay as they were.

use ldh_diag::Diagnostic;

/// A refused statement put beside each case, an error the walk still
/// gives.
const OTHER: &str = "proc other() {\n  let x: u8 = true\n}\n";

fn parses(src: &str) -> [ldh_syntax::Parse; 1] {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    [parse]
}

fn diags(src: &str) -> Vec<Diagnostic> {
    ldh_check::check(&parses(src)).diagnostics
}

/// Each diagnostic in `src`, as `CODE item: [spanned text] message`.
fn all(src: &str) -> Vec<String> {
    diags(src)
        .iter()
        .map(|d| {
            format!(
                "{} {}: [{}] {}",
                d.code.name(),
                d.item.as_deref().unwrap_or(""),
                &src[d.primary.start..d.primary.end],
                d.message
            )
        })
        .collect()
}

/// Each diagnostic of `code` in `src`, as `item: [spanned text] message`.
fn reports(src: &str, code: &str) -> Vec<String> {
    let prefix = format!("{code} ");
    all(src)
        .into_iter()
        .filter_map(|d| d.strip_prefix(&prefix).map(str::to_owned))
        .collect()
}

/// The walk alone gives no diagnostic of `code` for `src`.
fn not_the_walks(src: &str, code: &str) {
    let walk = ldh_check::core_lang::debug::walk_diagnostics(&parses(src));
    let codes: Vec<&str> = walk.iter().map(|d| d.code.name()).collect();
    assert!(!codes.contains(&code), "{src}{codes:?}");
}

// ---- D-BARE-MEMBER --------------------------------------------------------

const MOODS: &str = "enum Mood { calm, cross }\nunion Action { Run, Heal(target: u8) }\nvar m: Mood = .calm\nproc f(x: Mood) {\n}\n";
const CROSS: &str =
    "[cross] cross is a member of Mood, written .cross; a bare name is never a member or variant";

/// Every position that expects an enum or union: a return, an assignment,
/// a `let`'s annotation (a bare name and a bare variant's call), the right
/// side of `==`, an argument.
#[test]
fn a_bare_member_is_not_the_walks_at_each_position() {
    let src = format!(
        "{MOODS}fn g() -> Mood {{\n  return cross\n}}\nproc p() {{\n  m = cross\n  let x: Action = Run\n  let y: Action = Heal(target: 1)\n  let b = m == cross\n  f(cross)\n}}\n"
    );
    not_the_walks(&src, "D-BARE-MEMBER");
    assert_eq!(
        reports(&src, "D-BARE-MEMBER"),
        [
            format!("fn g: {CROSS}"),
            format!("proc p: {CROSS}"),
            "proc p: [Run] Run is a variant of Action, written .Run; a bare name is never a member or variant".to_owned(),
            "proc p: [Heal] Heal is a variant of Action, written .Heal; a bare name is never a member or variant".to_owned(),
            format!("proc p: {CROSS}"),
            format!("proc p: {CROSS}"),
        ],
        "{:#?}",
        all(&src)
    );
    assert_eq!(reports(&src, "D-UNKNOWN-NAME"), Vec::<String>::new());
}

/// Beside another error the report stays, once, with its fix, and no
/// D-UNKNOWN-NAME stands at the name.
#[test]
fn a_bare_member_beside_another_error_is_reported_once_with_its_fix() {
    let src = format!("{MOODS}{OTHER}proc p() {{\n  m = cross\n}}\n");
    assert_eq!(reports(&src, "D-BARE-MEMBER"), [format!("proc p: {CROSS}")]);
    assert_eq!(reports(&src, "D-UNKNOWN-NAME"), Vec::<String>::new());
    let d: Vec<Diagnostic> = diags(&src)
        .into_iter()
        .filter(|d| d.code.name() == "D-BARE-MEMBER")
        .collect();
    assert_eq!(d[0].fixes.len(), 1);
    assert_eq!(d[0].fixes[0].replacement, ".");
}

/// A bare name that is no member of the expected type stays D-UNKNOWN-NAME,
/// and so does one on the left of `==` or `!=`, which its partner does not
/// type (the walk's reading), and one beside `.member`, which no side types.
#[test]
fn a_name_no_partner_types_stays_unknown() {
    let src = format!(
        "{MOODS}proc p() {{\n  let d = m == nope\n  let k = cross != m\n  let c = cross == .calm\n}}\n"
    );
    assert_eq!(reports(&src, "D-BARE-MEMBER"), Vec::<String>::new());
    assert_eq!(
        reports(&src, "D-UNKNOWN-NAME"),
        [
            "proc p: [nope] nope is not declared",
            "proc p: [cross] cross is not declared",
            "proc p: [cross] cross is not declared",
        ],
        "{:#?}",
        all(&src)
    );
    assert_eq!(reports(&src, "D-ANNOTATION-NEEDED"), Vec::<String>::new());
}

/// A frame of the actor's sprite named like a member of the expected enum
/// is the member written bare (rulings ▸ Forty-second round 4), beside
/// another error too.
#[test]
fn a_frame_named_like_a_member_is_a_bare_member_beside_another_error() {
    let src = format!(
        "game Drawing {{ target: dmg, edition: 1 }}\nsprite hero 8x8 (stand, walk1) {{\n  walk: [stand, walk1] every 8\n}}\nenum Pose {{ stand, sit }}\nactor Hero 8x8 sprite hero {{\n  pose: Pose = .sit\n  every frame {{ pose = stand }}\n}}\n{OTHER}"
    );
    not_the_walks(&src, "D-BARE-MEMBER");
    assert_eq!(
        reports(&src, "D-BARE-MEMBER"),
        [
            "actor Hero, handler every frame: [stand] stand is a member of Pose, written .stand; a bare name is never a member or variant"
        ],
        "{:#?}",
        all(&src)
    );
    assert_eq!(all(&src).len(), 2, "{:#?}", all(&src));
}

// ---- D-UNION-EQUALITY ------------------------------------------------------

const ACT: &str = "union Act { Idle, Move(by: i8) }\nunion Pl { A, B }\nvar r: ring<Act, 4>\n";

/// Each diagnostic of `code` in `src`, as `[spanned text] remedy`.
fn remedies(src: &str, code: &str) -> Vec<String> {
    diags(src)
        .iter()
        .filter(|d| d.code.name() == code)
        .map(|d| {
            format!(
                "[{}] {}",
                &src[d.primary.start..d.primary.end],
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

/// Every spelling the walk refused: a variant on either side, with or
/// without its payload, qualified or not, a bare name spelling a variant,
/// two variants, a union with no payload, and a ring's optional `pop()`.
#[test]
fn union_equality_is_not_the_walks_in_any_spelling() {
    let src = format!(
        "{ACT}proc p(a: Act, b: Pl, k: bool) {{\n  if a == .Move {{\n  }}\n  if a != Act.Move {{\n  }}\n  if .Move(by: 1) == a {{\n  }}\n  if k || Act.Move == a {{\n  }}\n  if a == .Nope {{\n  }}\n  if b == A {{\n  }}\n  if Pl.A == Pl.B {{\n  }}\n  if b != b {{\n  }}\n  if r.pop() == Act.Idle {{\n  }}\n}}\n"
    );
    not_the_walks(&src, "D-UNION-EQUALITY");
    let pay = "or match on a to read its payload";
    assert_eq!(
        remedies(&src, "D-UNION-EQUALITY"),
        [
            format!("[a == .Move] write a is .Move, {pay}"),
            format!("[a != Act.Move] write !(a is .Move), {pay}"),
            format!("[.Move(by: 1) == a] write a is .Move, {pay}"),
            format!("[Act.Move == a] write a is .Move, {pay}"),
            format!("[a == .Nope] write a is .Variant, {pay}"),
            "[b == A] write b is .A, or match on b".to_owned(),
            "[Pl.A == Pl.B] test a value of Pl with is, or match on it".to_owned(),
            "[b != b] write !(b is .B), or match on b".to_owned(),
            "[r.pop() == Act.Idle] write r.pop() is .Idle, or match on r.pop() to read its payload"
                .to_owned(),
        ],
        "{:#?}",
        all(&src)
    );
    assert_eq!(reports(&src, "D-ARG-COUNT"), Vec::<String>::new());
}

/// Beside another error the report stays, once, naming its item.
#[test]
fn union_equality_beside_another_error_is_reported_once() {
    let src = format!("{ACT}{OTHER}proc p(a: Act) {{\n  if a == .Idle {{\n  }}\n}}\n");
    assert_eq!(
        reports(&src, "D-UNION-EQUALITY"),
        [
            "proc p: [a == .Idle] a == .Idle compares union Act with ==; a union is tested with is or match"
        ],
        "{:#?}",
        all(&src)
    );
}

/// A menu's result compared with a `Choice` variant is D-UNION-EQUALITY
/// alone: `Choice` is a union, the same on both sides (no D-TYPE-MISMATCH
/// "expected Choice, found Choice").
#[test]
fn a_menu_result_compared_with_a_choice_variant_is_union_equality_alone() {
    let src = "scene S {\n  messages rows 4 at row 14\n  let c = await menu [\"A\", \"B\"] at (1, 15)\n  if c == Choice.Pick(index: 1) {\n  }\n  goto S\n}\nstart S\n";
    assert_eq!(
        all(src),
        [
            "D-UNION-EQUALITY scene S: [c == Choice.Pick(index: 1)] c == Choice.Pick(index: 1) compares union Choice with ==; a union is tested with is or match"
        ],
    );
}

/// A union beside a value of another known type stays the judge's
/// D-TYPE-MISMATCH, and beside `none` too.
#[test]
fn a_union_beside_another_type_or_none_stays_a_mismatch() {
    let src = format!(
        "{ACT}proc p(a: Act, b: Pl) {{\n  if a == b {{\n  }}\n  if a == none {{\n  }}\n  if a == 1 {{\n  }}\n}}\n"
    );
    assert_eq!(
        reports(&src, "D-UNION-EQUALITY"),
        Vec::<String>::new(),
        "{:#?}",
        all(&src)
    );
    assert_eq!(
        reports(&src, "D-TYPE-MISMATCH").len(),
        3,
        "{:#?}",
        all(&src)
    );
}

// ---- D-ARG-COUNT for a payload variant written bare -------------------------

const BY: &str = "Act.Move: nothing is passed for by: i8, declared without a default";

/// As a value anywhere but a side of `==` or `!=`: an assignment, an
/// argument, a ring's push in both spellings, a call's argument inside a
/// compared side, a payload inside one.
#[test]
fn a_bare_payload_variant_is_not_the_walks_arg_count() {
    let src = format!(
        "{ACT}union W {{ N, Wrap(t: Act) }}\nvar g: Act = .Idle\nproc q(x: Act) {{\n}}\nfn f(x: Act) -> Act {{\n  return x\n}}\nproc p(w: W) {{\n  g = Act.Move\n  q(.Move)\n  r.push(.Move)\n  r.push(Act.Move)\n  if g == f(.Move) {{\n  }}\n  if w == .Wrap(t: .Move) {{\n  }}\n}}\n"
    );
    not_the_walks(&src, "D-ARG-COUNT");
    assert_eq!(
        reports(&src, "D-ARG-COUNT"),
        [
            format!("proc p: [Act.Move] {BY}"),
            format!("proc p: [.Move] {BY}"),
            format!("proc p: [.Move] {BY}"),
            format!("proc p: [Act.Move] {BY}"),
            format!("proc p: [.Move] {BY}"),
            format!("proc p: [.Move] {BY}"),
        ],
        "{:#?}",
        all(&src)
    );
}

/// Beside another error it stays, once; in a cell of a column
/// D-TABLE-PAYLOAD-UNION refuses it says nothing more.
#[test]
fn a_bare_payload_variant_beside_another_error_or_in_a_refused_column() {
    let src = format!(
        "{ACT}{OTHER}proc p() {{\n  r.push(.Move)\n}}\nrecord R {{ a: Act }}\ntable rows: R (a) {{ ONE: .Move }}\n"
    );
    assert_eq!(
        reports(&src, "D-ARG-COUNT"),
        [format!("proc p: [.Move] {BY}")],
        "{:#?}",
        all(&src)
    );
    assert_eq!(
        reports(&src, "D-TABLE-PAYLOAD-UNION").len(),
        1,
        "{:#?}",
        all(&src)
    );
}

// ---- D-NEVER-NONE for a value that is no optional ---------------------------

const BALLS: &str = "enum Mood { calm, cross }\nlet K: u8 = 3\nactor Ball 8x8 {\n  wait 1\n}\npool balls: Ball[2]\nproc helper() {\n}\nfn first(b: Ball) -> Ball {\n  return b\n}\n";

/// Every form the walk refused: a clause binding a number, a typed value,
/// a call's reference, a tuple of binders; `let n` of a local, a constant,
/// a proc; a `none =>` arm on a number and an enum.
#[test]
fn never_none_of_a_value_is_not_the_walks_in_any_form() {
    let src = format!(
        "{BALLS}proc a(n: u8, c: Ball, m: Mood) {{\n  if let x = 5 {{\n  }}\n  if let y = n + 1 {{\n  }}\n  guard let z = first(c) else {{ return }}\n  if let n {{\n  }}\n  if let K {{\n  }}\n  if let helper {{\n  }}\n  match n {{\n    none => {{ return }}\n    _ => {{ return }}\n  }}\n}}\nproc b(m: Mood) {{\n  match m {{\n    none => {{ return }}\n    _ => {{ return }}\n  }}\n}}\n"
    );
    not_the_walks(&src, "D-NEVER-NONE");
    assert_eq!(
        reports(&src, "D-NEVER-NONE"),
        [
            "proc a: [let x = 5] 5 cannot be none here (it is a number), so let x = 5 always holds",
            "proc a: [let y = n + 1] n + 1 cannot be none here (its type is u8), so let y = n + 1 always holds",
            "proc a: [let z = first(c)] first(c) cannot be none here (its type is Ball), so let z = first(c) always holds",
            "proc a: [let n] n cannot be none here (its type is u8), so let n always holds",
            "proc a: [let K] K cannot be none here (its type is u8), so let K always holds",
            "proc a: [let helper] helper cannot be none here (it names a proc), so let helper always holds",
            "proc a: [none] n cannot be none here (its type is u8), so none => never matches",
            "proc b: [none] m cannot be none here (its type is Mood), so none => never matches",
        ],
        "{:#?}",
        all(&src)
    );
}

/// Beside another error each stays, once; a reference named alone is the
/// flow walk's, reported once too.
#[test]
fn never_none_beside_another_error_is_reported_once() {
    let src = format!(
        "{BALLS}{OTHER}proc a(n: u8, c: Ball) {{\n  if let x = n {{\n  }}\n  if let d = c {{\n  }}\n}}\n"
    );
    assert_eq!(
        reports(&src, "D-NEVER-NONE"),
        [
            "proc a: [let x = n] n cannot be none here (its type is u8), so let x = n always holds",
            "proc a: [let d = c] c cannot be none here (its type is Ball), so let d = c always holds",
        ],
        "{:#?}",
        all(&src)
    );
}

/// A tuple of binders over a number cannot match, so the pattern's
/// D-TYPE-MISMATCH (question 432) is the clause's one report, with no
/// D-NEVER-NONE beside it (leaf euBf3Q's integrator note: a double report).
#[test]
fn a_tuple_of_binders_bound_from_a_number_is_the_mismatch_alone() {
    let src = format!("{BALLS}proc a(m: u8) {{\n  if let (x, y) = m {{\n  }}\n}}\n");
    assert!(reports(&src, "D-NEVER-NONE").is_empty(), "{:#?}", all(&src));
    assert_eq!(
        reports(&src, "D-TYPE-MISMATCH").len(),
        1,
        "{:#?}",
        all(&src)
    );
}
