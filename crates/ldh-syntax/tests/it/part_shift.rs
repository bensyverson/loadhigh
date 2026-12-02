//! Rulings ▸ Ninetieth round 1, syntax side: a later part's `shift`, its
//! pixel offset per frame while one variant of the first part is worn
//! (04 §7 ▸ Sprite parts, shifts). What a shift's names mean, and its
//! range, are ldh-check's rules, not the parser's.

use ldh_diag::Code;
use ldh_syntax::{check, parse};

const HEAD: &str = "sprite lead 32x32 from \"pulse.png\" (rest, sing, change)\n  part who (froggy, huggy)\n  part hat from \"hats.png\" (eighth, quarter)\n";

fn errors(src: &str) -> Vec<ldh_diag::Diagnostic> {
    check("t.ldh", src).errors().to_vec()
}

#[track_caller]
fn assert_parses(src: &str) {
    let errs = errors(src);
    assert!(errs.is_empty(), "{src:?}: {errs:#?}");
}

#[track_caller]
fn assert_refused(src: &str) {
    let errs = errors(src);
    assert_eq!(errs.len(), 1, "{src:?}: {errs:#?}");
    assert_eq!(errs[0].code, Code::Syntax, "{src:?}");
}

#[test]
fn a_shift_follows_its_part_on_the_next_line() {
    assert_parses(&format!(
        "{HEAD}    shift who.froggy (sing: (0, -5), change: (0, -3))\n"
    ));
}

#[test]
fn a_shift_may_share_its_parts_line() {
    let src = HEAD.trim_end().to_owned() + " shift who.froggy (sing: (0, -5))\n";
    assert_parses(&src);
}

#[test]
fn a_part_may_have_several_shifts_and_the_next_part_follows() {
    assert_parses(&format!(
        "{HEAD}    shift who.froggy (sing: (0, -5))\n    shift who.huggy (sing: (1, 2))\n  part trick from \"t.png\" (plain, shades)\n    shift who.froggy (sing: (0, -5)) except (shades)\n"
    ));
}

#[test]
fn a_shift_may_break_inside_its_brackets() {
    assert_parses(&format!(
        "{HEAD}    shift who.froggy (\n      sing: (0, -5),\n      change: (0, -3))\n"
    ));
}

#[test]
fn shifts_come_before_the_animations() {
    assert_parses(&format!(
        "{HEAD}    shift who.froggy (sing: (0, -5)) {{\n  bop: [rest, sing] every 8\n}}\n"
    ));
}

#[test]
fn a_part_named_shift_is_still_a_name() {
    // `shift` is contextual: a variant, a frame or a part may be so named.
    assert_parses("sprite lead 16x16 (shift, rest) part shift (shift, bare)\n");
}

#[test]
fn a_shift_is_read_through_the_views() {
    let src =
        format!("{HEAD}    shift who.froggy (sing: (0, -5), change: (-1, 2)) except (quarter)\n");
    let p = parse("t.ldh", &src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let file = p.file();
    let item = file.items().next().unwrap();
    let parts = item.sprite_parts();
    assert!(parts[0].shifts().is_empty());
    assert_eq!(parts[1].variants().len(), 2, "shift names are no variants");
    let shifts = parts[1].shifts();
    assert_eq!(shifts.len(), 1);
    let s = &shifts[0];
    assert_eq!(s.by_part().unwrap().text, "who");
    assert_eq!(s.by_variant().unwrap().text, "froggy");
    let entries: Vec<_> = s
        .entries()
        .iter()
        .map(|e| (e.frame().unwrap().text, e.offset().unwrap()))
        .collect();
    assert_eq!(entries, [("sing", (0, -5)), ("change", (-1, 2))]);
    let except: Vec<_> = s.except().iter().map(|n| n.text).collect();
    assert_eq!(except, ["quarter"]);
}

#[test]
fn a_shift_without_except_excepts_nothing() {
    let src = format!("{HEAD}    shift who.huggy (rest: (3, 0))\n");
    let p = parse("t.ldh", &src);
    let file = p.file();
    let item = file.items().next().unwrap();
    let parts = item.sprite_parts();
    assert!(parts[1].shifts()[0].except().is_empty());
}

#[test]
fn a_shift_needs_its_pieces() {
    assert_refused(&format!("{HEAD}    shift who (sing: (0, -5))\n"));
    assert_refused(&format!("{HEAD}    shift who.froggy ()\n"));
    assert_refused(&format!("{HEAD}    shift who.froggy (sing: 5)\n"));
    assert_refused(&format!("{HEAD}    shift who.froggy (sing: (0))\n"));
    assert_refused(&format!("{HEAD}    shift who.froggy (sing: (0, x))\n"));
    assert_refused(&format!(
        "{HEAD}    shift who.froggy (sing: (0, 1)) except ()\n"
    ));
}

#[test]
fn the_first_part_takes_no_shift() {
    // The parser reads the shape; D-PART-SHIFT says why (ldh-check).
    assert_parses(
        "sprite lead 16x16 (rest, sing)\n  part who (a, b)\n    shift who.a (sing: (0, 1))\n  part hat from \"h.png\" (x)\n",
    );
}
