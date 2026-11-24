//! A scene whose map is `double` may not show a `show` band (04 §7 ▸ The
//! `show` target, Revision 1554; rulings ▸ Hundred-twenty-eighth round 3):
//! on `dmg` a blank line is LCDC's background and object bits, and a
//! flip owns LCDC's map bit, so the two cannot share a scene. Refused at
//! the scene's `raster` setting, D-SHOW-BESIDE-DOUBLE, with no fix.

const HEAD: &str = "tiles ts (empty, wall)
map flip cell 8 ram double legend { '.': empty } \"\"\"
..
\"\"\"
map flat cell 8 legend { '.': empty } \"\"\"
..
\"\"\"
raster veil show {
  lines 0..144: false
}
raster sway scroll.x {
  lines 0..144: 3
}
";

const MESSAGE: &str =
    "scene Room shows the show band veil on its double map flip: the two cannot share a scene";
const REMEDY: &str =
    "drop double from map flip, or wipe by scrolling with a scroll.x or scroll.y band";

fn diags(body: &str) -> Vec<ldh_diag::Diagnostic> {
    let src = format!("{HEAD}{body}");
    let parse = ldh_syntax::check("t.ldh", &src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    ldh_check::check(&[parse]).diagnostics
}

fn codes(body: &str) -> Vec<String> {
    diags(body)
        .iter()
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect()
}

#[test]
fn a_show_band_in_a_scene_whose_map_is_double_is_refused_at_its_setting() {
    let got = diags("scene Room {\n  map flip\n  raster veil\n  wait 9\n}\nstart Room\n");
    assert_eq!(got.len(), 1, "{got:#?}");
    let d = &got[0];
    assert_eq!(d.code.name(), "D-SHOW-BESIDE-DOUBLE");
    assert_eq!((d.primary.line, d.primary.col), (16, 10));
    assert_eq!(d.message, MESSAGE);
    assert_eq!(d.remedy.as_deref(), Some(REMEDY));
    assert!(d.fixes.is_empty(), "{:?}", d.fixes);
    assert_eq!(d.code.fixability(), ldh_diag::Fixability::Never);
}

#[test]
fn the_refusal_stands_whichever_setting_comes_first() {
    let got = codes("scene Room {\n  raster veil\n  map flip\n  wait 9\n}\nstart Room\n");
    assert_eq!(got, [format!("D-SHOW-BESIDE-DOUBLE: {MESSAGE}")]);
}

#[test]
fn a_double_map_named_through_a_let_array_is_refused_too() {
    let got = codes(
        "var stage: u8 = 0\nlet LEVELS = [flat, flip]\nscene Room {\n  map LEVELS[stage]\n  raster veil\n  wait 9\n}\nstart Room\n",
    );
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with(
            "D-SHOW-BESIDE-DOUBLE: scene Room shows the show band veil on its double map flip"
        ),
        "{got:#?}"
    );
}

#[test]
fn what_must_still_work() {
    // A scroll band beside a double map.
    assert!(codes("scene Room {\n  map flip\n  raster sway\n  wait 9\n}\nstart Room\n").is_empty());
    // A show band beside a map that is not double.
    assert!(codes("scene Room {\n  map flat\n  raster veil\n  wait 9\n}\nstart Room\n").is_empty());
    // A show band in a scene with no map, beside another scene's double map.
    assert!(
        codes(
            "scene Room {\n  raster veil\n  wait 9\n  goto Hall\n}\nscene Hall {\n  map flip\n  wait 9\n}\nstart Room\n"
        )
        .is_empty()
    );
    // An array of maps none of which is double.
    assert!(
        codes("var stage: u8 = 0\nlet LEVELS = [flat, flat]\nscene Room {\n  map LEVELS[stage]\n  raster veil\n  wait 9\n}\nstart Room\n")
            .is_empty()
    );
}
