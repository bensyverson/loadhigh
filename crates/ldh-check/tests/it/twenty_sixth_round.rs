//! Rulings ▸ Twenty-sixth round 2, the S4 corpus's six invented names
//! (project/2026-11-09-invented-names-triage.md), checker side: a scene's
//! `raster NAME` names a declared band (D-UNKNOWN-NAME otherwise), and two
//! bands that give one target a value on the same line are
//! D-RASTER-TARGET-TWICE (Thirty-third round 4, question 70); `rotated`,
//! `angle_of`, `scroll_x_at` and `scroll_y_at` are built-ins with real
//! signatures; `bg.pal` is a `palette` place; the provisional names are
//! gone.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    parse
}

/// `(code, line, message)` of every diagnostic.
fn diags(src: &str) -> Vec<(String, u32, String)> {
    let parses = [parse_ok(src)];
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .map(|d| (d.code.name().to_owned(), d.primary.line, d.message.clone()))
        .collect()
}

#[track_caller]
fn expect(src: &str, code: &str, line: u32, says: &str) {
    let got = diags(src);
    assert!(
        got.iter()
            .any(|(c, l, m)| c == code && *l == line && m.contains(says)),
        "want {code} at :{line} saying `{says}`, got {got:#?}\n{src}"
    );
}

#[track_caller]
fn only(src: &str, code: &str, line: u32, message: &str) {
    let got = diags(src);
    assert_eq!(
        got,
        [(code.to_owned(), line, message.to_owned())],
        "\n{src}"
    );
}

#[track_caller]
fn clean(src: &str) {
    let got = diags(src);
    assert!(got.is_empty(), "want no diagnostics, got {got:#?}\n{src}");
}

// ---- raster NAME, the scene setting ---------------------------------------

/// Three bands: two on scroll.x that share lines 72..96, one on scroll.y.
const BANDS: &str = "var t: u8 = 0\nraster road scroll.x {\n  lines 0..16: 0\n  lines 72..144: t\n}\nraster sway scroll.x {\n  lines 16..96: t\n}\nraster hills scroll.y {\n  lines 72..144: t\n}\nraster sky scroll.x {\n  lines 0..72: t\n}\n";

/// BANDS, then a scene `Race` (starting at line 15) with `settings`.
fn race(settings: &str) -> String {
    format!("{BANDS}scene Race {{\n{settings}  wait 1\n}}\nstart Race\n")
}

#[test]
fn a_scene_naming_a_declared_band_is_clean() {
    clean(&race("  raster road\n"));
}

#[test]
fn a_raster_setting_naming_nothing_is_unknown_name() {
    only(
        &race("  raster roud\n"),
        "D-UNKNOWN-NAME",
        16,
        "roud is not declared; nearest: road",
    );
}

#[test]
fn a_raster_setting_naming_something_else_is_unknown_name() {
    // As `goto t` is, where t is no scene (check.rs ▸ goto).
    expect(
        &race("  raster t\n"),
        "D-UNKNOWN-NAME",
        16,
        "t is not declared",
    );
}

#[test]
fn bands_on_two_targets_over_the_same_lines_are_clean() {
    // The racer's case: scroll.x and scroll.y on lines 72..144.
    clean(&race("  raster road\n  raster hills\n"));
}

#[test]
fn bands_on_one_target_whose_lines_do_not_meet_are_clean() {
    // road's 72..144 and sky's 0..72 touch at 72 and share no line.
    clean(&race("  raster sky\n  raster hills\n"));
    let src = "raster a scroll.x {\n  lines 0..16: 0\n}\nraster b scroll.x {\n  lines 16..32: 0\n}\nscene S {\n  raster a\n  raster b\n  wait 1\n}\nstart S\n";
    clean(src);
}

#[test]
fn bands_on_one_target_that_share_a_line_are_target_twice() {
    only(
        &race("  raster road\n  raster sway\n"),
        "D-RASTER-TARGET-TWICE",
        17,
        "scene Race gives scroll.x two values on lines 72..96: band road at :16 and band sway at :17",
    );
}

/// The second wording since leaf `W60lgB` (08 ▸ D-RASTER-TARGET-TWICE,
/// Revision 37): one band named twice is that slip whatever its lines, so
/// it is no longer found through the lines it shares with itself.
#[test]
fn one_band_named_twice_is_target_twice() {
    expect(
        &race("  raster sway\n  raster sway\n"),
        "D-RASTER-TARGET-TWICE",
        17,
        "scene Race names band sway twice, at :16 and :17",
    );
}

#[test]
fn one_band_shown_by_two_scenes_is_clean() {
    let src = format!(
        "{BANDS}scene A {{\n  raster road\n  wait 1\n  goto B\n}}\nscene B {{\n  raster road\n  wait 1\n  goto A\n}}\nstart A\n"
    );
    clean(&src);
}

// ---- rotated and angle_of, in 256ths of a turn ----------------------------

const V: &str = "let V: vel2 = (1.5, 0)\n";

#[test]
fn rotated_gives_a_vel2() {
    clean(&format!(
        "{V}fn f() -> vel2 {{\n  let w: vel2 = rotated(V, 64)\n  return w\n}}\n"
    ));
    clean(&format!(
        "{V}fn f() -> vel2 {{\n  return rotated(V, by: 192)\n}}\n"
    ));
}

#[test]
fn rotated_into_a_u8_is_a_type_mismatch() {
    expect(
        &format!("{V}fn f() -> u8 {{\n  let w: u8 = rotated(V, 64)\n  return w\n}}\n"),
        "D-TYPE-MISMATCH",
        3,
        "expected u8",
    );
}

#[test]
fn rotated_by_a_bool_is_a_type_mismatch() {
    expect(
        &format!("{V}fn f() -> vel2 {{\n  return rotated(V, true)\n}}\n"),
        "D-TYPE-MISMATCH",
        3,
        "argument by of rotated",
    );
}

#[test]
fn rotated_of_a_number_is_a_type_mismatch() {
    expect(
        "fn f() -> vel2 {\n  return rotated(3, 64)\n}\n",
        "D-TYPE-MISMATCH",
        2,
        "argument v of rotated",
    );
}

#[test]
fn rotated_takes_two_arguments() {
    expect(
        &format!("{V}fn f() -> vel2 {{\n  return rotated(V)\n}}\n"),
        "D-ARG-COUNT",
        3,
        "rotated",
    );
    expect(
        &format!("{V}fn f() -> vel2 {{\n  return rotated(V, 1, 2)\n}}\n"),
        "D-ARG-COUNT",
        3,
        "rotated",
    );
}

#[test]
fn rotated_and_angle_of_have_known_effects() {
    // Table lookups: a fn calling them is completely known, and pure.
    let src =
        format!("{V}fn f(w: vel2) -> u8 {{\n  return angle_of(rotated(w, angle_of(V)))\n}}\n");
    let parses = [parse_ok(&src)];
    let checked = ldh_check::check(&parses);
    let f = checked.program.effects.callable("f").unwrap();
    assert!(f.complete, "{f:?}");
}

#[test]
fn angle_of_gives_a_u8() {
    clean(&format!(
        "{V}fn f() -> u8 {{\n  let a: u8 = angle_of(V)\n  return a\n}}\n"
    ));
    // angle_between(a, b) is a difference, wrapped (the triage ▸ rotate).
    clean(&format!(
        "{V}fn f(w: vel2) -> u8 {{\n  return (angle_of(w) - angle_of(V)) as! u8\n}}\n"
    ));
}

#[test]
fn angle_of_into_a_bool_is_a_type_mismatch() {
    expect(
        &format!("{V}fn f() -> bool {{\n  let b: bool = angle_of(V)\n  return b\n}}\n"),
        "D-TYPE-MISMATCH",
        3,
        "expected bool",
    );
}

#[test]
fn angle_of_a_bool_is_a_type_mismatch() {
    expect(
        "fn f() -> u8 {\n  return angle_of(true)\n}\n",
        "D-TYPE-MISMATCH",
        2,
        "argument v of angle_of",
    );
}

#[test]
fn angle_of_takes_one_argument() {
    expect(
        "fn f() -> u8 {\n  return angle_of()\n}\n",
        "D-ARG-COUNT",
        2,
        "angle_of",
    );
}

// ---- scroll_x_at and scroll_y_at, test observables ------------------------

const SCENE: &str = "scene Play {\n  wait 1\n}\nstart Play\n";

#[test]
fn scroll_at_reads_a_u8_in_a_test() {
    clean(&format!(
        "{SCENE}test Q \"line 120\" in Play {{\n  let x: u8 = scroll_x_at(120)\n  expect x == 0\n  expect scroll_y_at(143) == 0\n}}\n"
    ));
}

#[test]
fn scroll_at_into_a_bool_is_a_type_mismatch() {
    expect(
        &format!(
            "{SCENE}test Q \"q\" in Play {{\n  let b: bool = scroll_y_at(1)\n  expect b\n}}\n"
        ),
        "D-TYPE-MISMATCH",
        6,
        "expected bool",
    );
}

#[test]
fn scroll_at_of_a_bool_is_a_type_mismatch() {
    expect(
        &format!("{SCENE}test Q \"q\" in Play {{\n  expect scroll_x_at(true) == 0\n}}\n"),
        "D-TYPE-MISMATCH",
        6,
        "argument line of scroll_x_at",
    );
}

#[test]
fn scroll_at_takes_one_argument() {
    expect(
        &format!("{SCENE}test Q \"q\" in Play {{\n  expect scroll_x_at(1, 2) == 0\n}}\n"),
        "D-ARG-COUNT",
        6,
        "scroll_x_at",
    );
}

// ---- bg.pal, the background's palette -------------------------------------

const PALS: &str = "palette plain (white, lightgray, darkgray, black)\npalette inverted (black, darkgray, lightgray, white)\n";

#[test]
fn bg_pal_takes_a_palette() {
    clean(&format!(
        "{PALS}scene Play {{\n  bg.pal = inverted\n  wait 4\n  bg.pal = plain\n}}\nstart Play\n"
    ));
}

/// Reading `bg.pal` checked clean as a `palette` until rulings ▸
/// Hundred-twenty-sixth round 1 refused every read (question 992 (a)):
/// the program keeps the palette it sets in a `var` of its own.
#[test]
fn bg_pal_is_not_read() {
    only(
        &format!(
            "{PALS}scene Play {{\n  let was: palette = bg.pal\n  bg.pal = inverted\n  wait 4\n  bg.pal = was\n}}\nstart Play\n"
        ),
        "D-PALETTE-WRITE-ONLY",
        4,
        "bg.pal is write-only; a program knows the palette it sets",
    );
    clean(&format!(
        "{PALS}var was: palette = plain\nscene Play {{\n  bg.pal = inverted\n  wait 4\n  bg.pal = was\n}}\nstart Play\n"
    ));
}

#[test]
fn bg_pal_set_to_a_number_is_a_type_mismatch() {
    expect(
        &format!("{PALS}scene Play {{\n  bg.pal = 0x1B\n}}\nstart Play\n"),
        "D-TYPE-MISMATCH",
        4,
        "expected palette",
    );
}

/// Was D-TYPE-MISMATCH, `expected u8`; a read of `bg.pal` is refused
/// whatever is wanted (rulings ▸ Hundred-twenty-sixth round 1), and that
/// is its one error.
#[test]
fn bg_pal_read_into_a_u8_is_refused_as_a_read() {
    only(
        &format!("{PALS}scene Play {{\n  let n: u8 = bg.pal\n  wait 1\n}}\nstart Play\n"),
        "D-PALETTE-WRITE-ONLY",
        4,
        "bg.pal is write-only; a program knows the palette it sets",
    );
}

#[test]
fn a_fn_that_sets_bg_pal_is_impure() {
    let got = diags(&format!(
        "{PALS}fn w() -> u8 {{\n  bg.pal = plain\n  return 1\n}}\n"
    ));
    assert!(
        got.iter().any(|(c, _, _)| c == "D-FN-IMPURE"),
        "no D-FN-IMPURE: {got:#?}"
    );
}

// ---- the provisional names are gone ---------------------------------------

#[test]
fn the_provisional_names_are_unknown() {
    for (src, name) in [
        ("proc p() {\n  use_raster(1)\n}\n", "use_raster"),
        ("proc p() {\n  set_bgp(0x1B)\n}\n", "set_bgp"),
        (
            "fn f(v: vel2) -> vel2 {\n  return rotate(v, 1)\n}\n",
            "rotate",
        ),
        (
            "fn f(v: vel2) -> u8 {\n  return angle_between(v, v)\n}\n",
            "angle_between",
        ),
        (
            "fn f() -> u8 {\n  return scx_on_line(1)\n}\n",
            "scx_on_line",
        ),
        ("fn f() -> u8 {\n  return stat.mode3_writes\n}\n", "stat"),
    ] {
        expect(src, "D-UNKNOWN-NAME", 2, &format!("{name} is not declared"));
    }
}
