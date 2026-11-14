//! Rulings ▸ Thirty-ninth round 3 and 4 (open questions 96 and 97, option
//! b each), checker side: a part's enum, `lead.Hat` for `part hat` of sprite
//! `lead`, is a type wherever a type stands (a `var`, `let`, field or
//! parameter annotation, a callable's return type, after `as`), and
//! `n as lead.Hat` converts an integer to a part's variant as `n as Dir`
//! does. D-PART-TYPE-WRITTEN is retired. In a value position a frame or an
//! animation of the sprite wins over the part's enum (04 §7 ▸ Sprite parts,
//! "Frames stay frames"). `Unknown` absorbs gaps, so each acceptance here is
//! paired with a test showing the type is really known.

use ldh_diag::Diagnostic;

const LEAD: &str = "sprite lead 32x32 (rest, sing) part hat (bare, narrow, wide) part trick from \"t.png\" (plain, shades)\n";

fn checked(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses)
        .diagnostics
        .into_iter()
        // D-CHECKER-GAP stays filtered for another_dotted_type_is_untouched: `table foes: u8`
        // has no row record (03 ▸ Tables: a ROM array of records), which today's walk passes and
        // the elaborator refuses (question 432). These tests ask about the other codes.
        .filter(|d| d.code != ldh_diag::Code::CheckerGap)
        .collect::<Vec<_>>()
}

/// Each diagnostic as `CODE: message`.
fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect()
}

fn of(src: &str, code: &str) -> Vec<String> {
    checked(src)
        .iter()
        .filter(|d| d.code.name() == code)
        .map(|d| d.message.clone())
        .collect()
}

#[track_caller]
fn clean(src: &str) {
    assert_eq!(all(src), Vec::<String>::new(), "{src}");
}

/// Exactly one diagnostic, of `code`, whose message holds `part`.
#[track_caller]
fn only(src: &str, code: &str, part: &str) {
    let ds = all(src);
    assert_eq!(ds.len(), 1, "{src}\n{ds:?}");
    assert!(ds[0].starts_with(&format!("{code}: ")), "{src}\n{ds:?}");
    assert!(ds[0].contains(part), "{src}\n{ds:?}");
}

fn with_lead(body: &str) -> String {
    format!("{LEAD}{body}")
}

fn proc_(body: &str) -> String {
    with_lead(&format!("proc p(n: u8) {{\n{body}}}\n"))
}

const MISMATCH: &str = "D-TYPE-MISMATCH";
const UNKNOWN: &str = "D-UNKNOWN-NAME";

// ---- a top-level `var` ------------------------------------------------------

#[test]
fn a_top_level_var_may_hold_a_parts_enum() {
    clean(&with_lead("var kept: lead.Hat = .bare\n"));
}

#[test]
fn a_top_level_var_of_a_parts_enum_refuses_a_number() {
    only(
        &with_lead("var kept: lead.Hat = 3\n"),
        MISMATCH,
        "expected lead.Hat in var kept",
    );
}

#[test]
fn a_top_level_var_of_a_parts_enum_refuses_a_variant_it_lacks() {
    only(
        &with_lead("var kept: lead.Hat = .nosuch\n"),
        UNKNOWN,
        "lead.Hat.nosuch",
    );
}

#[test]
fn a_top_level_var_of_a_parts_enum_is_not_a_number_when_read() {
    only(
        &with_lead("var kept: lead.Hat = .bare\nproc p() {\n  let n: u8 = kept\n}\n"),
        MISMATCH,
        "expected u8 in local n, found lead.Hat",
    );
}

#[test]
fn a_var_declared_before_its_sprite_still_has_the_parts_enum() {
    // Types are resolved once every sprite's parts are known.
    clean(&format!("var kept: lead.Hat = .bare\n{LEAD}"));
    only(
        &format!("var kept: lead.Hat = .bare\nproc p() {{\n  let n: u8 = kept\n}}\n{LEAD}"),
        MISMATCH,
        "found lead.Hat",
    );
}

#[test]
fn a_kept_look_assigns_back_to_its_part() {
    clean(&with_lead(
        "var kept: lead.Hat = .bare\nproc p() {\n  kept = lead.hat\n  lead.hat = kept\n}\n",
    ));
}

#[test]
fn a_kept_look_does_not_fit_another_part() {
    only(
        &with_lead("var kept: lead.Hat = .bare\nproc p() {\n  lead.trick = kept\n}\n"),
        MISMATCH,
        "expected lead.Trick",
    );
}

#[test]
fn a_kept_look_is_matched_exhaustively() {
    // Guard of the type: a known enum's missing variants are listed.
    let src = with_lead(
        "var kept: lead.Hat = .bare\nproc p() {\n  match kept {\n    .bare => {}\n  }\n}\n",
    );
    assert_eq!(
        of(&src, "D-MATCH-NOT-EXHAUSTIVE").len(),
        1,
        "{:?}",
        all(&src)
    );
}

// ---- local bindings ---------------------------------------------------------

#[test]
fn a_local_var_and_let_may_be_annotated_with_a_parts_enum() {
    clean(&proc_(
        "  var k: lead.Hat = lead.hat\n  let w: lead.Hat = .wide\n  lead.hat = w\n  k = w\n",
    ));
}

#[test]
fn a_local_of_a_parts_enum_is_not_a_number() {
    only(
        &proc_("  let w: lead.Hat = .wide\n  let m: u8 = w\n"),
        MISMATCH,
        "expected u8 in local m, found lead.Hat",
    );
}

#[test]
fn a_local_of_a_parts_enum_refuses_a_number() {
    only(
        &proc_("  var k: lead.Hat = 2\n"),
        MISMATCH,
        "expected lead.Hat in local k",
    );
}

// ---- fields and parameters --------------------------------------------------

#[test]
fn a_record_field_may_be_a_parts_enum() {
    clean(&with_lead(
        "record Look { hat: lead.Hat }\nvar look: Look = Look(hat: .narrow)\nproc p() {\n  lead.hat = look.hat\n}\n",
    ));
}

#[test]
fn a_record_field_of_a_parts_enum_refuses_a_number() {
    let src = with_lead("record Look { hat: lead.Hat }\nvar look: Look = Look(hat: 1)\n");
    assert_eq!(of(&src, MISMATCH).len(), 1, "{:?}", all(&src));
}

#[test]
fn an_actor_field_may_be_a_parts_enum() {
    clean(&with_lead(
        "actor Singer 32x32 sprite lead {\n  worn: lead.Hat = .wide\n  lead.hat = worn\n  wait 1\n}\n",
    ));
    only(
        &with_lead(
            "actor Singer 32x32 sprite lead {\n  worn: lead.Hat = .wide\n  let m: u8 = worn\n  wait 1\n}\n",
        ),
        MISMATCH,
        "found lead.Hat",
    );
}

#[test]
fn a_parameter_may_be_a_parts_enum() {
    clean(&with_lead(
        "proc wear(h: lead.Hat) {\n  lead.hat = h\n}\nproc p() {\n  wear(.wide)\n  let k = lead.hat\n  wear(k)\n}\n",
    ));
}

#[test]
fn a_parameter_of_a_parts_enum_refuses_a_number_and_an_unknown_variant() {
    let src = with_lead(
        "proc wear(h: lead.Hat) {\n  lead.hat = h\n}\nproc p() {\n  wear(3)\n  wear(.tall)\n}\n",
    );
    assert_eq!(of(&src, MISMATCH).len(), 1, "{:?}", all(&src));
    assert_eq!(of(&src, UNKNOWN).len(), 1, "{:?}", all(&src));
}

// ---- return types -----------------------------------------------------------

#[test]
fn a_fn_may_return_a_parts_enum() {
    clean(&with_lead(
        "fn pick(n: u8) -> lead.Hat {\n  if n == 0 { return .bare }\n  return .wide\n}\nproc p() {\n  lead.hat = pick(1)\n}\n",
    ));
}

#[test]
fn a_call_of_a_fn_returning_a_parts_enum_is_not_a_number() {
    // A `return`'s value is not yet compared with the declared type for any
    // type (`fn f() -> Mood { return 3 }` is clean too), so only the call.
    only(
        &with_lead(
            "fn pick(n: u8) -> lead.Hat {\n  return .bare\n}\nproc p() {\n  let m: u8 = pick(1)\n}\n",
        ),
        MISMATCH,
        "expected u8 in local m, found lead.Hat",
    );
}

#[test]
fn a_proc_may_return_a_parts_enum() {
    clean(&with_lead(
        "proc pick() -> lead.Hat {\n  return .narrow\n}\nscene Main {\n  let h = pick()\n  lead.hat = h\n  wait 1\n}\n",
    ));
    only(
        &with_lead(
            "proc pick() -> lead.Hat {\n  return .narrow\n}\nscene Main {\n  let h = pick()\n  lead.trick = h\n  wait 1\n}\n",
        ),
        MISMATCH,
        "expected lead.Trick",
    );
}

// ---- `as` (question 97) -----------------------------------------------------

#[test]
fn a_number_converts_to_a_parts_variant_with_as() {
    clean(&proc_(
        "  lead.hat = n as lead.Hat\n  lead.trick = (n + 1) as lead.Trick\n",
    ));
}

#[test]
fn a_number_as_a_parts_enum_has_that_type() {
    only(
        &proc_("  lead.trick = n as lead.Hat\n"),
        MISMATCH,
        "expected lead.Trick",
    );
    only(
        &proc_("  let m: u8 = n as lead.Hat\n"),
        MISMATCH,
        "found lead.Hat",
    );
}

#[test]
fn a_constant_out_of_the_parts_range_is_left_to_the_interpreter() {
    // As for a declared enum (03 ▸ Numbers: interpreter-checked).
    clean(&proc_("  lead.hat = 7 as lead.Hat\n"));
    clean("enum Mood { calm, angry }\nproc p() {\n  var m: Mood = 7 as Mood\n  m = .calm\n}\n");
}

#[test]
fn a_number_set_to_a_part_is_offered_the_conversion() {
    let src = proc_("  lead.hat = 3\n");
    let ds = checked(&src);
    let hits: Vec<&Diagnostic> = ds.iter().filter(|d| d.code.name() == MISMATCH).collect();
    assert_eq!(hits.len(), 1, "{ds:?}");
    assert_eq!(
        hits[0].remedy.as_deref(),
        Some("convert it (as), or change the declaration")
    );
}

// ---- a qualified variant in a value position --------------------------------

#[test]
fn a_parts_variant_may_be_written_qualified() {
    clean(&proc_("  lead.hat = lead.Hat.narrow\n"));
}

#[test]
fn a_qualified_parts_variant_has_its_enums_type() {
    only(
        &proc_("  lead.trick = lead.Hat.narrow\n"),
        MISMATCH,
        "expected lead.Trick",
    );
}

#[test]
fn a_qualified_parts_variant_it_lacks_is_unknown() {
    only(
        &proc_("  lead.hat = lead.Hat.tall\n"),
        UNKNOWN,
        "lead.Hat.tall",
    );
}

#[test]
fn a_frame_named_like_the_enum_wins_in_a_value_position() {
    // `lead.Hat` is the frame there (04 §7 ▸ Sprite parts, Revision 29), so
    // `.bare` is not read as the enum's variant: no mismatch with u8.
    let framed = "sprite lead 32x32 (Hat, rest) part hat (bare, wide)\n";
    assert_eq!(
        of(
            &format!("{framed}proc p() {{\n  let m: u8 = lead.Hat.bare\n}}\n"),
            MISMATCH
        ),
        Vec::<String>::new()
    );
    // Without the frame it is the enum's variant.
    only(
        "sprite lead 32x32 (rest) part hat (bare, wide)\nproc p() {\n  let m: u8 = lead.Hat.bare\n}\n",
        MISMATCH,
        "found lead.Hat",
    );
}

#[test]
fn a_frame_named_like_the_enum_does_not_hide_it_as_a_type() {
    let framed = "sprite lead 32x32 (Hat, rest) part hat (bare, wide)\n";
    clean(&format!("{framed}var kept: lead.Hat = .bare\n"));
    only(
        &format!("{framed}var kept: lead.Hat = 3\n"),
        MISMATCH,
        "expected lead.Hat",
    );
}

#[test]
fn a_part_named_with_a_capital_is_a_type_too() {
    let capital = "sprite lead 32x32 (rest) part Hat (bare, wide)\n";
    clean(&format!(
        "{capital}var kept: lead.Hat = .wide\nproc p() {{\n  lead.Hat = kept\n}}\n"
    ));
    only(
        &format!("{capital}var kept: lead.Hat = 1\n"),
        MISMATCH,
        "expected lead.Hat",
    );
}

// ---- names that are not a part's enum ---------------------------------------

#[test]
fn a_sprite_member_that_is_no_parts_enum_is_unknown_as_a_type() {
    only(
        &with_lead("var kept: lead.Nope = 0\n"),
        UNKNOWN,
        "lead.Nope",
    );
}

#[test]
fn a_frame_is_no_type() {
    only(
        &with_lead("var kept: lead.rest = 0\n"),
        UNKNOWN,
        "lead.rest",
    );
}

#[test]
fn a_parts_enum_named_without_its_sprite_is_unknown() {
    only(
        &with_lead("var kept: Hat = .bare\n"),
        UNKNOWN,
        "Hat is not declared",
    );
}

#[test]
fn a_sprite_without_parts_has_no_enum_types() {
    only(
        "sprite plain 8x8 (a)\nvar kept: plain.Hat = 0\n",
        UNKNOWN,
        "plain.Hat",
    );
}

#[test]
fn another_dotted_type_is_untouched() {
    // Guard: `tbl.Row`-style paths on other heads are not a part's enum.
    // This initialized `r` with `0`, clean while `foes.Row` was untyped;
    // rulings ▸ Forty-eighth round 21 built `t.Row`, which a row name makes
    // and a literal does not.
    clean("table foes: u8 (hp) { SLIME: 3 }\nvar r: foes.Row = foes.SLIME\n");
}

#[test]
fn the_retired_code_is_gone() {
    assert!(
        ldh_diag::Code::from_name("D-PART-TYPE-WRITTEN").is_none(),
        "D-PART-TYPE-WRITTEN is retired"
    );
}
