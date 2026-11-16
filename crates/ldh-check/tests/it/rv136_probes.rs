//! Review rv136's probes: the template rules' walk through `inout`
//! parameters (shown_params.rs), and W-PARTS-SHARED's pool counting
//! (parts_shared.rs).

use ldh_diag::Severity;

use super::rv101_probes::diags_files;

const BASE: &str = "scene S {\n  level: u8 = 1\n  loop { yield }\n}\nstart S\n";

/// Each error as `CODE: message`.
fn errors(decls: &str) -> Vec<String> {
    diags_files(&[("t.ldh", &format!("{BASE}{decls}"))])
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect()
}

/// Every diagnostic of `src` alone, as `CODE: message`.
fn all(src: &str) -> Vec<String> {
    diags_files(&[("t.ldh", src)])
        .iter()
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect()
}

fn shared(src: &str) -> Vec<String> {
    all(src)
        .into_iter()
        .filter(|d| d.starts_with("W-PARTS-SHARED"))
        .collect()
}

/// `put` writes its text parameter into the global passed to its `inout`
/// parameter at a top-level initializer; `sh` shows its parameter.
const GLOBAL_PUT: &str = "var G: text = \"\"\nfn put(inout o: text, s: text) -> u8 {\n  o = s\n  return 1\n}\nfn sh(t: text) -> text {\n  return \"{t}\"\n}\n";

/// F1: `A`'s initializer stores the template `"<{later}>"` into `G`
/// through `put`'s `inout` parameter, and `B`'s initializer shows `G`
/// through `sh`, reading `later` before it starts; power-on stops (the
/// interpreter probe rv136_probes::rv136_f1_*). The walk took `G` to hold
/// only its own initializer's template (global_writes.rs now follows the
/// write).
#[test]
fn rv136_f1_a_template_stored_into_a_global_through_an_inout_then_shown_reads_a_later_var() {
    let e = errors(&format!(
        "{GLOBAL_PUT}var A: u8 = put(&G, \"<{{later}}>\")\nvar B: text = sh(G)\nvar later: u8 = 3\n"
    ));
    assert!(
        e.iter().any(|m| m.starts_with("D-VAR-NOT-STARTED")),
        "{e:?}"
    );
}

/// F1, D-SCENE-NOT-CURRENT: the same with a scene field in the hole.
#[test]
fn rv136_f1_a_template_stored_into_a_global_through_an_inout_names_a_scene_field() {
    let e = errors(&format!(
        "{GLOBAL_PUT}var A: u8 = put(&G, \"<{{S.level}}>\")\nvar B: text = sh(G)\n"
    ));
    assert!(
        e.iter().any(|m| m.starts_with("D-SCENE-NOT-CURRENT")),
        "{e:?}"
    );
}

/// F1's control: with `later` started before `B`, the program is clean.
#[test]
fn rv136_f1_control_later_started_before_the_show_is_clean() {
    assert_eq!(
        errors(&format!(
            "{GLOBAL_PUT}var A: u8 = put(&G, \"<{{later}}>\")\nvar later: u8 = 3\nvar B: text = sh(G)\n"
        )),
        Vec::<String>::new()
    );
}

const PAIR: &str = "sprite lead 32x32 (rest) part hat (bare, wide)
actor A 32x32 sprite lead { }
pool band: A[2]
";

/// Not a finding: 04 Revision 141 documents this over-count ("a `proc`
/// passed a pool it only reads"). A pool passed to a proc that never
/// spawns into it counts as filled (parts_shared.rs ▸ Facts::pools).
#[test]
#[ignore = "documented over-count (04 Revision 141), not a finding: rv136"]
fn rv136_a_pool_passed_to_a_proc_that_only_reads_it_is_counted_by_design() {
    let src = format!(
        "{PAIR}proc count(p: pool A) -> u8 {{\n  var n: u8 = 0\n  for a in p {{\n    n += 1\n  }}\n  return n\n}}\nscene Stage {{\n  spawn A(pos: (0, 0))\n  let k: u8 = count(band)\n}}\n"
    );
    assert_eq!(shared(&src), Vec::<String>::new(), "{:?}", all(&src));
}

/// F2: two pools of one kind, each of one, each spawned into: two actors
/// show sprite lead, but parts_shared.rs ▸ check read only
/// `KindSig::pool`, the last pool declared of the kind (symbols/fill.rs
/// overwrites it), so `b1` was never counted. It counts every pool of the
/// kind now, as sprites_cycle.rs does.
#[test]
fn rv136_f2_two_pools_of_one_kind_each_filled_hold_two() {
    let src = "sprite lead 32x32 (rest) part hat (bare, wide)
actor A 32x32 sprite lead { }
pool b1: A[1]
pool b2: A[1]
scene Stage {
  spawn A(pos: (0, 0)) in b1
  spawn A(pos: (0, 0)) in b2
}
";
    assert_eq!(shared(src).len(), 1, "{:?}", all(src));
}

/// F2: one pool of four filled, another of the kind declared after it and
/// never filled: the filled pool alone holds two, but only the last
/// pool's slots were read, and none since nothing spawns into it.
#[test]
fn rv136_f2_a_filled_pool_declared_before_another_of_its_kind_counts() {
    let src = "sprite lead 32x32 (rest) part hat (bare, wide)
actor A 32x32 sprite lead { }
pool b1: A[4]
pool b2: A[1]
scene Stage {
  spawn A(pos: (0, 0)) in b1 else { return }
}
";
    assert_eq!(shared(src).len(), 1, "{:?}", all(src));
}

/// F2's control: the same pool of four declared alone warns.
#[test]
fn rv136_f2_control_a_lone_pool_of_four_filled_warns() {
    let src = "sprite lead 32x32 (rest) part hat (bare, wide)
actor A 32x32 sprite lead { }
pool b1: A[4]
scene Stage {
  spawn A(pos: (0, 0)) in b1 else { return }
}
";
    assert_eq!(shared(src).len(), 1, "{:?}", all(src));
}

/// F2's control against counting every pool of the kind whether or not
/// the scene fills it: the pool of four is never spawned into, the pool
/// of one is, so the scene holds one actor showing lead.
#[test]
fn rv136_f2_control_an_unfilled_pool_of_the_kind_does_not_count() {
    let src = "sprite lead 32x32 (rest) part hat (bare, wide)
actor A 32x32 sprite lead { }
pool b1: A[4]
pool b2: A[1]
scene Stage {
  spawn A(pos: (0, 0)) in b2 else { return }
}
";
    assert_eq!(shared(src), Vec::<String>::new(), "{:?}", all(src));
}

/// A pool filled through a chain of procs passing it on counts once.
#[test]
fn rv136_a_pool_passed_through_two_procs_counts() {
    let src = format!(
        "{PAIR}proc fill(into: pool A) {{\n  spawn A(pos: (0, 0)) in into else {{ return }}\n}}\nproc fill2(p: pool A) {{\n  fill(p)\n}}\nscene Stage {{\n  fill2(band)\n}}\n"
    );
    assert_eq!(shared(&src).len(), 1, "{:?}", all(&src));
}

/// A pool filled by a task the scene awaits counts.
#[test]
fn rv136_a_pool_a_task_fills_counts() {
    let src = format!(
        "{PAIR}task fill() {{\n  spawn A(pos: (0, 0)) in band else {{ return }}\n  yield\n}}\nscene Stage {{\n  await fill()\n}}\n"
    );
    assert_eq!(shared(&src).len(), 1, "{:?}", all(&src));
}

/// A pool filled by an actor's body the scene spawns counts.
#[test]
fn rv136_a_pool_an_actors_body_fills_counts() {
    let src = "sprite lead 32x32 (rest) part hat (bare, wide)
sprite other 8x8 (rest)
actor A 32x32 sprite lead { }
actor M 8x8 sprite other {
  spawn A(pos: (0, 0)) in band else { return }
}
pool band: A[2]
scene Stage {
  spawn M(pos: (0, 0))
}
";
    assert_eq!(shared(src).len(), 1, "{:?}", all(src));
}

/// The milliseconds `ldh_check::check` takes over `decls`.
fn millis(decls: &str) -> u128 {
    let parses = [ldh_syntax::check("t.ldh", &format!("{BASE}{decls}"))];
    let start = std::time::Instant::now();
    let _ = ldh_check::check(&parses);
    start.elapsed().as_millis()
}

/// A chain of `n` `fn`s each passing its text parameter on through an
/// `inout` parameter, and a `fn` showing what the chain wrote.
fn inout_chain(n: usize) -> String {
    let mut s = String::from("fn put0(inout o: text, s: text) {\n  o = s\n}\n");
    for i in 1..n {
        s.push_str(&format!(
            "fn put{i}(inout o: text, s: text) {{\n  put{}(&o, s)\n}}\n",
            i - 1
        ));
    }
    s.push_str(&format!(
        "fn g(s: text) -> text {{\n  var out: text = \"\"\n  put{}(&out, s)\n  return \"{{out}}\"\n}}\nvar W: text = g(\"<{{later}}>\")\nvar later: u8 = 3\n",
        n - 1
    ));
    s
}

/// One `fn` with `n` locals, each filled through `put`'s `inout` from the
/// one before, the last shown.
fn many_inout_sites(n: usize) -> String {
    let mut s = String::from(
        "fn put(inout o: text, s: text) {\n  o = s\n}\nfn g(s: text) -> text {\n  var v0: text = s\n",
    );
    for i in 1..n {
        s.push_str(&format!(
            "  var v{i}: text = \"\"\n  put(&v{i}, v{})\n",
            i - 1
        ));
    }
    s.push_str(&format!(
        "  return \"{{v{}}}\"\n}}\nvar W: text = g(\"<{{later}}>\")\nvar later: u8 = 3\n",
        n - 1
    ));
    s
}

/// A chain of `n` `fn`s each filling a local through the next link's
/// `inout` and copying it into its own, declared from the head down.
fn inout_chain_declared_backwards(n: usize) -> String {
    let mut s = format!(
        "fn g(s: text) -> text {{\n  var out: text = \"\"\n  put{}(&out, s)\n  return \"{{out}}\"\n}}\nvar W: text = g(\"<{{later}}>\")\nvar later: u8 = 3\n",
        n - 1
    );
    for i in (1..n).rev() {
        s.push_str(&format!(
            "fn put{i}(inout o: text, s: text) {{\n  var t: text = \"\"\n  put{}(&t, s)\n  o = t\n}}\n",
            i - 1
        ));
    }
    s.push_str("fn put0(inout o: text, s: text) {\n  o = s\n}\n");
    s
}

/// Deep input through shown_params.rs: blocks nested `n` deep around an
/// `inout` call, and a call nested `n` deep in a top-level initializer,
/// each passing a template a `fn` shows. Neither overflows the stack, and
/// both still reach `later`.
#[test]
fn rv136_deeply_nested_inout_calls_stay_within_the_stack() {
    let n = 150;
    let mut body = String::new();
    for _ in 0..n {
        body.push_str("if true {\n");
    }
    body.push_str("put(&out, s)\n");
    for _ in 0..n {
        body.push_str("}\n");
    }
    let src = format!(
        "fn put(inout o: text, s: text) {{\n  o = s\n}}\nfn g(s: text) -> text {{\nvar out: text = \"\"\n{body}return \"{{out}}\"\n}}\nfn id(s: text) -> text {{\n  return s\n}}\nvar W: text = g({}\"<{{later}}>\"{})\nvar later: u8 = 3\n",
        "id(".repeat(n),
        ")".repeat(n)
    );
    let e = errors(&src);
    assert!(
        e.iter().any(|m| m.starts_with("D-VAR-NOT-STARTED")),
        "{e:?}"
    );
}

type Shape = (&'static str, fn(usize) -> String, usize);

/// Exploration: times of each shape at `n` and `4n`.
#[test]
#[ignore = "exploration: rv136"]
fn rv136_explore_times() {
    let shapes: [Shape; 3] = [
        ("inout chain", inout_chain, 300),
        (
            "inout chain declared backwards",
            inout_chain_declared_backwards,
            300,
        ),
        ("many inout sites in one fn", many_inout_sites, 300),
    ];
    for (name, make, n) in shapes {
        let e = errors(&make(20));
        assert!(
            e.iter().any(|m| m.starts_with("D-VAR-NOT-STARTED")),
            "{name}: {e:?}"
        );
        let a = millis(&make(n));
        let b = millis(&make(4 * n));
        println!("{name}: {n} -> {a} ms, {} -> {b} ms", 4 * n);
    }
}
