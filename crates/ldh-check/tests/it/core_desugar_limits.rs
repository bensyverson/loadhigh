//! The desugarer (and the resolver after it) at the corpus and at the
//! parser's limits: it runs over
//! every corpus program without panicking, and over the deep shapes of
//! tests/it/depth.rs and review_probes2.rs without overflowing the test
//! harness's 2 MiB stack in a debug build (an overflow aborts the binary
//! with no `FAILED` line; project/gotchas.md).

use std::path::Path;

use ldh_check::core_lang::debug::{desugar_diagnostics, desugared, resolved};

fn sources_in(dir: &str) -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(dir);
    let mut paths: Vec<_> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "ldh"))
        .collect();
    paths.sort();
    paths
        .into_iter()
        .map(|p| {
            (
                p.display().to_string(),
                std::fs::read_to_string(&p).unwrap(),
            )
        })
        .collect()
}

#[test]
fn the_desugarer_runs_over_every_corpus_program() {
    let mut n = 0;
    for dir in [
        "fixtures/programs",
        "fixtures/parse/s4",
        "fixtures/parse/design",
        "fixtures/parse/checker",
    ] {
        for (name, src) in sources_in(dir) {
            let parses = [ldh_syntax::check(&name, &src)];
            let (core, ours) = desugared(&parses);
            if parses[0].errors().is_empty() && parses[0].file().items().next().is_some() {
                assert!(!core.is_empty(), "{name} desugars to nothing");
            }
            // Each diagnostic the desugarer gives, today's checker gives,
            // and every argument error today's checker gives, it gives.
            let theirs = ldh_check::check(&parses).diagnostics;
            for d in &ours {
                assert!(theirs.contains(d), "{name}: {d:?} is not today's");
            }
            for d in theirs
                .iter()
                .filter(|d| d.code.name().starts_with("D-ARG-"))
            {
                assert!(ours.contains(d), "{name}: {d:?} is missing");
            }
            n += 1;
        }
    }
    assert!(n > 100, "the corpus is {n} programs");
}

/// The desugarer's diagnostics of `src`, syntax errors and all; the
/// resolver runs over the same Core, so its walk meets the same shapes.
fn desugar_any(src: &str) -> usize {
    let parses = [ldh_syntax::check("t.ldh", src)];
    resolved(&parses);
    desugar_diagnostics(&parses).len()
}

fn chain(n: usize, sep: &str) -> String {
    let mut s = String::from("a");
    for _ in 0..n {
        s.push_str(sep);
        s.push('a');
    }
    s
}

#[test]
fn a_long_left_chain_is_desugared_whole() {
    // Past the depth limit, but its left spine is walked by a loop, so no
    // part of it is left undesugared (printed `<too deep>`).
    let src = format!(
        "var a: u8 = 1\nproc f() {{\n  let x = {}\n}}\n",
        chain(300, " + ")
    );
    let parses = [ldh_syntax::check("t.ldh", &src)];
    assert!(parses[0].errors().is_empty());
    assert!(!desugared(&parses).0.contains("<too deep>"));
}

#[test]
fn long_chains_desugar() {
    for n in [600, 3000, 10000] {
        desugar_any(&format!(
            "var a: bool = true\ntask f() {{\n  if {} {{ yield }}\n}}\n",
            chain(n, " && ")
        ));
        desugar_any(&format!(
            "var a: u8 = 1\nproc f() {{\n  let x = {}\n}}\n",
            chain(n, " + ")
        ));
        desugar_any(&format!(
            "var a: i8 = 1\nproc f() {{\n  let x = {}a\n}}\n",
            "-".repeat(n)
        ));
        desugar_any(&format!(
            "var a: i8 = 1\nproc f() {{\n  let x = {}a{}\n}}\n",
            "(".repeat(n),
            ")".repeat(n)
        ));
    }
}

#[test]
fn right_nested_calls_sums_and_comparisons_desugar() {
    for n in [250, 600, 10000] {
        let close = ")".repeat(n);
        desugar_any(&format!(
            "fn g(x: u8) -> u8 {{ return x }}\nvar a: u8 = 1\nproc f() {{\n  let x = {}a{close}\n}}\n",
            "g(".repeat(n)
        ));
        desugar_any(&format!(
            "fn g(x: u8, k: u8 = 1) -> u8 {{ return x }}\nvar a: u8 = 1\nproc f() {{\n  let x = {}a{close}\n}}\n",
            "g(x: ".repeat(n)
        ));
        desugar_any(&format!(
            "var a: u8 = 1\nproc f() {{\n  let x = {}a{close}\n}}\n",
            "clamp(1, 2, ".repeat(n)
        ));
        for open in ["(1 + ", "a + ("] {
            desugar_any(&format!(
                "var a: u8 = 1\nproc f() {{\n  let x = {}a{close}\n}}\n",
                open.repeat(n)
            ));
        }
        desugar_any(&format!(
            "union Act {{ Idle, Move(by: i8) }}\nfn g(x: bool) -> Act {{ return .Idle }}\nvar a: Act = Act.Idle\nproc f() {{\n  let x = {}a{close}\n}}\n",
            "g(a == ".repeat(n)
        ));
    }
}

#[test]
fn the_deepest_accepted_right_nested_shapes_desugar() {
    let mk = |n: usize, open: &str, close: &str| {
        format!(
            "fn g(x: u8) -> u8 {{ return x }}\nvar a: u8 = 1\nproc f() {{\n  let y: u8 = 2\n  let x: u8 = {}y{}\n  a = x\n}}\n",
            open.repeat(n),
            close.repeat(n)
        )
    };
    for (open, close) in [("g(", ")"), ("(1 + ", ")"), ("-(", ")"), ("[", "][0]")] {
        let mut n = 1;
        while ldh_syntax::check("t.ldh", &mk(n + 1, open, close))
            .errors()
            .is_empty()
            && n < 2000
        {
            n += 1;
        }
        assert_eq!(desugar_any(&mk(n, open, close)), 0, "{open}");
    }
}
