//! Rulings ▸ Twenty-fourth round 1 and 3 (open questions 18 and 21) and the
//! Twenty-fifth round 1 and 5 (question 22 as Swift-style members): D-NARROWING
//! names what the place is, D-UNKNOWN-NAME's nearest clause is optional,
//! D-TYPE-MISMATCH fires on assignments and arguments with a fix where the
//! conversion is exact, and `.member` resolves against the expected type alone,
//! with D-ANNOTATION-NEEDED where there is none and D-BARE-MEMBER where a bare
//! name is written for a member (open question 37).

use ldh_diag::Diagnostic;

use super::shadow::until_cut_over;

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    parse
}

fn full(src: &str) -> Vec<Diagnostic> {
    let parses = [parse_ok(src)];
    ldh_check::check(&parses).diagnostics
}

fn codes(src: &str) -> Vec<String> {
    full(src)
        .iter()
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect()
}

#[track_caller]
fn clean(src: &str) {
    assert!(codes(src).is_empty(), "{src}\n{:?}", codes(src));
}

/// The one diagnostic `src` gives, which has `code`.
#[track_caller]
fn one(src: &str, code: &str) -> Diagnostic {
    let all = full(src);
    assert_eq!(all.len(), 1, "{src}\n{:?}", codes(src));
    let d = all.into_iter().next().unwrap();
    assert_eq!(d.code.name(), code, "{}", d.message);
    d
}

/// The source with every fix applied.
fn fixed(src: &str) -> String {
    let mut edits: Vec<_> = full(src).into_iter().flat_map(|d| d.fixes).collect();
    edits.sort_by_key(|e| std::cmp::Reverse(e.span.start));
    let mut out = src.to_owned();
    for e in edits {
        out.replace_range(e.span.start..e.span.end, &e.replacement);
    }
    out
}

const DECLS: &str = "union Action { Fight(target: u8), Fire, Heal(target: u8), Run }\nenum Mood { calm, angry }\nrecord Stats { hp: u8, atk: u8 }\nrecord Cell { x: u8, y: u8 }\n";

fn prog(body: &str) -> String {
    format!(
        "{DECLS}proc face(d: Dir) {{ }}\nproc step(n: u8) {{ }}\nproc f(a: Action, m: Mood, c: Cell, flag: bool, k: u8) {{\n{body}\n}}\n"
    )
}

// ---- 18: templates --------------------------------------------------------

// A u8 difference is a u8 under the hard line (rulings ▸ Fifty-second
// round 1), so these narrow a u16 into the u8.

#[test]
fn narrowing_into_a_program_wide_var_says_var() {
    let src = "var hp: u8 = 0\nproc f(d: u16) {\n  hp = d - 1\n}\n";
    let d = one(src, "D-NARROWING");
    assert_eq!(d.message, "assigning u16 (d - 1) to u8 var hp loses bits");
}

#[test]
fn narrowing_into_a_local_says_local() {
    let src = "proc f(d: u16) {\n  var x: u8 = 0\n  x = d - 1\n}\n";
    let d = one(src, "D-NARROWING");
    assert_eq!(d.message, "assigning u16 (d - 1) to u8 local x loses bits");
}

#[test]
fn narrowing_into_a_field_says_field() {
    let src =
        "actor A 8x8 {\n  hp: u8 = 3\n  big: u16 = 0\n  on press a {\n    hp = big - 1\n  }\n}\n";
    let d = one(src, "D-NARROWING");
    assert_eq!(
        d.message,
        "assigning u16 (big - 1) to u8 field hp loses bits"
    );
}

#[test]
fn an_unknown_name_with_nothing_near_has_no_nearest_clause() {
    let d = one("proc f() {\n  zqxwv()\n}\n", "D-UNKNOWN-NAME");
    assert_eq!(d.message, "zqxwv is not declared");
}

// ---- 21: D-TYPE-MISMATCH ----------------------------------------------------

#[test]
fn a_bool_assigned_to_an_integer_is_a_mismatch_fixed_by_as() {
    let src = prog("  var n: u8 = 0\n  n = flag");
    let d = one(&src, "D-TYPE-MISMATCH");
    assert_eq!(d.message, "expected u8 in local n, found bool (flag)");
    let out = fixed(&src);
    assert!(out.contains("n = flag as u8"), "{out}");
    clean(&out);
}

#[test]
fn a_compound_bool_gets_parentheses_in_its_fix() {
    let src = prog("  let n: u8 = k > 3");
    one(&src, "D-TYPE-MISMATCH");
    let out = fixed(&src);
    assert!(out.contains("let n: u8 = (k > 3) as u8"), "{out}");
    clean(&out);
}

#[test]
fn a_record_of_another_type_is_a_mismatch_with_no_fix() {
    let d = one(&prog("  let s: Stats = c"), "D-TYPE-MISMATCH");
    assert_eq!(d.message, "expected Stats in local s, found Cell (c)");
    assert!(d.fixes.is_empty());
}

#[test]
fn an_integer_into_an_enum_is_a_mismatch_with_no_fix() {
    let d = one(&prog("  let e: Mood = k"), "D-TYPE-MISMATCH");
    assert!(d.fixes.is_empty(), "as Mood is interpreter-checked");
}

#[test]
fn an_argument_of_the_wrong_type_is_a_mismatch() {
    let src = prog("  step(flag)");
    let d = one(&src, "D-TYPE-MISMATCH");
    assert_eq!(
        d.message,
        "expected u8 in argument n of step, found bool (flag)"
    );
    let out = fixed(&src);
    assert!(out.contains("step(flag as u8)"), "{out}");
    clean(&out);
}

#[test]
fn a_labeled_construction_argument_is_checked_against_its_field() {
    let d = one(
        &prog("  let s = Stats(hp: flag, atk: 1)"),
        "D-TYPE-MISMATCH",
    );
    assert_eq!(
        d.message,
        "expected u8 in argument hp of Stats, found bool (flag)"
    );
}

/// Guard: conversions the language makes implicitly are not mismatches.
/// An integer into `px` is not one (rulings ▸ Fifty-ninth round 2: an
/// integer value never goes into `fx` or `px` implicitly); `let p: px = k`
/// was in the clean list, and the elaborator refuses it.
#[test]
fn widenings_upcasts_and_unknowns_are_not_mismatches() {
    clean(&prog(
        "  let w: u16 = k\n  let p: px = k as px\n  let s: Stats = Stats(hp: k, atk: 2)",
    ));
    let refused: Vec<String> = codes(&prog("  let p: px = k"))
        .iter()
        .map(|c| c.split(':').next().unwrap_or("").to_owned())
        .collect();
    assert_eq!(
        refused,
        until_cut_over(vec![], vec!["D-TYPE-MISMATCH".to_owned()])
    );
    clean(
        "protocol Talkable { mood: u8 }\nactor Npc: Talkable 8x8 {\n  mood: u8 = 0\n}\nproc talk(t: Talkable) { }\nproc f(n: Npc) {\n  let t: Talkable = n\n  talk(n)\n}\n",
    );
}

// ---- 22: Swift-style members ------------------------------------------------

#[test]
fn a_member_resolves_against_the_expected_type() {
    clean(&prog(
        "  let d: Dir = .down\n  face(.up)\n  var e = m\n  e = .angry\n  if m == .calm { face(.left) }\n  if .calm == m { face(.right) }\n  let o: Dir? = .up\n  let x: Action = .Fight(target: 3)",
    ));
    clean("fn way() -> Dir {\n  return .left\n}\n");
}

#[test]
fn a_member_with_no_expected_type_needs_an_annotation() {
    let src = prog("  let d = .down\n  face(d)");
    let d = one(&src, "D-ANNOTATION-NEEDED");
    assert_eq!(
        d.message,
        "the type of d is not known here: .down needs an expected type"
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some("write the type: let d: Dir = .down")
    );
    let out = fixed(&src);
    assert!(out.contains("let d: Dir = .down"), "{out}");
    clean(&out);
}

#[test]
fn a_member_two_types_declare_needs_an_annotation_and_gets_no_fix() {
    let src = "enum A { up, side }\nproc f() {\n  let d = .up\n}\n";
    let d = one(src, "D-ANNOTATION-NEEDED");
    assert!(d.fixes.is_empty());
}

#[test]
fn a_member_the_type_lacks_is_an_unknown_name() {
    let d = one(&prog("  face(.sideways)"), "D-UNKNOWN-NAME");
    assert!(
        d.message.starts_with("Dir.sideways is not declared"),
        "{}",
        d.message
    );
    let d = one(&prog("  let e: Mood = Mood.nosuch"), "D-UNKNOWN-NAME");
    assert!(
        d.message.starts_with("Mood.nosuch is not declared"),
        "{}",
        d.message
    );
}

#[test]
fn match_arms_name_members_with_a_dot() {
    clean(&prog(
        "  match a {\n    .Fight(t) => step(t)\n    .Fire => step(1)\n    Action.Heal(_) => step(2)\n    .Run => step(3)\n  }\n  match m {\n    .calm => step(1)\n    .angry => step(2)\n  }",
    ));
    let d = one(
        &prog("  match m {\n    .calm => step(1)\n  }"),
        "D-MATCH-NOT-EXHAUSTIVE",
    );
    assert_eq!(d.message, "match on Mood misses angry");
}

#[test]
fn a_dotted_payload_variant_with_no_payload_pattern_is_missing_it() {
    let src = prog("  if let .Heal = a { step(1) }");
    let d = one(&src, "D-PATTERN-MISSING-PAYLOAD");
    assert!(
        d.message.starts_with("pattern .Heal matches no value"),
        "{}",
        d.message
    );
    assert!(fixed(&src).contains("if let .Heal(_) = a"));
}

#[test]
fn a_bare_name_naming_a_member_of_the_matched_type_is_a_bare_member() {
    let src = prog("  match a {\n    Fire => step(1)\n    _ => step(2)\n  }");
    let d = one(&src, "D-BARE-MEMBER");
    assert_eq!(
        d.message,
        "Fire is a variant of Action, written .Fire; a bare name is never a member or variant"
    );
    let out = fixed(&src);
    assert!(out.contains(".Fire => step(1)"), "{out}");
    clean(&out);
    let src = prog("  if let Heal(t) = a { step(t) }");
    one(&src, "D-BARE-MEMBER");
    clean(&fixed(&src));
}

#[test]
fn a_bare_name_for_a_member_in_an_expression_is_a_bare_member() {
    let src = prog("  let x: Action = Run\n  let y: Action = Heal(target: 1)");
    let ds = full(&src);
    assert_eq!(ds.len(), 2, "{:?}", codes(&src));
    assert!(ds.iter().all(|d| d.code.name() == "D-BARE-MEMBER"));
    clean(&fixed(&src));
}

/// Guard: a bare name binds; a member of a type that is not the matched
/// value's is no reason to refuse it (no action at a distance).
#[test]
fn a_binder_named_like_a_member_of_another_type_binds() {
    clean(
        "fn try_move() -> bool {\n  return true\n}\nproc f() {\n  let down = try_move()\n  let up = down\n}\n",
    );
}

// ---- 23: single kinds outside an owner ------------------------------------

/// Guard, green on its first run: ldh-check part 1 implemented open
/// question 23 provisionally, and the ruling confirms it. A test is exempt,
/// and a top-level callable must guard within its own body.
#[test]
fn a_test_is_exempt_and_a_top_level_proc_must_guard() {
    clean(
        "actor B 8x8 {\n  hp: u8 = 0\n}\nscene S {\n  spawn B\n}\ntest t \"reads B\" in S {\n  tick 2\n  expect B.hp == 0\n}\n",
    );
    one(
        "actor B 8x8 {\n  hp: u8 = 0\n}\nproc f() {\n  let h = B.hp\n}\n",
        "D-SINGLE-KIND-UNGUARDED",
    );
}
