//! Probes from the independent review rv15 of the commit that parses
//! template holes into the tree. Each asserts the correct behavior and is
//! `#[ignore]`d because the parser does not do it yet; run them with
//! `cargo test -p ldh-syntax --test rv15_probes -- --ignored`.

use std::time::{Duration, Instant};

use ldh_syntax::check;

/// The tree is lossless on any input (every test in holes.rs asserts
/// `reprint`). Inside a hole, `ring<u8, 4>=` splits `>=` into `>` `=`
/// (forms.rs `ty` ▸ `split_current`), which adds a `sig` entry and moves
/// `self.window` up by one; `sub_parse` (parser/template.rs) then flushes
/// to `self.sig[window]` with the *local* `window` it computed before the
/// split, which now indexes the hole's last real token, not its closer, so
/// the trivia before the closer never reaches the tree: the space before
/// `}` is lost.
#[test]
#[ignore = "rv15: sub_parse flushes to a stale window after split_current in a hole"]
fn a_token_split_inside_a_hole_keeps_the_tree_lossless() {
    let src = "let A = \"{x as ring<u8, 4>= y }\"\n";
    let p = check("t.ldh", src);
    assert!(!p.errors().is_empty());
    assert_eq!(p.reprint(), src);
}

/// Parse time of `n` short lines, each a string whose hole holds a
/// character no token starts with, followed by `n` lines that each hold
/// one. Short lines keep each error's column cheap.
fn time_lex_errors(n: usize) -> Duration {
    let src = format!("{}{}", "let A = \"{ü}\"\n".repeat(n), "ü\n".repeat(n));
    let t = Instant::now();
    let p = check("t.ldh", &src);
    let took = t.elapsed();
    assert_eq!(p.errors().len(), 2 * n);
    took
}

/// The parser must never go quadratic. Each lex error in a hole is
/// inserted into the sorted `lex_error_starts` (parser/template.rs
/// `sub_lex_error`, `Vec::insert`), which shifts every lex error the
/// file's own lexing found after it, so n hole errors before n later ones
/// cost n squared: 1.19 s at n = 10,000 and 16.1 s at 40,000 in a debug
/// build on 2026-11-10 (13.6 times for 4 times the input; this test, run
/// with `--ignored`). Linear would take about 4 times; this allows 8.
#[test]
#[ignore = "rv15: sub_lex_error's Vec::insert makes hole lex errors quadratic"]
fn lex_errors_in_holes_parse_in_linear_time() {
    let small = time_lex_errors(10_000);
    let large = time_lex_errors(40_000);
    let ratio = large.as_secs_f64() / small.as_secs_f64();
    assert!(
        ratio < 8.0,
        "4x input took {ratio:.1}x the time ({small:?} -> {large:?})"
    );
}
