//! Programs today's checker accepts on which the elaborator gave no typed
//! AST and no diagnostic, a checker defect each, found by ldh-fuzz (leaf
//! WqA48L): each is now the elaborator's diagnostic, or types. And
//! `oam.drawn_within`, refused until designed (rulings ▸ Eightieth round
//! 1). Today's checker still accepts the refused ones; the cut-over (leaf
//! kVipam) makes the elaborator's verdict the checker's.

use ldh_check::core_lang::debug::{ProgramProbe, elaborated};

fn probe(src: &str) -> ProgramProbe {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    elaborated(&parses)
}

/// The elaborator refuses `src` with a diagnostic starting `want`, with no
/// defect.
#[track_caller]
fn refused(src: &str, want: &str) -> ProgramProbe {
    let p = probe(src);
    assert!(
        p.diags.iter().any(|d| d.starts_with(want)),
        "want {want:?}, got diags {:?}, defects {:?}",
        p.diags,
        p.defects
    );
    assert!(p.defects.is_empty(), "defects: {:?}", p.defects);
    assert!(p.program.is_none());
    p
}

#[track_caller]
fn types(src: &str) {
    let p = probe(src);
    assert!(p.defects.is_empty(), "defects: {:?}", p.defects);
    assert!(p.diags.is_empty(), "diags: {:?}", p.diags);
    assert!(p.program.is_some(), "no typed AST: {:?}", p.earlier);
}

#[track_caller]
fn remedy(p: &ProgramProbe, want: &str) {
    assert!(
        p.diags.iter().any(|d| d.contains(&format!("| {want}"))),
        "want remedy {want:?} in {:?}",
        p.diags
    );
}

// ---- a cast 04 §6 gives no conversion for ---------------------------------

fn in_fn(body: &str) -> String {
    format!(
        "var lit: bool = false\nvar amp: i8 = 0\nvar pos: v2 = (0, 0)\nenum Mood {{ calm, cross }}\nrecord R {{ a: u8 }}\nvar r: R = R(a: 0)\nproc f() {{\n{body}\n}}\n"
    )
}

// A bool casts straight to fixed point, 0 or 1, as it does to an integer
// (Ben's ruling of 2026-11-13; these two were refused with the remedy
// `(lit as u8) as px` until then, 03 Revision 146).

#[test]
fn a_bool_cast_to_px_types_in_both_checkers() {
    let p = probe(&in_fn(
        "  let x = lit as px\n  let y = true as px\n  let z = lit as! px",
    ));
    assert!(p.old_clean, "today's checker: {:?}", p.earlier);
    assert!(p.defects.is_empty(), "defects: {:?}", p.defects);
    assert!(p.diags.is_empty(), "diags: {:?}", p.diags);
    let program = p.program.expect("a typed AST");
    assert!(program.contains("as.bool_fixed<px>(lit)"), "{program}");
    assert!(program.contains("as!.bool_fixed<px>(lit)"), "{program}");
}

#[test]
fn a_bool_cast_to_fx_types_in_both_checkers() {
    let p = probe(&in_fn("  let x = lit as fx\n  let y = (amp < 3) as fx"));
    assert!(p.old_clean, "today's checker: {:?}", p.earlier);
    assert!(p.diags.is_empty(), "diags: {:?}", p.diags);
    let program = p.program.expect("a typed AST");
    assert!(program.contains("as.bool_fixed<fx>(lit)"), "{program}");
}

/// Today's checker types `lit as px` as `px`, as the elaborator does: an
/// `fx` place it meets narrows, in both.
#[test]
fn a_bool_cast_to_px_is_px_in_both_checkers() {
    let src = in_fn("  var x: fx = lit as px");
    let parses = [ldh_syntax::check("t.ldh", &src)];
    let codes: Vec<_> = ldh_check::check(&parses)
        .diagnostics
        .iter()
        .map(|d| d.code.name())
        .collect();
    assert_eq!(codes, ["D-NARROWING"]);
    let p = probe(&src);
    assert!(
        p.diags.iter().any(|d| d.starts_with("D-NARROWING")),
        "{:?}",
        p.diags
    );
}

#[test]
fn a_fixed_point_cast_names_the_bool_among_what_it_converts() {
    let p = refused(
        &in_fn("  let x = Mood.calm as fx"),
        "D-TYPE-MISMATCH [Mood.calm] expected a number in Mood.calm as fx, found Mood (Mood.calm)",
    );
    remedy(&p, "as gives fx only from a number or a bool");
}

#[test]
fn a_fixed_point_value_cast_to_bool_is_still_a_mismatch() {
    let p = refused(
        &in_fn("  var f: fx = 0.5\n  let b = f as bool"),
        "D-TYPE-MISMATCH [f] expected bool in f as bool, found fx (f)",
    );
    remedy(&p, "no as converts to bool: compare it, f != 0");
}

#[test]
fn a_number_cast_to_a_vector_is_a_mismatch() {
    let p = refused(
        &in_fn("  let v = amp as vel2"),
        "D-TYPE-MISMATCH [amp] expected vel2 in amp as vel2, found i8 (amp)",
    );
    remedy(
        &p,
        "no as converts to vel2: build it from its components, (x, y)",
    );
}

#[test]
fn a_vector_cast_to_a_number_is_a_mismatch() {
    let p = refused(
        &in_fn("  let x = pos as px"),
        "D-TYPE-MISMATCH [pos] expected a number in pos as px, found v2 (pos)",
    );
    remedy(
        &p,
        "no as converts a vector: convert a component, pos.x as px",
    );
}

#[test]
fn a_record_cast_to_an_integer_is_a_mismatch() {
    let p = refused(
        &in_fn("  let x = r as u8"),
        "D-TYPE-MISMATCH [r] expected a number in r as u8, found R (r)",
    );
    remedy(
        &p,
        "as gives u8 only from a number, a bool, an enum, a Dir, an index or a row",
    );
}

#[test]
fn a_bool_cast_to_an_enum_is_a_mismatch() {
    let p = refused(
        &in_fn("  let m = lit as Mood"),
        "D-TYPE-MISMATCH [lit] expected an integer in lit as Mood, found bool (lit)",
    );
    remedy(&p, "as gives Mood only from an integer");
}

#[test]
fn a_number_cast_to_bool_is_a_mismatch() {
    let p = refused(
        &in_fn("  let b = amp as bool"),
        "D-TYPE-MISMATCH [amp] expected bool in amp as bool, found i8 (amp)",
    );
    remedy(&p, "no as converts to bool: compare it, amp != 0");
}

#[test]
fn the_casts_04_gives_still_type() {
    types(&in_fn(
        "  let a = lit as u8\n  let b = amp as px\n  let c = (lit as u8) as fx\n  let d = 1 as Mood\n  let e = Mood.calm as u8",
    ));
}

#[test]
fn a_typed_index_or_row_cast_to_another_types() {
    // Question 332's remedy casts another array's index, `i as big.Index`
    // (and a row likewise); the elaborator gave a defect, so shadow mode's
    // rv26_types met the new refusal.
    types(
        "record Foe { hp: u8 }\ntable foes: Foe (hp) {\n  A: 1\n  B: 2\n}\nvar big: u8[300] = [for i in 0..300: 0]\nvar small: u8[4] = [1, 2, 3, 4]\nproc q(r: foes.Row, i: small.Index) {\n  let a = big[i as big.Index]\n  let b = big[r as big.Index]\n  let c = foes[i as foes.Row]\n}\n",
    );
}

#[test]
fn an_integer_cast_to_dir_types() {
    // 03 ▸ Numbers: an integer to an enum, `7 as Dir` included; the
    // elaborator gave a defect for a typed integer (fixtures/parse/s4/topdown.ldh).
    types(&in_fn(
        "  let k: u8 = 2\n  let d = k as Dir\n  let n = d as u8",
    ));
}

// ---- a raster band's lines past a u8 --------------------------------------

fn band(lines: &str) -> String {
    format!("var sky: u8 = 0\nraster curve scroll.x {{\n  lines {lines}: sky\n}}\n")
}

#[test]
fn a_bands_last_line_past_a_u8_is_out_of_range() {
    let p = refused(
        &band("16..300"),
        "D-LITERAL-RANGE [300] 300 does not fit u8 (max 255) in the lines of raster curve",
    );
    remedy(&p, "write a line from 0 to 144, the screen's");
}

#[test]
fn a_bands_first_line_past_a_u8_is_out_of_range() {
    refused(
        &band("256..260"),
        "D-LITERAL-RANGE [256] 256 does not fit u8 (max 255) in the lines of raster curve",
    );
}

#[test]
fn a_band_on_the_screens_lines_types() {
    types(&band("16..144"));
}

// ---- a table column that is no field of its row record --------------------

#[test]
fn a_column_naming_no_field_is_an_unknown_name() {
    refused(
        "record Foe { hp: u8, atk: u8 }\ntable foes: Foe (hp, r) {\n  SLIME: 12 5\n}\n",
        "D-UNKNOWN-NAME [r] Foe.r is not declared; nearest: Foe.hp",
    );
}

#[test]
fn a_column_far_from_every_field_is_an_unknown_name() {
    refused(
        "record Foe { hp: u8, atk: u8 }\ntable foes: Foe (hp, zzzzzz) {\n  SLIME: 12 5\n}\n",
        "D-UNKNOWN-NAME [zzzzzz] Foe.zzzzzz is not declared",
    );
}

// ---- the manifest's edition -----------------------------------------------

fn game(edition: &str) -> String {
    format!("game G {{ target: dmg, edition: {edition} }}\nscene S {{\n  wait 1\n}}\nstart S\n")
}

#[test]
fn a_parenthesized_edition_types() {
    types(&game("(1)"));
}

#[test]
fn a_fixed_point_edition_is_a_mismatch() {
    refused(
        &game("-(1 + 1.5)"),
        "D-TYPE-MISMATCH [-(1 + 1.5)] expected an unsigned integer in game edition, found",
    );
}

#[test]
fn a_negative_edition_is_refused() {
    let p = probe(&game("-1"));
    assert!(p.program.is_none());
    assert!(p.defects.is_empty(), "defects: {:?}", p.defects);
    assert!(p.diags.iter().any(|d| d.starts_with("D-")), "{:?}", p.diags);
}

#[test]
fn a_bool_edition_is_a_mismatch() {
    refused(
        &game("true"),
        "D-TYPE-MISMATCH [true] expected an unsigned integer in game edition, found bool (true)",
    );
}

// ---- parts that were dropped with no diagnostic ---------------------------

#[test]
fn a_text_position_with_a_parenthesized_x_types() {
    types("scene S {\n  text \"A\" at ((0), 0)\n  wait 1\n}\nstart S\n");
}

#[test]
fn a_text_position_with_a_wider_x_is_refused_not_dropped() {
    let p = probe("scene S {\n  text \"A\" at ((1 as! i32), 0)\n  wait 1\n}\nstart S\n");
    assert!(p.defects.is_empty(), "defects: {:?}", p.defects);
    assert!(
        p.diags.iter().any(|d| d.starts_with("D-NARROWING")),
        "{:?}",
        p.diags
    );
}

// ---- oam.drawn_within (rulings ▸ Eightieth round 1) ----------------------

#[test]
fn oam_drawn_within_is_an_unknown_name() {
    let src = "actor B 8x8 {\n  every frame { }\n}\npool bs: B[4]\nscene S {\n  wait 1\n}\nstart S\ntest t \"d\" in S {\n  expect all(bs, oam.drawn_within(it, 2))\n}\n";
    refused(
        src,
        "D-UNKNOWN-NAME [drawn_within] oam.drawn_within is not declared; nearest: oam.max_per_line",
    );
}

#[test]
fn oam_drawn_within_as_a_statement_is_an_unknown_name() {
    let src = "scene S {\n  wait 1\n}\nstart S\ntest t \"d\" in S {\n  oam.drawn_within(1, 2)\n}\n";
    refused(
        src,
        "D-UNKNOWN-NAME [drawn_within] oam.drawn_within is not declared",
    );
}
