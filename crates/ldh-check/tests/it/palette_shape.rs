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
    // `#0f0`, not `#fff`: `#fff` is white in RGB555, which the merge
    // warning would report beside the count this test pins.
    let src = "palette three (white, lightgray, darkgray)\npalette five (white, lightgray, darkgray, black, #0f0)\npalette one (black)\n";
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
    // `#0f0` last, not `#ffffff`: `#ffffff` is `#fff` in RGB555, which
    // the merge warning would report beside the digits this test pins.
    let src = "palette four (#1234, #12345, #fff, #0f0)\n";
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
/// digits, upper case too, and the palette is set and runs. (`#00ff00`,
/// not `#FF0000`: `#f00` and `#FF0000` are one color in RGB555, which
/// the merge warning reports.)
#[test]
fn four_colors_of_3_or_6_digits_are_clean() {
    let src = "palette ok (white, #f00, #00ff00, black)\npalette grays (white, lightgray, darkgray, black)\nscene Play {\n  bg.pal = ok\n  wait 1\n  bg.pal = grays\n  wait 1\n}\nstart Play\n";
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

// ---- W-PALETTE-COLORS-MERGE (review rv220 F3) -------------------------------

/// The warning's rendered line: the later color, both spellings named.
fn merge(line: u32, col: u32, end: u32, name: &str, a: &str, b: &str) -> String {
    format!(
        "{line}:{col}-{end} W-PALETTE-COLORS-MERGE palette {name}: {a} and {b} \
are one color in RGB555, which keeps each channel's top 5 bits | \
make the two colors differ in some channel's top 5 bits, or drop one"
    )
}

/// A repeated gray is two spellings of one color, warned at the repeat.
#[test]
fn a_repeated_gray_warns_at_the_repeat() {
    let src = "palette dup (white, white, darkgray, black)\n";
    assert_eq!(
        shown(src),
        vec![merge(1, 21, 26, "dup", "white", "white")],
        "{src}"
    );
}

/// `#rgb` doubles each digit, so `#f00` and `#ff0000` are one RGB555
/// color; so are two spellings that differ only below the top 5 bits.
#[test]
fn two_hex_spellings_of_one_color_warn() {
    let src = "palette trunc (white, #f00, #ff0000, black)\n";
    assert_eq!(
        shown(src),
        vec![merge(1, 29, 36, "trunc", "#f00", "#ff0000")],
        "{src}"
    );
    let src = "palette near (white, #ff0000, #f80000, black)\n";
    assert_eq!(
        shown(src),
        vec![merge(1, 31, 38, "near", "#ff0000", "#f80000")],
        "{src}"
    );
}

/// The grays are gbcli's known gray palette (`#ffffff #aaaaaa #555555
/// #000000`, 09 ▸ Palettes), so a hex color can spell a gray, and the
/// first spelling a later color collides with is the one named.
#[test]
fn a_hex_color_can_spell_a_gray() {
    let src = "palette hexgray (white, lightgray, black, #000000)\n";
    assert_eq!(
        shown(src),
        vec![merge(1, 43, 50, "hexgray", "black", "#000000")],
        "{src}"
    );
    let src = "palette up (white, #FFF, #ffffff, black)\n";
    assert_eq!(
        shown(src),
        vec![
            merge(1, 20, 24, "up", "white", "#FFF"),
            merge(1, 26, 33, "up", "white", "#ffffff"),
        ],
        "{src}"
    );
}

/// A palette gray is a shade (`byte_of`), while a hex entry takes the
/// project's rule, which the checker never sees. So a gray beside a hex
/// spelling of its color builds as one shade only where the gray's shade
/// holds under every rule gbcli may pick: white (0) and black (3). Under
/// the stretched rule `lightgray` and `#aaaaaa` build as shades 1 and 3
/// (review rv225 F5), so the pair is silent.
#[test]
fn a_gray_beside_its_spelling_warns_only_where_its_shade_is_fixed() {
    let warned = |src: &str| -> Vec<String> {
        diags(src)
            .iter()
            .filter(|d| d.code == ldh_diag::Code::PaletteColorsMerge)
            .map(|d| d.message.clone())
            .collect()
    };
    for (gray, hex) in [("lightgray", "#aaaaaa"), ("darkgray", "#555555")] {
        let src = format!("palette p (white, {gray}, {hex}, black)\n");
        assert_eq!(warned(&src), Vec::<String>::new(), "{gray} vs {hex}: {src}");
    }
    for (gray, hex) in [("white", "#ffffff"), ("black", "#000000")] {
        let src = format!("palette p ({gray}, {hex}, lightgray, darkgray)\n");
        let got = warned(&src);
        assert_eq!(got.len(), 1, "{gray} vs {hex}: {got:?}\n{src}");
        assert!(got[0].contains(gray) && got[0].contains(hex), "{got:?}");
    }
}

/// A `shade` pin moves a hex entry alone — a gray is its shade whatever
/// gbcli answered for its color (`byte_of`) — so a pin that moves the
/// spelling away from the gray's shade silences the warning, and one that
/// keeps it agrees. (`darkgray`: the pin must land on a shade no entry
/// holds, or it makes a collision of its own, as the tests below show.)
#[test]
fn a_pin_that_moves_a_spelling_silences_the_warning() {
    let warned = |src: &str| -> Vec<String> {
        diags(src)
            .iter()
            .filter(|d| d.code == ldh_diag::Code::PaletteColorsMerge)
            .map(|d| d.message.clone())
            .collect()
    };
    let src = "palette p (white, #fff, lightgray, black)\nshade #fff darkgray\n";
    assert_eq!(warned(src), Vec::<String>::new(), "{src}");
    let src = "palette p (white, #fff, lightgray, black)\nshade #fff white\n";
    assert_eq!(warned(src).len(), 1, "{src}");
}

/// The warning's rendered line where a pin decided the collision: both
/// build the pin's shade, and the words name it.
fn pinned_merge(
    line: u32,
    col: u32,
    end: u32,
    name: &str,
    a: &str,
    b: &str,
    pin: (u8, &str),
) -> String {
    let (shade, pin) = pin;
    format!(
        "{line}:{col}-{end} W-PALETTE-COLORS-MERGE palette {name}: {a} and {b} \
both build shade {shade}, which shade {pin} pins | \
make the two colors differ in some channel's top 5 bits, or drop one"
    )
}

fn warned(src: &str) -> Vec<String> {
    diags(src)
        .iter()
        .filter(|d| d.code == ldh_diag::Code::PaletteColorsMerge)
        .map(|d| d.message.clone())
        .collect()
}

/// A pin holds a hex entry to a shade, so a gray of that shade and the
/// pinned entry must build as one shade whatever rule gbcli picked for the
/// hex color (review rv231 F3): `palette p (white, lightgray, #aaaaaa,
/// black)` over bright art builds entries `[0, 1, 1, 3]`.
#[test]
fn a_pin_that_puts_a_spelling_on_a_grays_shade_warns() {
    let src = "palette p (white, lightgray, #aaaaaa, black)\nshade #aaaaaa lightgray\n";
    assert_eq!(
        shown(src),
        vec![pinned_merge(
            1,
            30,
            37,
            "p",
            "lightgray",
            "#aaaaaa",
            (1, "#aaaaaa")
        )],
        "{src}"
    );
}

/// Two hex colors of different RGB555 pinned to one shade must build as
/// one shade (review rv231 F3): the pins, not a shared color, make the
/// collision.
#[test]
fn two_hex_colors_pinned_to_one_shade_warn() {
    let src = "palette p (#f00, #0f0, lightgray, black)\nshade #f00 white\nshade #0f0 white\n";
    assert_eq!(
        shown(src),
        vec![pinned_merge(1, 18, 22, "p", "#f00", "#0f0", (0, "#0f0"))],
        "{src}"
    );
}

/// A pin moving white's spelling onto black silences the white pair and
/// makes the spelling collide with the `black` entry (review rv231 F3):
/// the warning is at the later entry, naming the pinned spelling.
#[test]
fn a_spelling_pinned_onto_a_gray_of_that_shade_warns_at_the_gray() {
    let src = "palette p (white, #ffffff, lightgray, black)\nshade #ffffff black\n";
    assert_eq!(
        shown(src),
        vec![pinned_merge(
            1,
            39,
            44,
            "p",
            "#ffffff",
            "black",
            (3, "#ffffff")
        )],
        "{src}"
    );
}

/// The pin's shade is known for any hex color, not just a gray's spelling,
/// so a hex entry pinned to a gray's shade collides with that gray.
#[test]
fn a_pin_can_put_a_hex_of_another_color_on_a_grays_shade() {
    let src = "palette p (white, #f00, lightgray, black)\nshade #f00 white\n";
    assert_eq!(
        shown(src),
        vec![pinned_merge(1, 19, 23, "p", "white", "#f00", (0, "#f00"))],
        "{src}"
    );
}

/// Pins that keep two entries on different shades warn nothing, and a
/// pinned hex on a shade no entry holds collides with none. An unpinned
/// hex color's shade stays gbcli's to choose, so its pair with a gray is
/// silent as before.
#[test]
fn pins_that_keep_the_shades_apart_warn_nothing() {
    let src = "palette p (#f00, #0f0, lightgray, black)\nshade #f00 white\nshade #0f0 darkgray\n";
    assert_eq!(warned(src), Vec::<String>::new(), "{src}");
    let src = "palette p (white, #f00, lightgray, black)\nshade #f00 darkgray\n";
    assert_eq!(warned(src), Vec::<String>::new(), "{src}");
    let src = "palette p (white, lightgray, #aaaaaa, black)\n";
    assert_eq!(warned(src), Vec::<String>::new(), "{src}");
}

/// Colors that differ in some channel's top 5 bits warn nothing; a
/// color another rule already refuses (a 4-digit hex, a name no gray)
/// is not a color to compare, and the grays a bad name would collide
/// with stay silent.
#[test]
fn colors_that_differ_warn_nothing() {
    let src = "palette ok (white, #f00, #0f0, black)\n";
    assert_eq!(shown(src), Vec::<String>::new(), "{src}");
    let src = "palette skip (#1234, #12345, white, #0f0)\n";
    let got = diags(src);
    let codes: Vec<_> = got
        .iter()
        .map(|d| (d.primary.line, d.primary.col, d.code.name()))
        .collect();
    assert_eq!(
        codes,
        vec![(1, 15, "D-PALETTE-COLORS"), (1, 22, "D-PALETTE-COLORS"),],
        "{src}"
    );
    let src = "palette nm (whte, black, black, white)\n";
    let got = diags(src);
    let codes: Vec<_> = got
        .iter()
        .map(|d| (d.primary.line, d.primary.col, d.code.name()))
        .collect();
    assert_eq!(
        codes,
        vec![(1, 13, "D-UNKNOWN-NAME"), (1, 26, "W-PALETTE-COLORS-MERGE"),],
        "{src}"
    );
}

/// Each colliding color is its own fault, named against the first
/// spelling it collides with, and the count's refusal stands beside it.
#[test]
fn each_colliding_color_warns_once() {
    let src = "palette same (white, white, white, black)\n";
    assert_eq!(
        shown(src),
        vec![
            merge(1, 22, 27, "same", "white", "white"),
            merge(1, 29, 34, "same", "white", "white"),
        ],
        "{src}"
    );
    let src = "palette short (white, white, lightgray)\n";
    let got = diags(src);
    let codes: Vec<_> = got
        .iter()
        .map(|d| (d.primary.line, d.primary.col, d.code.name()))
        .collect();
    assert_eq!(
        codes,
        vec![
            (1, 15, "D-PALETTE-COLORS"),
            (1, 23, "W-PALETTE-COLORS-MERGE")
        ],
        "{src}"
    );
}

/// No example game draws the warning (review rv220 F3's guard).
#[test]
fn no_example_game_draws_the_warning() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut games = 0;
    for dir in std::fs::read_dir(&root).expect("examples/") {
        let dir = dir.expect("an entry").path();
        let Ok(files) = std::fs::read_dir(&dir) else {
            continue;
        };
        for f in files {
            let f = f.expect("an entry").path();
            if f.extension().is_some_and(|e| e == "ldh") {
                games += 1;
                let src = std::fs::read_to_string(&f).expect("the game's source");
                let parses = [ldh_syntax::check("game.ldh", &src)];
                let warned: Vec<_> = ldh_check::check(&parses)
                    .diagnostics
                    .iter()
                    .filter(|d| d.code == ldh_diag::Code::PaletteColorsMerge)
                    .map(|d| format!("{}:{} {}", d.primary.line, d.primary.col, d.message))
                    .collect();
                assert!(warned.is_empty(), "{}: {warned:?}", f.display());
            }
        }
    }
    assert!(games >= 5);
}
