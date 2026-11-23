//! Review rv262's findings F1 and F3 on 0f3faa89 (the canvas's front end),
//! fixed on leaf `DKeEg0`.
//!
//! F3: a top-level `let` is
//! evaluated at compile time, so a built-in that reads run-time state in
//! its initializer is D-LET-NOT-CONSTANT, as it is through a `fn`: a
//! canvas's pixels (`ink_at`, `extent`), the save slots (`has_save`,
//! `restore`), the background map (`tile_at`, `props_at`). The built-in's
//! reads are the effect facts' (effects/facts.rs ▸ builtin_reads), so the
//! two paths cannot drift.
//!
//! F1: D-CANVAS-SIZE solves each callable's canvases once, not once per
//! scene that reaches it (canvas_size.rs; its unit test counts the walks).

use ldh_diag::Severity;

fn errors(src: &str) -> Vec<(&'static str, String)> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| (d.code.name(), d.message.clone()))
        .collect()
}

fn codes(src: &str) -> Vec<&'static str> {
    errors(src).into_iter().map(|(c, _)| c).collect()
}

const GAME: &str = "game G { target: dmg, edition: 1, sram: 8192 }\ncanvas pad 16x16\ntiles ts (empty, wall)\nmap level cell 8 legend { '.': empty, '#': wall } \"\"\"\n#.\n\"\"\"\n";

/// `decls` after the game, then a scene that reads `k`.
fn program(decls: &str) -> String {
    format!("{GAME}{decls}scene Main {{\n  let q = k\n  loop {{ yield }}\n}}\nstart Main\n")
}

/// Each built-in that reads run-time state, with its result's type.
const READS: [(&str, &str); 6] = [
    ("u8", "ink_at(pad, 0, 0)"),
    ("u8", "extent(pad, 0, 0, 1)"),
    ("bool", "has_save(0)"),
    ("bool", "restore(0)"),
    ("ts.Tile", "tile_at(level, 0, 0)"),
    ("TileProps", "props_at(level, 0, 0)"),
];

#[test]
fn rv262_f3_a_let_that_reads_a_canvas_directly_is_not_constant() {
    let through_fn = program("fn r() -> u8 { return ink_at(pad, 0, 0) }\nlet k: u8 = r()\n");
    assert_eq!(codes(&through_fn), ["D-LET-NOT-CONSTANT"]);
    for init in ["ink_at(pad, 0, 0)", "extent(pad, 0, 0, 1)"] {
        let src = program(&format!("let k: u8 = {init}\n"));
        assert_eq!(codes(&src), ["D-LET-NOT-CONSTANT"], "{src}");
    }
}

/// Each run-time built-in, written in the `let` itself, is refused with
/// the message it has through a `fn`.
#[test]
fn each_run_time_builtin_in_a_let_is_refused_as_through_a_fn() {
    for (ty, init) in READS {
        let direct = program(&format!("let k: {ty} = {init}\n"));
        let via = program(&format!(
            "fn r() -> {ty} {{ return {init} }}\nlet k: {ty} = r()\n"
        ));
        let got = errors(&direct);
        let lets: Vec<_> = got
            .iter()
            .filter(|(c, _)| *c == "D-LET-NOT-CONSTANT")
            .collect();
        assert_eq!(lets.len(), 1, "{direct}\n{got:#?}");
        let through: Vec<_> = errors(&via)
            .into_iter()
            .filter(|(c, _)| *c == "D-LET-NOT-CONSTANT")
            .collect();
        assert_eq!(through.len(), 1, "{via}");
        let state = |m: &str| {
            let after = m.split("cannot read ").nth(1).unwrap_or("");
            after.split(" (").next().unwrap_or("").to_owned()
        };
        assert_eq!(state(&lets[0].1), state(&through[0].1), "{direct}");
    }
}

/// A record field's default a `let`'s construction leaves out is
/// evaluated with it (question 558 (b)).
#[test]
fn a_left_out_field_default_that_reads_a_canvas_is_not_constant() {
    let src = program("record R { v: u8 = ink_at(pad, 0, 0) }\nlet r: R = R()\nlet k: u8 = r.v\n");
    assert_eq!(codes(&src), ["D-LET-NOT-CONSTANT"], "{src}");
}

/// A parameter's default a `let`'s call leaves out is evaluated with it
/// (not part of the `fn`'s own effect facts, review rv130 F2).
#[test]
fn a_left_out_default_that_reads_the_save_slots_is_not_constant() {
    let src =
        program("fn f(ok: bool = has_save(0)) -> bool {\n  return ok\n}\nlet k: bool = f()\n");
    assert_eq!(codes(&src), ["D-LET-NOT-CONSTANT"], "{src}");
}

/// What still checks clean: a canvas's declared sides, a handle, and the
/// run-time built-ins read at run time.
#[test]
fn constant_canvas_reads_and_run_time_reads_stay_clean() {
    for decls in [
        "let k: u8 = pad.width\n",
        "let h: canvas = pad\nlet k: u8 = h.height\n",
        "fn r(c: canvas) -> u8 { return ink_at(c, 0, 0) }\nvar k: u8 = 0\n",
    ] {
        let src = program(decls);
        assert_eq!(codes(&src), Vec::<&str>::new(), "{src}");
    }
    let run_time = format!(
        "{GAME}scene Main {{\n  let a = ink_at(pad, 0, 0)\n  let b = has_save(0)\n  let c = tile_at(level, 0, 0)\n  loop {{ yield }}\n}}\nstart Main\n"
    );
    assert_eq!(codes(&run_time), Vec::<&str>::new(), "{run_time}");
}

/// The D-CANVAS-SIZE reports alone.
fn sizes(src: &str) -> Vec<String> {
    errors(src)
        .into_iter()
        .filter(|(c, _)| *c == "D-CANVAS-SIZE")
        .map(|(_, m)| m)
        .collect()
}

/// F1's fix solves shared code once for every scene: a scene still names
/// a canvas through shared code, a cycle of calls and a left-out
/// parameter default, and a scene that reaches none of them does not.
#[test]
fn a_scene_names_a_canvas_through_shared_code_cycles_and_defaults() {
    let head = "canvas big 248x248\nproc ping(n: u8) {\n  if n > 0 { pong(n - 1) }\n}\nproc pong(n: u8) {\n  fill(big, 1)\n  if n > 0 { ping(n - 1) }\n}\nfn wide(c: canvas = big) -> u8 {\n  return c.width\n}\nproc shared() {\n  ping(2)\n}\n";
    let src = format!(
        "{head}scene A {{\n  shared()\n  goto B\n}}\nscene B {{\n  let w = wide()\n  goto C\n}}\nscene C {{\n  shared()\n  goto D\n}}\nscene D {{\n  let w = wide(big)\n  loop {{ yield }}\n}}\nscene E {{\n  loop {{ yield }}\n}}\nstart A\n"
    );
    let left =
        |s: &str| format!("canvas big needs 961 tiles; scene {s} has 256 background tiles left");
    assert_eq!(
        sizes(&src),
        [left("A"), left("B"), left("C"), left("D")],
        "{src}"
    );
}

fn time(src: &str) -> std::time::Duration {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    (0..3)
        .map(|_| {
            let t = std::time::Instant::now();
            let _ = ldh_check::check(&parses);
            t.elapsed()
        })
        .min()
        .expect("three runs")
}

/// `n` scenes, each calling one proc of `n` statements; with `canvas`, a
/// canvas no scene names.
fn scenes(n: usize, canvas: bool) -> String {
    let mut s = String::from("game G { target: dmg, edition: 1 }\n");
    if canvas {
        s.push_str("canvas pad 16x16\n");
    }
    s.push_str("var g: u8 = 0\nproc shared() {\n");
    for i in 0..n {
        s.push_str(&format!("  g += {}\n", i % 7));
    }
    s.push_str("}\n");
    for i in 0..n {
        s.push_str(&format!(
            "scene S{i} {{\n  shared()\n  loop {{ yield }}\n}}\n"
        ));
    }
    s.push_str("start S0\n");
    s
}

/// F1: canvas_size.rs walked a shared callable once per scene, so one
/// canvas made the check O(scenes x shared code): at 3,200 scenes on
/// 0f3faa89 (debug) it took the CLI's check from 0.57 s to 2.42 s.
#[test]
#[ignore = "pre-release: a timing bound (rv262 F1)"]
fn prerelease_timing_rv262_f1_a_canvas_costs_little_beside_many_scenes() {
    let n = 2400;
    let (without, with) = (time(&scenes(n, false)), time(&scenes(n, true)));
    eprintln!("{n} scenes: without a canvas {without:?}, with {with:?}");
    assert!(
        with.as_secs_f64() <= without.as_secs_f64() * 1.5,
        "{without:?} then {with:?}"
    );
}
