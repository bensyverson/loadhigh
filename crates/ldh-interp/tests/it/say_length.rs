//! A `say` or `dialog` text that shows more than 128 glyphs, the limit for
//! a text drawn whole (rulings ▸ Hundred-sixteenth round 1, question 920
//! (a); question 862 (b)), stops the run as the debug check
//! `text_too_long`, and its render stops one glyph past the limit, so a
//! chain of stored texts each showing the one before twice stops fast
//! rather than rendering 2^n glyphs before its first page. The limit was a
//! text place's glyph buffer, the hardware map's 1,024 cells on `dmg`
//! (rulings ▸ Ninety-fourth round 1, question 604 (a)), until question 920
//! (a): the boundary tests moved from 11 links (a[10], 1,024 glyphs) to 8
//! (a[7], 128), and a say of 1,024 glyphs now stops.

use ldh_interp::{DebugCheck, RunError, TestOutcome};

use crate::support::{doubling_texts, eightfold_texts, input, parse_clean, run};
use crate::waits::outcomes;

const GAME: &str = "game G { target: dmg, edition: 1 }\n";

/// The most glyphs a say or dialog shows (ldh_tables::MAX_TEXT_GLYPHS).
const LIMIT: u32 = 128;

/// A scene with a message box that builds a chain of `n` links, `a[k]`
/// showing 2^k glyphs ([`doubling_texts`]), and then runs `body`; `k` is an
/// index past the array, which stops the run (`bounds`) if a render ever
/// reads `a[k]`.
fn source(n: usize, body: &str) -> String {
    built(n, &doubling_texts(n), body)
}

/// A scene with a message box whose `a[7]` shows 2^21 glyphs, about two
/// million, through the 8 levels a shown text may nest
/// ([`eightfold_texts`]), and then runs `body`. A 22-link doubling chain
/// did, until rulings ▸ Hundred-seventeenth round 3 made 8 levels the
/// limit.
fn eightfold(body: &str) -> String {
    built(8, &eightfold_texts(), body)
}

fn built(n: usize, chain: &str, body: &str) -> String {
    format!(
        "{GAME}var a: text[{n}]\nvar k: u8 = 99\nscene S {{\n  messages rows 4 at row 14\n{chain}{body}  wait 9\n}}\nstart S\n"
    )
}

fn stop(src: &str) -> Result<(), RunError> {
    let files = parse_clean("t.ldh", src);
    run(&files, &input(30, &[])).map(|_| ())
}

fn too_long(r: Result<(), RunError>) {
    assert!(
        matches!(
            r,
            Err(RunError::Debug {
                check: DebugCheck::SayTooLong { limit: LIMIT },
                ..
            })
        ),
        "{r:?}"
    );
}

/// About two million glyphs through `say`, which as 22 links took 4.7 s to
/// render before the first page (leaf `c4T2Fc`). The time is the
/// pre-release test's below.
#[test]
fn a_say_of_a_doubling_chain_stops_as_text_too_long() {
    too_long(stop(&eightfold("  await say a[7] speed max\n")));
}

#[test]
fn a_dialog_past_the_limit_stops_as_text_too_long() {
    too_long(stop(&source(12, "  await dialog a[11]\n")));
}

#[test]
fn a_say_of_one_glyph_past_the_limit_stops() {
    too_long(stop(&source(8, "  await say \"{a[7]}!\" speed max\n")));
}

/// 1,024 glyphs, the map's cells, paged on before question 920 (a).
#[test]
fn a_say_of_the_maps_cells_stops() {
    too_long(stop(&source(11, "  await say a[10] speed max\n")));
}

/// The render stops one glyph past the limit, so `a[k]` after it is never
/// read (it would stop as `bounds`).
#[test]
fn a_says_render_stops_one_glyph_past_the_limit() {
    too_long(stop(&source(
        8,
        "  await say \"{a[7]}!{a[k]}\" speed max\n",
    )));
}

/// Exactly the limit pages on. Green before the change too: it guards the
/// limit's boundary against an off-by-one.
#[test]
fn a_say_of_exactly_the_limit_pages_on() {
    assert_eq!(stop(&source(8, "  await say a[7] speed max\n")), Ok(()));
}

/// The check's name and wording, as `--json` and the report give them.
#[test]
fn the_check_is_named_text_too_long() {
    let c = DebugCheck::SayTooLong { limit: LIMIT };
    assert_eq!(c.name(), "text_too_long");
    assert_eq!(
        c.to_string(),
        "a say or dialog shows a text of more than 128 glyphs, the most a say or dialog may show"
    );
}

/// `ldh test` stops at it too: a debug check stops every run.
#[test]
fn ldh_test_stops_at_it() {
    let src = format!(
        "var a: text[8]\nscene S {{\n  messages rows 4 at row 14\n{}  await say a[7] speed max\n  wait 9\n}}\nstart S\ntest T \"long\" in S {{\n  tick 2\n}}\n",
        eightfold_texts()
    );
    let mut o = outcomes(&src);
    assert_eq!(o.len(), 1, "{o:?}");
    let o = o.pop().unwrap().1;
    assert!(
        matches!(
            &o,
            TestOutcome::Stopped {
                error: RunError::Debug {
                    check: DebugCheck::SayTooLong { limit: LIMIT },
                    ..
                },
                ..
            }
        ),
        "{o:?}"
    );
}

/// The chain through `say` stops within a second: a time bound, so
/// pre-release only (AGENTS.md).
#[test]
#[ignore = "pre-release: measures wall time"]
fn prerelease_timing_a_say_of_a_doubling_chain_stops_within_a_second() {
    let t = std::time::Instant::now();
    too_long(stop(&eightfold("  await say a[7] speed max\n")));
    assert!(
        t.elapsed() < std::time::Duration::from_secs(1),
        "{:?}",
        t.elapsed()
    );
}
