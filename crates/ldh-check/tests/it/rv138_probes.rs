//! Review rv138's checker probes of commit 7da6d0b9 (global_writes.rs,
//! left-out text defaults, W-PARTS-SHARED's pools).

use ldh_diag::Severity;

use super::rv101_probes::diags_files;

const BASE: &str = "scene S {\n  level: u8 = 1\n  loop { yield }\n}\nstart S\n";

/// Each error's code and message.
fn errors(decls: &str) -> Vec<String> {
    diags_files(&[("t.ldh", &format!("{BASE}{decls}"))])
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect()
}

fn millis(decls: &str) -> u128 {
    let parses = [ldh_syntax::check("t.ldh", &format!("{BASE}{decls}"))];
    let start = std::time::Instant::now();
    let _ = ldh_check::check(&parses);
    start.elapsed().as_millis()
}

const G: &str = "var G: text = \"\"\n";
const PUT: &str = "fn put(inout o: text, s: text) -> u8 {\n  o = s\n  return 1\n}\n";
const SH: &str = "fn sh(t: text) -> text {\n  return \"{t}\"\n}\n";
const LATER: &str = "var later: u8 = 3\n";

/// F1 on the checker's side: `G` stores `"<{H}>"`, `A` writes
/// `"<{later}>"` into `H` after it, `B` shows `G` before `later` starts.
/// Power-on stops (ldh-interp rv138_probes); the checker accepts.
#[test]
#[ignore = "backlog: rv138 F1 (rulings ▸ Ninety-seventh round 2)"]
fn rv138_f1_a_stored_holes_var_written_before_the_show_is_read() {
    let e = errors(&format!(
        "var H: text = \"\"\nvar G: text = \"<{{H}}>\"\n{PUT}{SH}var A: u8 = put(&H, \"<{{later}}>\")\nvar B: text = sh(G)\n{LATER}"
    ));
    assert!(
        e.iter().any(|m| m.starts_with("D-VAR-NOT-STARTED")),
        "{e:?}"
    );
}

/// F1 through a write: `put` stores `"<{H}>"` into `G`, `A2` writes
/// `"<{later}>"` into `H`, `B` shows `G`.
#[test]
#[ignore = "backlog: rv138 F1 (rulings ▸ Ninety-seventh round 2)"]
fn rv138_f1_a_written_holes_var_written_before_the_show_is_read() {
    let e = errors(&format!(
        "var H: text = \"\"\n{G}{PUT}{SH}var A: u8 = put(&G, \"<{{H}}>\")\nvar A2: u8 = put(&H, \"<{{later}}>\")\nvar B: text = sh(G)\n{LATER}"
    ));
    assert!(
        e.iter().any(|m| m.starts_with("D-VAR-NOT-STARTED")),
        "{e:?}"
    );
}

/// A `fn` with `n` `inout` text parameters, each filled from the next
/// (`a0 = a1` after `a1 = a2`, ...), so each holds every later one's, and
/// one call of it passing `n` globals by place.
fn wide_fills(n: usize) -> String {
    let params: Vec<String> = (0..n).map(|i| format!("inout a{i}: text")).collect();
    let mut s = format!("fn sw({}) -> u8 {{\n", params.join(", "));
    for i in (0..n - 1).rev() {
        s.push_str(&format!("  a{i} = a{}\n", i + 1));
    }
    s.push_str("  return 1\n}\n");
    for i in 0..n {
        s.push_str(&format!("var G{i}: text = \"\"\n"));
    }
    let args: Vec<String> = (0..n).map(|i| format!("&G{i}")).collect();
    s.push_str(&format!("var A: u8 = sw({})\n", args.join(", ")));
    s
}

/// What the one call of [`wide_fills`] adds to the check's time, in ms.
fn call_share(n: usize) -> u128 {
    let with = wide_fills(n);
    let without = with.replace("var A: u8 = sw(", "var A: u8 = 1\n// sw(");
    let (w, wo) = (millis(&with), millis(&without));
    eprintln!("wide fills {n}: with the call {w} ms, without {wo} ms");
    w.saturating_sub(wo)
}

/// F2: global_writes.rs ▸ writes_under scans every fill pair of the
/// callee for each `inout` argument, and every argument for each pair,
/// so one call of a `fn` with `n` `inout` parameters filled from each
/// other costs n³: the call's share grew 28, 139, 816, 5398 ms at n =
/// 100, 200, 400, 800 (debug build, 2026-11-16). The fill pairs are n²
/// already, so quadratic is the floor: from 200 to 800 its share may
/// grow 16 times; allow 24.
#[test]
#[ignore = "pre-release: linearity (rv138 F2)"]
fn prerelease_timing_rv138_f2_one_call_of_a_wide_inout_fn_costs_at_most_quadratic() {
    assert_eq!(errors(&wide_fills(3)), Vec::<String>::new());
    let small = call_share(200).max(20);
    let big = call_share(800);
    assert!(big <= small * 24, "200: {small} ms, 800: {big} ms");
}

/// Each W-PARTS-SHARED's message for whole program `src`, and every
/// diagnostic for the failure message.
fn shared(src: &str) -> (Vec<String>, Vec<String>) {
    let all: Vec<String> = diags_files(&[("t.ldh", src)])
        .iter()
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect();
    let w = all
        .iter()
        .filter(|d| d.starts_with("W-PARTS-SHARED"))
        .cloned()
        .collect();
    (w, all)
}

/// A pool of another kind showing another sprite does not add to lead's
/// count; one pool spawned into twice and passed to a proc counts once;
/// a pool of the kind filled only by another scene does not count here.
#[test]
fn rv138_parts_shared_pools_count_once_per_pool_of_the_kind_this_scene_fills() {
    let other_kind = "sprite lead 32x32 (rest) part hat (bare, wide)
sprite other 32x32 (rest) part hat (bare, wide)
actor A 32x32 sprite lead { }
actor B 32x32 sprite other { }
pool b1: A[1]
pool c1: B[1]
scene Stage {
  spawn A(pos: (0, 0)) in b1
  spawn B(pos: (0, 0)) in c1 else { return }
}
";
    let twice = "sprite lead 32x32 (rest) part hat (bare, wide)
actor A 32x32 sprite lead { }
pool b1: A[1]
proc fill(p: pool A) {
  spawn A(pos: (0, 0)) in p
}
scene Stage {
  spawn A(pos: (0, 0)) in b1
  spawn A(pos: (0, 0)) in b1
  fill(b1)
}
";
    let elsewhere = "sprite lead 32x32 (rest) part hat (bare, wide)
actor A 32x32 sprite lead { }
pool b1: A[1]
pool b2: A[1]
scene Stage {
  spawn A(pos: (0, 0)) in b1
  goto Other
}
scene Other {
  spawn A(pos: (0, 0)) in b2
}
";
    for src in [other_kind, twice, elsewhere] {
        let (w, all) = shared(src);
        assert!(w.is_empty(), "{all:?}\n{src}");
    }
}
