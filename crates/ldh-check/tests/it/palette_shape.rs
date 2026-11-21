//! D-PALETTE-COLORS (09 ▸ Palettes: `palette` names a 4-color set; a
//! color is a gray or `#rgb` or `#rrggbb`): a palette of another count, or
//! a hex color of 4 or 5 digits, which the lexer takes as COLOR (3 to 6
//! digits), is refused at its declaration. Both checked clean, and the
//! elaborator then gave the palette no colors, so the build failed late.

use ldh_diag::Diagnostic;

const REMEDY: &str =
    "write 4 colors, each white, lightgray, darkgray, black or a hex color such as #f00 or #ff0000";

fn diags(src: &str) -> Vec<Diagnostic> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(
        parses[0].errors().is_empty(),
        "{:?}\n{src}",
        parses[0].errors()
    );
    ldh_check::check(&parses).diagnostics
}

/// Each as `line:col-end CODE message | remedy`, `end` the column past
/// the span on its line.
fn shown(src: &str) -> Vec<String> {
    diags(src)
        .iter()
        .map(|d| {
            format!(
                "{}:{}-{} {} {} | {}",
                d.primary.line,
                d.primary.col,
                d.primary.col as usize + (d.primary.end - d.primary.start),
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

fn count(line: u32, col: u32, end: u32, name: &str, n: usize) -> String {
    format!(
        "{line}:{col}-{end} D-PALETTE-COLORS palette {name}: a palette has 4 colors, not {n} | {REMEDY}"
    )
}

fn digits(line: u32, col: u32, end: u32, name: &str, color: &str) -> String {
    format!(
        "{line}:{col}-{end} D-PALETTE-COLORS palette {name}: {color} is no color; a hex color has 3 or 6 digits | {REMEDY}"
    )
}

#[test]
fn another_count_is_refused_at_the_list() {
    let src = "palette three (white, lightgray, darkgray)\npalette five (white, lightgray, darkgray, black, #fff)\npalette one (black)\n";
    assert_eq!(
        shown(src),
        vec![
            count(1, 15, 43, "three", 3),
            count(2, 14, 55, "five", 5),
            count(3, 13, 20, "one", 1),
        ],
        "{src}"
    );
}

#[test]
fn a_color_of_4_or_5_digits_is_refused_at_the_color() {
    let src = "palette four (#1234, #12345, #fff, #ffffff)\n";
    assert_eq!(
        shown(src),
        vec![
            digits(1, 15, 20, "four", "#1234"),
            digits(1, 22, 28, "four", "#12345")
        ],
        "{src}"
    );
}

/// Each fault is its own: a short list holding a short color draws both,
/// and an unknown name is still D-UNKNOWN-NAME beside the count.
#[test]
fn each_fault_is_reported_once() {
    let src = "palette p (#1234, white)\npalette q (whte, black)\n";
    let got = diags(src);
    let codes: Vec<_> = got
        .iter()
        .map(|d| (d.primary.line, d.primary.col, d.code.name()))
        .collect();
    assert_eq!(
        codes,
        vec![
            (1, 11, "D-PALETTE-COLORS"),
            (1, 12, "D-PALETTE-COLORS"),
            (2, 11, "D-PALETTE-COLORS"),
            (2, 12, "D-UNKNOWN-NAME"),
        ],
        "{src}"
    );
}

/// What must still work: four colors, grays and hex colors of 3 and 6
/// digits, upper case too, and the palette is set and runs.
#[test]
fn four_colors_of_3_or_6_digits_are_clean() {
    let src = "palette ok (white, #f00, #FF0000, black)\npalette grays (white, lightgray, darkgray, black)\nscene Play {\n  bg.pal = ok\n  wait 1\n  bg.pal = grays\n  wait 1\n}\nstart Play\n";
    assert_eq!(shown(src), Vec::<String>::new(), "{src}");
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(ldh_check::check(&parses).typed.runnable(), "{src}");
}

/// The item is the palette, as D-PALETTE-NAME's is.
#[test]
fn the_item_is_the_palette() {
    let got = diags("palette three (white, lightgray, darkgray)\n");
    assert_eq!(got.len(), 1, "{got:#?}");
    assert_eq!(got[0].item.as_deref(), Some("palette three"), "{got:#?}");
}
