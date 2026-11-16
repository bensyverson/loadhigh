//! The desugarer (and the resolver after it) at the corpus and at the
//! parser's limits: it runs over
//! every corpus program without panicking, and over the deep shapes of
//! tests/it/depth.rs and review_probes2.rs without overflowing the test
//! harness's 2 MiB stack in a debug build (an overflow aborts the binary
//! with no `FAILED` line; project/gotchas.md).

use std::path::Path;

use ldh_check::core_lang::debug::{desugar_diagnostics, desugared, resolved, shared_cst_origins};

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
#[ignore = "pre-release: about 1.3 s alone; a scan of the whole corpus; core_resolve_oracle and no_two_core_nodes keep it warm"]
fn prerelease_the_desugarer_runs_over_every_corpus_program() {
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

#[test]
fn no_two_core_nodes_share_a_cst_origin_in_the_corpus() {
    // Review rv42 m4: a second node from one CST node would write its
    // side-table entry twice; a copy must be hidden.
    let mut shared = Vec::new();
    for dir in [
        "fixtures/programs",
        "fixtures/parse/s4",
        "fixtures/parse/design",
        "fixtures/parse/checker",
    ] {
        for (name, src) in sources_in(dir) {
            let parses = [ldh_syntax::check(&name, &src)];
            for s in shared_cst_origins(&parses) {
                shared.push(format!("{name}: {s}"));
            }
        }
    }
    assert!(shared.is_empty(), "{}", shared.join("\n"));
}

#[test]
fn a_constant_and_its_copies_share_no_origin() {
    let src = "let K = -2\nlet F = -1.5\nlet S = 60 * 4\nvar y: i8 = 0\nvar m: i8[4]\nvar p: fx = 0.0\nproc f() {\n  y = K\n  m[1] += K\n  m[-K] += 1\n  p = F\n  p += F\n  y = S\n}\n";
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty());
    assert_eq!(shared_cst_origins(&parses), Vec::<String>::new());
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

/// The desugarer, the printer and the resolver over `src`, which parses.
fn desugar_print_resolve(src: &str) -> String {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    resolved(&parses);
    desugared(&parses).0
}

#[test]
#[ignore = "pre-release: about 3 s alone; a 20,000-link scale probe; the deepest_accepted shapes and depth.rs keep depth warm"]
fn prerelease_a_chain_write_through_twenty_thousand_links_desugars() {
    // Review rv42 B1: today's checker takes 20000 links; one nested `if`
    // per link overflowed at 4000.
    let src = format!(
        "actor B 8x8 {{\n  m: B? = none\n  hp: u8 = 0\n  loop {{ yield }}\n}}\nvar b: B? = none\nproc f() {{\n  b{}?.hp = 1\n}}\n",
        "?.m".repeat(20000)
    );
    desugar_print_resolve(&src);
}

#[test]
fn a_compound_write_to_a_place_of_sixty_thousand_segments_desugars() {
    // Review rv42 B2: today's checker takes 60000 segments; one nested
    // Field per segment of the place's read overflowed at 20000. The read
    // counts its segments against the depth limit, as a written read does.
    let src = format!(
        "var b: u8 = 0\nproc f() {{\n  b{}.hp += 1\n}}\n",
        ".m".repeat(60000)
    );
    assert!(desugar_print_resolve(&src).contains("<too deep>"));
    let src = format!(
        "actor B 8x8 {{\n  m: B? = none\n  hp: u8 = 0\n  loop {{ yield }}\n}}\nvar b: B? = none\nproc f() {{\n  b{}?.hp = 1\n}}\n",
        ".m".repeat(60000)
    );
    assert!(desugar_print_resolve(&src).contains("<too deep>"));
}

#[test]
#[ignore = "pre-release: about 0.7 s alone; a depth probe; depth.rs keeps the limit warm"]
fn prerelease_the_deepest_accepted_right_nested_shapes_desugar() {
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
