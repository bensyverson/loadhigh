//! Review rv85: probes of d20970ae (D-BARE-MEMBER, D-UNION-EQUALITY, a
//! bare payload variant's D-ARG-COUNT and D-NEVER-NONE moved out of the
//! walk). The old behavior was read with `ldh check` built from a tree
//! exported at 2f99f93b (d20970ae's parent). Each probe is ignored with
//! its finding and asserts the behavior the walk had.

fn parses(src: &str) -> [ldh_syntax::Parse; 1] {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    [parse]
}

/// Each diagnostic as `CODE [spanned text] message`, in the checker's
/// order.
fn shown(src: &str) -> Vec<String> {
    ldh_check::check(&parses(src))
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{} [{}] {}",
                d.code.name(),
                &src[d.primary.start..d.primary.end],
                d.message
            )
        })
        .collect()
}

fn codes(src: &str, code: &str) -> Vec<String> {
    shown(src)
        .into_iter()
        .filter(|s| s.starts_with(&format!("{code} ")))
        .collect()
}

fn remedies(src: &str, code: &str) -> Vec<String> {
    ldh_check::check(&parses(src))
        .diagnostics
        .iter()
        .filter(|d| d.code.name() == code)
        .map(|d| d.remedy.clone().unwrap_or_default())
        .collect()
}

const BALL: &str = "actor Ball 8x8 {\n  wait 1\n}\npool balls: Ball[2]\n";
const OTHER: &str = "proc other() {\n  let x: u8 = true\n}\n";

// ---- F1: a parenthesized reference is no one's D-NEVER-NONE ------------

/// `if let d = (c)`, `c` a reference: the walk gave D-NEVER-NONE. The
/// elaborator reads Core, where parentheses are gone, so never_none.rs
/// takes `(c)` for a reference named alone and leaves it to the flow walk,
/// which judges only a CST `Expr::Name` (optional_never.rs): the clause is
/// refused as D-CHECKER-GAP ("refused, though no judge's rule"), and
/// beside another error it is refused by nothing at all.
#[test]
#[ignore = "rv85 F1: if let d = (c) of a reference is D-CHECKER-GAP, and nothing beside another error"]
fn rv85_a_parenthesized_reference_in_a_let_clause_is_never_none() {
    let src = format!("{BALL}proc a(c: Ball) {{\n  if let d = (c) {{\n  }}\n}}\n");
    assert_eq!(
        codes(&src, "D-CHECKER-GAP"),
        Vec::<String>::new(),
        "{:#?}",
        shown(&src)
    );
    assert_eq!(codes(&src, "D-NEVER-NONE").len(), 1, "{:#?}", shown(&src));
    let src = format!("{BALL}{OTHER}proc a(c: Ball) {{\n  if let d = (c) {{\n  }}\n}}\n");
    assert_eq!(codes(&src, "D-NEVER-NONE").len(), 1, "{:#?}", shown(&src));
}

/// The same for a `none =>` arm of `match (c)`.
#[test]
#[ignore = "rv85 F1: match (c) { none => } of a reference is D-CHECKER-GAP"]
fn rv85_a_none_arm_on_a_parenthesized_reference_is_never_none() {
    let src = format!(
        "{BALL}proc a(c: Ball) {{\n  match (c) {{\n    none => {{ return }}\n    _ => {{ return }}\n  }}\n}}\n"
    );
    assert_eq!(
        codes(&src, "D-CHECKER-GAP"),
        Vec::<String>::new(),
        "{:#?}",
        shown(&src)
    );
    assert_eq!(codes(&src, "D-NEVER-NONE").len(), 1, "{:#?}", shown(&src));
}

// ---- F2: `let` of a field or top-level var gets a second error ---------

/// `if let hp` of an actor's field and `if let V` of a top-level `var`:
/// the walk gave D-UNWRAP-NOT-LOCAL alone; let_clause.rs now also gives
/// D-NEVER-NONE for the clause (its last arm runs never_none_clause before
/// the unwrapped name's resolution is looked at), two errors for one
/// clause, whose remedies disagree ("drop let hp" and "bind a new name").
#[test]
#[ignore = "rv85 F2: if let of a field or top-level var gives D-NEVER-NONE beside D-UNWRAP-NOT-LOCAL"]
fn rv85_unwrapping_a_field_or_top_level_var_is_unwrap_not_local_alone() {
    for src in [
        "actor Ball 8x8 {\n  hp: u8 = 1\n  wait 1\n  if let hp {\n  }\n}\n",
        "var V: u8 = 3\nproc a() {\n  if let V {\n  }\n}\n",
    ] {
        assert_eq!(
            codes(src, "D-UNWRAP-NOT-LOCAL").len(),
            1,
            "{:#?}",
            shown(src)
        );
        assert_eq!(
            codes(src, "D-NEVER-NONE"),
            Vec::<String>::new(),
            "{:#?}",
            shown(src)
        );
    }
}

// ---- F3: D-BARE-MEMBER beside the D-UNKNOWN-NAME it should replace -----

/// `ms.push(cross)` on a ring of an enum, and `m < cross`: the walk gave
/// D-UNKNOWN-NAME alone; the elaborator now adds D-BARE-MEMBER at the
/// same name without withdrawing the D-UNKNOWN-NAME, two errors for one
/// name.
#[test]
#[ignore = "rv85 F3: push(cross) and m < cross give D-BARE-MEMBER and D-UNKNOWN-NAME at one name"]
fn rv85_a_bare_member_is_one_error_at_its_name() {
    let head = "enum Mood { calm, cross }\nvar m: Mood = .calm\nvar ms: ring<Mood, 4>\n";
    for body in ["  ms.push(cross)\n", "  let b = m < cross\n"] {
        let src = format!("{head}proc p() {{\n{body}}}\n");
        let at_cross: Vec<String> = shown(&src)
            .into_iter()
            .filter(|s| s.contains("[cross]"))
            .collect();
        let walk: Vec<&str> = ldh_check::core_lang::debug::walk_diagnostics(&parses(&src))
            .iter()
            .map(|d| d.code.name())
            .collect();
        assert_eq!(
            at_cross.len(),
            1,
            "{body}{at_cross:#?}\nthe walk's: {walk:?}"
        );
    }
}

// ---- F4: diagnostics lost beside D-UNION-EQUALITY -----------------------

/// `.Move` inside an `if` that is a side of `==`: the walk quieted only
/// the side itself (review rv13 H2), so the nested bare payload variant
/// was D-ARG-COUNT, as `Act.Move` in the same place still is.
#[test]
#[ignore = "rv85 F4: a == (if k { .Move } else { .Idle }) loses .Move's D-ARG-COUNT"]
fn rv85_a_bare_payload_variant_nested_in_a_compared_if_is_arg_count() {
    let head = "union Act { Idle, Move(by: i8) }\n";
    let src = format!(
        "{head}proc p(a: Act, k: bool) {{\n  if a == (if k {{ .Move }} else {{ .Idle }}) {{\n  }}\n}}\n"
    );
    assert_eq!(codes(&src, "D-ARG-COUNT").len(), 1, "{:#?}", shown(&src));
}

/// `a == Move(by: 1)`: the walk gave D-BARE-MEMBER at `Move` beside
/// D-UNION-EQUALITY; now nothing names the bare variant (no D-BARE-MEMBER,
/// no D-UNKNOWN-NAME), as it still does for `a == Move`.
#[test]
#[ignore = "rv85 F4: a == Move(by: 1) loses its D-BARE-MEMBER"]
fn rv85_a_bare_variant_call_compared_is_bare_member() {
    let src =
        "union Act { Idle, Move(by: i8) }\nproc p(a: Act) {\n  if a == Move(by: 1) {\n  }\n}\n";
    assert_eq!(codes(src, "D-BARE-MEMBER").len(), 1, "{:#?}", shown(src));
}

/// `if let b = g == .Idle`: the walk gave D-NEVER-NONE (a bool is never
/// none) beside D-UNION-EQUALITY; the comparison is now typed Unknown, so
/// the clause's error is gone.
#[test]
#[ignore = "rv85 F4: if let b = g == .Idle loses D-NEVER-NONE beside D-UNION-EQUALITY"]
fn rv85_a_let_clause_of_a_refused_union_comparison_is_never_none() {
    let src = "union Act { Idle, Move(by: i8) }\nvar g: Act = .Idle\nproc p() {\n  if let b = g == .Idle {\n  }\n}\n";
    assert_eq!(codes(src, "D-UNION-EQUALITY").len(), 1, "{:#?}", shown(src));
    assert_eq!(codes(src, "D-NEVER-NONE").len(), 1, "{:#?}", shown(src));
}

// ---- F5: wording moved off the walk's --------------------------------

/// `match 3 { none => }`: the walk said "(it is a number)", as the let
/// clause still does; none_arm_rule says "(its type is u8)".
#[test]
#[ignore = "rv85 F5: match 3 { none => } says its type is u8, not it is a number"]
fn rv85_a_none_arm_on_a_number_literal_says_it_is_a_number() {
    let src = "proc a() {\n  match 3 {\n    none => { return }\n    _ => { return }\n  }\n}\n";
    assert_eq!(
        codes(src, "D-NEVER-NONE"),
        ["D-NEVER-NONE [none] 3 cannot be none here (it is a number), so none => never matches"],
        "{:#?}",
        shown(src)
    );
}

/// A parenthesized subject loses its parentheses in D-UNION-EQUALITY's
/// remedy (Core has none), so an `if` subject's `is` test is written
/// without the parentheses it needs.
#[test]
#[ignore = "rv85 F5: D-UNION-EQUALITY's remedy drops a subject's parentheses: write if k { .. } else { .. } is .Variant"]
fn rv85_union_equality_remedy_keeps_the_subjects_parentheses() {
    let src = "union Act { Idle, Move(by: i8) }\nproc p(a: Act, k: bool) {\n  if (if k { Act.Move(by: 1) } else { Act.Idle }) == a {\n  }\n}\n";
    let r = remedies(src, "D-UNION-EQUALITY");
    assert_eq!(r.len(), 1, "{:#?}", shown(src));
    assert!(r[0].starts_with("write (if k"), "{r:?}");
}

// ---- Sound: what was checked and holds ----------------------------------

/// Each moved code is reported once beside another error starting at the
/// same place, and keeps the walk's span.
#[test]
fn rv85_moved_codes_once_beside_an_error_at_the_same_start() {
    let src =
        "enum Mood { calm, cross }\nvar m: Mood = .calm\nproc p() {\n  let q: u8 = m == cross\n}\n";
    assert_eq!(codes(src, "D-BARE-MEMBER").len(), 1, "{:#?}", shown(src));
    let src = "union Act { Idle, Move(by: i8) }\nproc p(a: Act) {\n  let q: u8 = a == .Move\n}\n";
    assert_eq!(codes(src, "D-UNION-EQUALITY").len(), 1, "{:#?}", shown(src));
    let src = "proc a(n: u8) {\n  if let x = 5 {\n    let q: u8 = true\n  }\n}\n";
    assert_eq!(codes(src, "D-NEVER-NONE").len(), 1, "{:#?}", shown(src));
}
