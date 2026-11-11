//! Probes from the independent review rv13 of a2f99e2 (the Fortieth round's
//! checker codes). Each is `#[ignore]`d and states what it shows and which
//! design text it contradicts; a probe that fails shows the finding, and
//! becomes the fix's red test. Leaf `06tGCO` fixed all but one, still
//! ignored with its reason; the depth probe moved to tests/depth.rs, and
//! the tests after the probes are the fix's own.

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses).diagnostics
}

/// Each diagnostic as `CODE: message | remedy :line`.
fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| {
            format!(
                "{}: {} | {} :{}",
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or(""),
                d.primary.line
            )
        })
        .collect()
}

fn of(src: &str, code: &str) -> Vec<Diagnostic> {
    checked(src)
        .into_iter()
        .filter(|d| d.code.name() == code)
        .collect()
}

const ACT: &str = "union Act { Idle, Move(by: i8) }\nunion Two { One, Pair(n: u8) }\n";

// ---- lost diagnostics: quiet_payload reaches nested expressions ------------

/// `a == f(.Pair)`: `.Pair` is a payload variant written bare as a call's
/// argument, D-ARG-COUNT (rulings ▸ Fortieth round 8, "a variant that needs
/// a payload written bare as a value is D-ARG-COUNT"), as `let c: Act =
/// f(.Pair)` reports. On the right of a union comparison it is silent:
/// `expr_quietly` (variant_args.rs) holds `quiet_payload` for the whole
/// operand, not only its top-level variant. 08 ▸ D-UNION-EQUALITY says only
/// "the variant side says nothing more" of the compared variant itself.
#[test]
fn a_bare_payload_variant_in_a_call_argument_of_a_compared_operand_reports() {
    let src = format!(
        "{ACT}fn f(x: Two) -> Act {{\n  return .Idle\n}}\nproc p(a: Act) {{\n  if a == f(.Pair) {{\n  }}\n}}\n"
    );
    assert_eq!(of(&src, "D-ARG-COUNT").len(), 1, "{:#?}", all(&src));
}

/// `a == .Wrap(t: .Pair)`: the inner `.Pair` is a bare payload variant in a
/// payload argument, D-ARG-COUNT as in `let b: Act = .Wrap(t: .Pair)`;
/// inside the compared operand it is silent (same cause).
#[test]
fn a_bare_payload_variant_nested_in_a_compared_payload_reports() {
    let src = "union Two { One, Pair(n: u8) }\nunion Act { Idle, Wrap(t: Two) }\nproc p(a: Act) {\n  if a == .Wrap(t: .Pair) {\n  }\n}\n";
    assert_eq!(of(src, "D-ARG-COUNT").len(), 1, "{:#?}", all(src));
}

// ---- a twin spelling missed: the union on the right only ------------------

/// `c == Choice.Pick(index: 1)`, `c` a menu's result (a Choice by 04 §9 and
/// `ldh help text`, though the checker types it Unknown): D-UNION-EQUALITY
/// fires for `Choice.Pick(index: 1) == c` but not for this spelling. 03 ▸
/// Records and 08 say "with a union on either side". union_eq.rs ▸
/// `compared` tests only the left side's type. The s4 corpus's GAP G7 lines
/// (rpg.ldh:320, :557, topdown.ldh:162, round3-battle.ldh:34) are this
/// spelling and check clean.
#[test]
fn a_union_variant_on_the_right_of_an_unknown_left_side_is_union_equality() {
    let src = "scene S {\n  messages rows 4 at row 14\n  let c = await menu [\"A\", \"B\"] at (1, 15)\n  if c == Choice.Pick(index: 1) {\n  }\n  goto S\n}\nstart S\n";
    assert_eq!(of(src, "D-UNION-EQUALITY").len(), 1, "{:#?}", all(src));
}

/// `r.pop() == Act.Move`, an un-narrowed ring result (typed Unknown by the
/// checker): reports the old D-ARG-COUNT, whose remedy leads to `==
/// Act.Move(by: …)`, the very case 08 ▸ D-UNION-EQUALITY Revision 37 says
/// the code replaced ("a == .Move got D-ARG-COUNT … still illegal").
#[test]
fn a_payload_variant_on_the_right_of_an_unknown_side_is_not_arg_count() {
    let src =
        format!("{ACT}var r: ring<Act, 4>\nproc p() {{\n  if r.pop() == Act.Move {{\n  }}\n}}\n");
    assert!(of(&src, "D-ARG-COUNT").is_empty(), "{:#?}", all(&src));
}

/// `.Idle == a && k`: the variant on the left of a comparison that is the
/// left operand of `&&` gets D-ANNOTATION-NEEDED ("nothing here expects a
/// type"), not D-UNION-EQUALITY, while `k && .Idle == a` and `.Idle == a`
/// get D-UNION-EQUALITY (08: "a variant on the left"). binary.rs ▸ `binary`
/// reads a member on the left only when the chain has one level
/// (`spine.len() == 1`). The enum twin, `.calm == m && k`, is a false
/// D-ANNOTATION-NEEDED on legal code (03 ▸ Enums: "a comparison's other
/// side"), older than a2f99e2.
#[test]
fn a_variant_on_the_left_inside_and_is_read_as_its_twin_is() {
    let src = format!("{ACT}proc p(a: Act, k: bool) {{\n  if .Idle == a && k {{\n  }}\n}}\n");
    assert_eq!(
        all(&src)
            .iter()
            .map(|d| d.split(':').next().unwrap())
            .collect::<Vec<_>>(),
        vec!["D-UNION-EQUALITY"],
        "{:#?}",
        all(&src)
    );
    let src =
        "enum Mood { calm, cross }\nproc p(m: Mood, k: bool) {\n  if .calm == m && k {\n  }\n}\n";
    assert_eq!(all(src), Vec::<String>::new());
}

/// `(.Idle) == a`: a parenthesized variant on the left is D-ANNOTATION-NEEDED,
/// where `.Idle == a` is D-UNION-EQUALITY (and `a == (.Idle)` is too).
#[test]
fn a_parenthesized_variant_on_the_left_is_union_equality() {
    let src = format!("{ACT}proc p(a: Act) {{\n  if (.Idle) == a {{\n  }}\n}}\n");
    assert_eq!(of(&src, "D-UNION-EQUALITY").len(), 1, "{:#?}", all(&src));
}

// ---- remedies that are not the legal fix ----------------------------------

/// `Act.Idle == a`: the remedy says `write Act.Idle is .Variant, or match on
/// Act.Idle`, an `is` test of the literal. Its twin `.Idle == a` says
/// `write a is .Idle` (08 ▸ D-UNION-EQUALITY: "a variant on the left").
/// union_eq.rs ▸ `compared` passes the left side as the subject whenever it
/// is the union, even when it is the variant.
#[test]
fn a_qualified_variant_on_the_left_offers_the_is_test_of_the_other_side() {
    let src = format!("{ACT}proc p(a: Act) {{\n  if Act.Idle == a {{\n  }}\n}}\n");
    let ds = of(&src, "D-UNION-EQUALITY");
    assert_eq!(ds.len(), 1, "{:#?}", all(&src));
    assert_eq!(
        ds[0].remedy.as_deref(),
        Some("write a is .Idle, or match on a to read its payload")
    );
}

/// `a == .Nope`, a variant `Act` lacks: the remedy offers `a is .Nope`,
/// itself D-UNKNOWN-NAME. 08 ▸ D-UNION-EQUALITY's remedy is the `is` test
/// the comparison meant; where the variant is unknown, `a is .Variant` is
/// the honest form. union_eq.rs ▸ `variant_named` does not check
/// membership.
#[test]
fn an_unknown_variant_is_not_offered_in_the_remedy() {
    let src = format!("{ACT}proc p(a: Act) {{\n  if a == .Nope {{\n  }}\n}}\n");
    let ds = of(&src, "D-UNION-EQUALITY");
    assert_eq!(ds.len(), 1, "{:#?}", all(&src));
    assert!(
        !ds[0].remedy.as_deref().unwrap_or("").contains(".Nope"),
        "{:#?}",
        all(&src)
    );
}

/// `let x: Choice = Choice` gets D-TYPE-AS-VALUE with the remedy `write one
/// of its variants, Choice.Pick`, and `Choice.Pick` written so is
/// D-ARG-COUNT (rulings ▸ Fortieth round 8). The same for any union whose
/// first variant has a payload. implicit.rs ▸ `type_as_value` takes the
/// first variant whatever its payload.
#[test]
fn the_type_as_value_remedy_names_a_variant_that_needs_no_payload() {
    for (src, bad) in [
        ("proc p() {\n  let x: Choice = Choice\n}\n", "Choice.Pick"),
        (
            "union Act { Move(by: i8), Idle }\nproc p() {\n  let x: Act = Act\n}\n",
            "Act.Move",
        ),
    ] {
        let ds = of(src, "D-TYPE-AS-VALUE");
        assert_eq!(ds.len(), 1, "{:#?}", all(src));
        let remedy = ds[0].remedy.as_deref().unwrap_or("");
        assert!(!remedy.ends_with(bad), "{remedy}");
    }
}

// ---- twins missed in a template hole ---------------------------------------

/// `text "{Mood}"`: an enum's name where a value stands (03 ▸ Enums:
/// D-TYPE-AS-VALUE), as `f(Mood)` on the next line reports; a simple hole
/// is only checked for existence (expr.rs ▸ `template`).
#[test]
fn an_enums_name_in_a_template_hole_is_type_as_value() {
    let src = "enum Mood { calm, cross }\nscene S {\n  text \"{Mood}\" at (0, 0)\n  loop { yield }\n}\nstart S\n";
    assert_eq!(of(src, "D-TYPE-AS-VALUE").len(), 1, "{:#?}", all(src));
}

/// `text "{a == .Idle}"`: a union compared in a hole is silent; the same
/// comparison in `wait until` reports. Holes other than a simple path are
/// not typed (expr.rs ▸ `template`), so every hole-only rule misses here.
/// Left ignored by leaf `06tGCO`: a hole is lexed, never parsed, so typing
/// one needs the parser to hand the checker each hole's expression, a
/// change to how holes are checked, not to this rule (open question 133).
#[test]
#[ignore = "holes other than a simple name are not typed (open question 133)"]
fn a_union_comparison_in_a_template_hole_is_union_equality() {
    let src = format!(
        "{ACT}var a: Act = Act.Idle\nscene S {{\n  text \"{{a == .Idle}}\" at (0, 0)\n  loop {{ yield }}\n}}\nstart S\n"
    );
    assert_eq!(of(&src, "D-UNION-EQUALITY").len(), 1, "{:#?}", all(&src));
}

// ---- the fix's own tests (leaf 06tGCO) ---------------------------------------

/// L3: a union none of whose variants has a payload has nothing for a
/// match to read, so the remedy does not promise one.
#[test]
fn a_payload_free_unions_remedy_does_not_mention_a_payload() {
    let src = "union Lit { On, Off }\nproc p(a: Lit) {\n  if a == .On {\n  }\n}\n";
    let ds = of(src, "D-UNION-EQUALITY");
    assert_eq!(ds.len(), 1, "{:#?}", all(src));
    assert_eq!(
        ds[0].remedy.as_deref(),
        Some("write a is .On, or match on a")
    );
}

/// A payload variant on the left, written with its payload or parenthesized
/// bare, reads as its twin on the right: one D-UNION-EQUALITY whose remedy
/// tests the other side, and no D-ARG-COUNT for the compared variant.
#[test]
fn variants_on_the_left_in_every_spelling_offer_the_other_sides_is_test() {
    for (cond, test) in [
        (".Move(by: 1) == a", "a is .Move"),
        ("(.Move) == a", "a is .Move"),
        ("Act.Move != a", "!(a is .Move)"),
        ("k || Act.Move == a", "a is .Move"),
    ] {
        let src = format!("{ACT}proc p(a: Act, k: bool) {{\n  if {cond} {{\n  }}\n}}\n");
        let ds = of(&src, "D-UNION-EQUALITY");
        assert_eq!(ds.len(), 1, "{cond}: {:#?}", all(&src));
        let want = format!("write {test}, or match on a to read its payload");
        assert_eq!(ds[0].remedy.as_deref(), Some(want.as_str()), "{cond}");
        assert!(
            of(&src, "D-ARG-COUNT").is_empty(),
            "{cond}: {:#?}",
            all(&src)
        );
    }
}

/// The enum twins of the left-variant spellings stay clean (03 ▸ Enums).
#[test]
fn enum_members_on_the_left_in_a_larger_expression_stay_clean() {
    for cond in [
        "(.calm) == m",
        "k || .calm != m",
        ".calm == m && .cross != m",
    ] {
        let src = format!(
            "enum Mood {{ calm, cross }}\nproc p(m: Mood, k: bool) {{\n  if {cond} {{\n  }}\n}}\n"
        );
        assert_eq!(all(&src), Vec::<String>::new(), "{cond}");
    }
}
