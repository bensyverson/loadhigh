//! D-SAVED-TAG-CLASH (review rv165 F3): two `saved` vars whose save tags
//! (ldh-ir sav.rs ▸ tag, over the name and the type's form) are the same
//! are refused by the checker, so neither executor runs a program whose
//! restore cannot tell them apart. `v328: u8` and `v401: u8` both fold to
//! 0xEA70; `s1153: u8` and `s22: u16` both to 0x4527.

fn parse(name: &str, src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check(name, src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    parse
}

fn shown(files: &[ldh_syntax::Parse]) -> Vec<String> {
    ldh_check::check(files)
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{}:{}:{} {} {} {}",
                d.primary.file,
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

/// `src` with a game that declares save RAM after it, so its lines keep
/// their numbers.
fn one(src: &str) -> Vec<String> {
    let src = format!("{src}game G {{ target: dmg, edition: 1, sram: 8192 }}\n");
    shown(&[parse("t.ldh", &src)])
}

#[test]
fn two_saved_vars_of_one_tag_are_refused_at_the_second() {
    assert_eq!(
        one("var v328: u8 = 1 saved\nvar v401: u8 = 2 saved\n"),
        [
            "t.ldh:2:5 D-SAVED-TAG-CLASH saved var v401 has the save tag of v328 at :1 (0xEA70), so a restore cannot tell them apart rename v401 or v328: a saved var's tag comes from its name and its type, a saved canvas's from its name and its size"
        ]
    );
}

/// The tag reads the type: two types can clash, and the clashing names
/// with another type do not; a var not saved has no tag.
#[test]
fn the_tag_reads_the_type_and_only_saved_vars_have_one() {
    let got = one("var s1153: u8 = 1 saved\nvar s22: u16 = 2 saved\n");
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with(
            "t.ldh:2:5 D-SAVED-TAG-CLASH saved var s22 has the save tag of s1153 at :1 (0x4527)"
        ),
        "{got:#?}"
    );
    let got = one("var v328: u8 = 1 saved\nvar v401: u16 = 2 saved\n");
    assert!(got.is_empty(), "{got:#?}");
    let got = one("var v328: u8 = 1 saved\nvar v401: u8 = 2\n");
    assert!(got.is_empty(), "{got:#?}");
}

#[test]
fn a_clash_across_files_names_the_first_vars_file() {
    let a = parse(
        "a.ldh",
        "game G { target: dmg, edition: 1, sram: 8192 }\nvar v328: u8 = 1 saved\n",
    );
    let b = parse("b.ldh", "var v401: u8 = 2 saved\n");
    let got = shown(&[a, b]);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with(
            "b.ldh:1:5 D-SAVED-TAG-CLASH saved var v401 has the save tag of v328 at a.ldh:2 (0xEA70)"
        ),
        "{got:#?}"
    );
}

/// Reported beside an unrelated error, which a code no judge owns could
/// vanish beside (project/gotchas.md, 2026-11-14).
#[test]
fn a_clash_is_reported_beside_another_error() {
    let got = one("var v328: u8 = 1 saved\nvar v401: u8 = 2 saved\nvar bad: u8 = true\n");
    assert!(
        got.iter().any(|d| d.contains("D-SAVED-TAG-CLASH")),
        "{got:#?}"
    );
    assert!(got.len() >= 2, "{got:#?}");
}

/// Review rv263 F3: a `saved` canvas's record is tagged too (ldh-ir
/// canvas.rs ▸ save_tag, over its name and `canvas<w>x<h>`), so two whose
/// tags are the same are refused as two vars are: `caey` and `calm` at
/// 16x16 both fold to 0x33CF. The interpreter gave `calm` the record of
/// `caey` on a restore.
#[test]
fn two_saved_canvases_of_one_tag_are_refused_at_the_second() {
    assert_eq!(
        one("canvas caey 16x16 saved\ncanvas calm 16x16 saved\n"),
        [
            "t.ldh:2:8 D-SAVED-TAG-CLASH saved canvas calm has the save tag of caey at :1 (0x33CF), so a restore cannot tell them apart rename calm or caey: a saved var's tag comes from its name and its type, a saved canvas's from its name and its size"
        ]
    );
}

/// The canvas's tag reads its size, and only a `saved` canvas has one.
#[test]
fn a_canvas_tag_reads_its_size_and_only_saved_canvases_have_one() {
    let got = one("canvas caey 16x16 saved\ncanvas calm 16x24 saved\n");
    assert!(got.is_empty(), "{got:#?}");
    let got = one("canvas caey 16x16 saved\ncanvas calm 16x16\n");
    assert!(got.is_empty(), "{got:#?}");
}

/// A var and a canvas share one set of tags, whichever comes first: `pad`
/// at 16x16 and `v14040: u8` both fold to 0x7C03.
#[test]
fn a_saved_var_and_a_saved_canvas_of_one_tag_clash_either_way() {
    let got = one("var v14040: u8 = 1 saved\ncanvas pad 16x16 saved\n");
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with(
            "t.ldh:2:8 D-SAVED-TAG-CLASH saved canvas pad has the save tag of v14040 at :1 (0x7C03)"
        ),
        "{got:#?}"
    );
    let got = one("canvas pad 16x16 saved\nvar v14040: u8 = 1 saved\n");
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with(
            "t.ldh:2:5 D-SAVED-TAG-CLASH saved var v14040 has the save tag of pad at :1 (0x7C03)"
        ),
        "{got:#?}"
    );
}
