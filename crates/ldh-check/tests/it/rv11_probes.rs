//! Review rv11 of d090267, checker side: six probes, red until leaf
//! `Vi7kd0` fixed them. L2 and L4 are rewritten to rulings ▸ Fortieth round
//! 2 and 13, which replaced what the reviewer asked for. Helpers follow
//! rv9_fixes.rs.

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses).diagnostics
}

/// Each diagnostic as `CODE: message`.
fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect()
}

fn of(src: &str, code: &str) -> Vec<Diagnostic> {
    checked(src)
        .into_iter()
        .filter(|d| d.code.name() == code)
        .collect()
}

const LEAD: &str = "sprite lead 16x16 (rest) part hat (bare, wide)\n";
const ACT: &str = "union Act { Idle, Move(by: i8) }\nenum Mode { Move, Stop }\n";

/// rv11 L1. A three-part pattern through a part's field instead of its
/// enum, `lead.hat.bare =>` (the enum is `lead.Hat`), reads `lead.hat is
/// not declared`, remedy `declare it, or fix the spelling`: false, since
/// `lead.hat` is the declared part, and the likeliest slip (a lowercase
/// h) is not named. Cause: qualified_pattern.rs `qualified_names_nothing`,
/// the `Qualifier::Untyped` arm for a three-part path, reports the first
/// two segments with `report_unknown` whatever they name.
#[test]
fn a_pattern_through_the_parts_field_does_not_call_the_part_undeclared() {
    let src = format!(
        "{LEAD}proc p() {{\n  match lead.hat {{\n    lead.hat.bare => {{}}\n    _ => {{}}\n  }}\n}}\n"
    );
    let ds = checked(&src);
    assert!(!ds.is_empty(), "lead.hat.bare => checks clean");
    for d in &ds {
        assert!(
            !d.message.starts_with("lead.hat is not declared"),
            "{:?}",
            all(&src)
        );
    }
}

/// rv11 L2. `a == .Move` for a union `a`: 03 ▸ Records says a union is
/// compared with `is` and `match`, not `==`. Since d090267 the checker's
/// one diagnostic here is D-ARG-COUNT, `nothing is passed for by`, whose
/// remedy leads to `a == .Move(by: 1)`, still a union compared with `==`;
/// the slip is the comparison (`a is .Move`). Cause: binary.rs types the
/// right side with `expr_expecting(e, &l)`, and implicit.rs
/// `expecting_inner` now runs `bare_variant_value` for every
/// `Expr::Member` against a union. Rulings ▸ Fortieth round 2 refuse `==`
/// on a union outright: each comparison is D-UNION-EQUALITY, whose remedy
/// is the `is` test, and nothing else.
#[test]
fn comparing_a_union_with_a_bare_payload_variant_is_not_an_arg_count() {
    let src = format!(
        "{ACT}proc p(a: Act) {{\n  if a == .Move {{\n  }}\n  if a == Act.Move {{\n  }}\n}}\n"
    );
    assert!(of(&src, "D-ARG-COUNT").is_empty(), "{:?}", all(&src));
    let ds = of(&src, "D-UNION-EQUALITY");
    assert_eq!(ds.len(), 2, "{:?}", all(&src));
    assert_eq!(
        ds[0].remedy.as_deref(),
        Some("write a is .Move, or match on a to read its payload")
    );
}

/// rv11 L3. `var m: Mode = Act.Move`, a variant of the wrong type, gets
/// two diagnostics at one span: D-ARG-COUNT (pass `by`), then
/// D-TYPE-MISMATCH (expected Mode). Following the first remedy leaves the
/// second; `Act.Move(by: 1)` against a `Mode` gets the mismatch alone.
/// Cause: members.rs `field` runs `bare_variant_value` against the
/// variant's own union, without asking what the context expects.
#[test]
fn a_bare_payload_variant_of_another_type_reports_the_mismatch_alone() {
    let src = format!("{ACT}proc p() {{\n  var m: Mode = Act.Move\n}}\n");
    assert_eq!(
        all(&src),
        vec!["D-TYPE-MISMATCH: expected Mode in local m, found Act (Act.Move)"]
    );
}

/// rv11 L4. A table cell can hold a variant only as `.Move` or `Act.Move`
/// (the retired Lark grammar's `cell: literal | … | path | LDOT IDENT | "(" cell … ")"`, no
/// call), so a payload variant in a union column now gets D-ARG-COUNT with
/// the call remedy `pass one argument per parameter`, which no cell can
/// follow. Cause: table.rs `cell` types a `.member` cell through
/// `expr_expecting`, which reaches implicit.rs `bare_variant_value`; the
/// remedy is variant_args.rs `arg_count`'s. Rulings ▸ Fortieth round 13: a
/// table column may not hold a union with a payload, so the column is
/// D-TABLE-PAYLOAD-UNION, whose remedy a table can follow, and its cells say
/// nothing more.
#[test]
fn a_payload_variant_in_a_table_cell_gets_a_remedy_a_cell_can_follow() {
    let src = format!("{ACT}record R {{ a: Act }}\ntable rows: R (a) {{ ONE: .Move }}\n");
    assert!(of(&src, "D-ARG-COUNT").is_empty(), "{:?}", all(&src));
    let ds = of(&src, "D-TABLE-PAYLOAD-UNION");
    assert_eq!(ds.len(), 1, "{:?}", all(&src));
    let remedy = ds[0].remedy.clone().unwrap_or_default();
    assert!(!remedy.starts_with("pass one argument"), "{remedy}");
}

/// rv11 L5. `r.push(Act.Move)` on a `ring<Act, 4>` is D-ARG-COUNT since
/// d090267, but `r.push(.Move)` is silent: a ring's push gives its
/// argument no expected type, so the implicit form never reaches
/// `bare_variant_value`. The two spellings of one variant should check
/// alike (03 ▸ Unions: written like an enum member).
#[test]
fn a_bare_payload_variant_pushed_on_a_ring_is_refused_in_both_spellings() {
    let src = format!(
        "{ACT}proc p() {{\n  var r: ring<Act, 4> = []\n  r.push(.Move)\n  r.push(Act.Move)\n}}\n"
    );
    assert_eq!(of(&src, "D-ARG-COUNT").len(), 2, "{:?}", all(&src));
}

/// rv11 L6. D-MEMBER-TWICE was widened to payloads, owners and parameter
/// lists, but a protocol's field named twice is still accepted, and a
/// conformer then satisfies both with one field. Not claimed by 08's row;
/// the same gap the widening closed elsewhere. Cause: items.rs runs
/// `names_twice` for unions, callables and owners, never over a
/// protocol's fields.
#[test]
fn a_protocols_field_named_twice_is_refused() {
    let src = "protocol Hp { hp: u8, hp: u8 }\nactor K: Hp 8x8 {\n  hp: u8 = 3\n  wait 1\n}\npool ks: K[2]\n";
    assert_eq!(of(src, "D-MEMBER-TWICE").len(), 1, "{:?}", all(src));
}
