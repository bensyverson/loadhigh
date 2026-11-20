//! 02 ▸ NFC: a string literal's value is composed through gbcli's one
//! composition table (`gbcli_protocol::marks`), singletons mapped first, then
//! a base and one table mark at a time, left to right; a combining mark the
//! table could hold that it does not join is D-UNKNOWN-DECOMPOSED.

use ldh_check::nfc::{self, Unjoined};

// ---- the composer ------------------------------------------------------------

#[test]
fn latin_pairs_compose() {
    assert_eq!(nfc::normalize("Cafe\u{301}"), "Caf\u{e9}");
    assert_eq!(nfc::normalize("A\u{30a}ngstr\u{f6}m"), "\u{c5}ngstr\u{f6}m");
    assert_eq!(nfc::normalize("garc\u{327}on"), "gar\u{e7}on");
}

#[test]
fn kana_pairs_compose() {
    // か + U+3099 is が; ハ + U+309A is パ.
    assert_eq!(nfc::normalize("\u{304b}\u{3099}"), "\u{304c}");
    assert_eq!(
        nfc::normalize("\u{30cf}\u{309a}\u{30f3}"),
        "\u{30d1}\u{30f3}"
    );
}

#[test]
fn singletons_map_first() {
    // U+212A KELVIN SIGN is K, U+212B ANGSTROM SIGN is Å, and U+0341 is
    // U+0301, which then joins the e before it.
    assert_eq!(nfc::normalize("\u{212a}\u{212b}"), "K\u{c5}");
    assert_eq!(nfc::normalize("e\u{341}"), "\u{e9}");
    // A Kelvin sign followed by a cedilla: mapped to K, then composed with
    // the table's K + U+0327, Ķ.
    assert_eq!(nfc::normalize("\u{212a}\u{327}"), "\u{136}");
}

#[test]
fn a_string_with_no_marks_is_untouched() {
    for s in [
        "hello, world",
        "\u{65e5}\u{672c}\u{8a9e}",
        "\u{2126} ohm",
        "",
    ] {
        assert_eq!(nfc::normalize(s), s);
        assert!(
            nfc::compose(s.chars().map(|c| (Some(c), ())))
                .unjoined
                .is_empty()
        );
    }
}

#[test]
fn an_unjoined_mark_is_kept_and_reported_with_what_precedes_it() {
    let tagged = "Cafe\u{331}!".char_indices().map(|(i, c)| (Some(c), i));
    let composed = nfc::compose(tagged);
    assert_eq!(
        composed.unjoined,
        [Unjoined {
            before: Some((Some('e'), 3)),
            mark: '\u{331}',
            at: 4,
        }]
    );
    let text: String = composed.units.iter().filter_map(|u| u.0).collect();
    assert_eq!(text, "Cafe\u{331}!");
}

#[test]
fn a_pair_outside_the_table_is_unjoined_though_nfc_composes_it() {
    // NFC composes A + U+030C to U+01CD; the table holds Latin-1 and
    // Latin Extended-A only (02 ▸ NFC, Revision 13).
    let composed = nfc::compose("A\u{30c}".chars().map(|c| (Some(c), ())));
    assert_eq!(composed.unjoined.len(), 1);
    assert_eq!(composed.unjoined[0].mark, '\u{30c}');
}

#[test]
fn a_mark_after_no_character_is_unjoined() {
    // At the start, and after a unit that is no character (a hole or a
    // named glyph), no base precedes the mark.
    let start = nfc::compose("\u{301}e".chars().map(|c| (Some(c), ())));
    assert_eq!(start.unjoined[0].before, None);
    let glyph = nfc::compose([(None, 0), (Some('\u{301}'), 1)]);
    assert_eq!(glyph.unjoined[0].before, Some((None, 0)));
}

#[test]
fn one_cluster_is_reported_once() {
    // The mark after an unjoined one is part of the same refused cluster.
    let composed = nfc::compose("e\u{331}\u{301} a\u{331}".chars().map(|c| (Some(c), ())));
    let marks: Vec<char> = composed.unjoined.iter().map(|u| u.mark).collect();
    assert_eq!(marks, ['\u{331}', '\u{331}']);
}

// ---- the checker -------------------------------------------------------------

fn all(src: &str) -> Vec<ldh_diag::Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses).diagnostics
}

fn decomposed(src: &str) -> Vec<ldh_diag::Diagnostic> {
    all(src)
        .into_iter()
        .filter(|d| d.code.name() == "D-UNKNOWN-DECOMPOSED")
        .collect()
}

fn in_scene(text: &str) -> String {
    format!("scene S {{\n  text \"{text}\" at (0, 0)\n}}\n")
}

#[test]
fn an_unknown_decomposed_pair_is_reported_at_its_mark() {
    for written in ["Cafe\u{331} au lait", "Cafe\\u{331} au lait"] {
        let ds = decomposed(&in_scene(written));
        assert_eq!(ds.len(), 1, "{written}: {ds:?}");
        let d = &ds[0];
        assert_eq!((d.primary.line, d.primary.col), (2, 13), "{written}");
        assert_eq!(
            d.message,
            "\"Cafe…\" holds e followed by U+0331, a combining mark the composition table does not join to e"
        );
        assert_eq!(
            d.remedy.as_deref(),
            Some(
                "write the composed character, or draw the cluster as a named glyph and write it by its name"
            )
        );
    }
}

#[test]
fn composed_pairs_are_clean_and_unknown_ones_are_not() {
    for joined in [
        "Cafe\u{301}",
        "Cafe\\u{301}",
        "\u{304b}\u{3099}",
        "\u{30cf}\\u{309a}",
        "\u{212a}\u{327}",
        "e\u{341}",
        "plain",
    ] {
        assert!(decomposed(&in_scene(joined)).is_empty(), "{joined}");
    }
    for unknown in ["A\u{30c}", "\u{304b}\u{309a}", "x\\u{300}"] {
        assert_eq!(decomposed(&in_scene(unknown)).len(), 1, "{unknown}");
    }
}

#[test]
fn a_mark_after_a_glyph_a_hole_or_nothing_names_it() {
    let base = |text: &str| {
        let ds = decomposed(&in_scene(text));
        assert_eq!(ds.len(), 1, "{text}: {ds:?}");
        ds[0].message.clone()
    };
    assert!(base("\\g{btn_a}\u{301}").contains("holds \\g{btn_a} followed by U+0301"));
    assert!(base("{ticks}\u{301}").contains("holds {ticks} followed by U+0301"));
    assert!(base("\u{301}x").contains("holds the string's start followed by U+0301"));
}

#[test]
fn an_escaped_brace_is_a_character_not_a_hole() {
    // `\u{7B}` is a literal brace (02 ▸ Literals), which no mark joins.
    let ds = decomposed(&in_scene("\\u{7B}\u{301}"));
    assert_eq!(ds.len(), 1);
    assert!(
        ds[0].message.contains("holds { followed by U+0301"),
        "{}",
        ds[0].message
    );
}

#[test]
fn a_short_escaped_brace_is_a_character_too() {
    // `\{` is the same brace (02 ▸ Literals, Revision 31).
    let ds = decomposed(&in_scene("\\{\u{301}"));
    assert_eq!(ds.len(), 1);
    assert!(
        ds[0].message.contains("holds { followed by U+0301"),
        "{}",
        ds[0].message
    );
}

#[test]
fn one_diagnostic_per_string_literal() {
    let src =
        "scene S {\n  text \"e\u{331} a\u{331}\" at (0, 0)\n  text \"o\u{331}\" at (0, 1)\n}\n";
    let at: Vec<(u32, u32)> = decomposed(src)
        .iter()
        .map(|d| (d.primary.line, d.primary.col))
        .collect();
    assert_eq!(at, [(2, 10), (3, 10)]);
}

#[test]
fn a_raw_string_is_not_normalized() {
    // `"""…"""` holds map literals and asm bodies (02 ▸ Literals), not text
    // drawn in a font.
    let src = "asm proc p(t: u16 in hl) reads [tbl] {\n  model { x = tbl[0] }\n  gb \"\"\"\n  ; e\u{331}\n  \"\"\"\n}\n";
    assert!(decomposed(src).is_empty());
    // The same characters in a plain string are reported.
    assert_eq!(decomposed(&in_scene("e\u{331}")).len(), 1);
}

// ---- linear cost -------------------------------------------------------------

fn best_of_three(f: impl Fn()) -> std::time::Duration {
    (0..3)
        .map(|_| {
            let t = std::time::Instant::now();
            f();
            t.elapsed()
        })
        .min()
        .expect("three runs")
}

#[track_caller]
fn grows_at_most(small: std::time::Duration, large: std::time::Duration, factor: f64) {
    let small = small.max(std::time::Duration::from_millis(2));
    eprintln!("small {small:?} large {large:?}");
    assert!(
        large.as_secs_f64() <= small.as_secs_f64() * factor,
        "{small:?} then {large:?}"
    );
}

#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_normalization_is_linear_in_the_string() {
    let mk = |n: usize| "e\u{301}\u{304b}\u{3099}A\u{30c}x".repeat(n);
    let (a, b) = (mk(20_000), mk(80_000));
    grows_at_most(
        best_of_three(|| drop(nfc::normalize(&a))),
        best_of_three(|| drop(nfc::normalize(&b))),
        8.0,
    );
}

#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_checking_a_long_marked_string_is_linear() {
    let mk = |n: usize| in_scene(&"e\u{301}\\u{3099}\u{304b}\u{3099}\\g{g}{ticks}".repeat(n));
    let (a, b) = (mk(2_000), mk(8_000));
    let run = |src: &str| {
        let parses = [ldh_syntax::check("t.ldh", src)];
        best_of_three(|| drop(ldh_check::check(&parses)))
    };
    grows_at_most(run(&a), run(&b), 8.0);
}
