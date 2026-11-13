//! An event's binders take the types its `emit`s give them however the value
//! reaches the `emit` (04 ▸ Events): through another event's binder,
//! re-emitted through several handlers, around a cycle of handlers, from
//! another file. A binder's type and the type D-EMIT-MISMATCH names for the
//! same value are the same type, and the mismatch is reported once, at the
//! later emit (review rv16 F1).
//!
//! A cycle of relays here waits (`yield`) before one of its `emit`s, which
//! keeps it legal: D-EVENT-CYCLE refuses a cycle of `emit`s an entry
//! block reaches before any wait (leaf `1RMWGH`).

use ldh_diag::Diagnostic;

use super::shadow::until_cut_over;

fn checked_files(srcs: &[&str]) -> Vec<Diagnostic> {
    let parses: Vec<_> = srcs
        .iter()
        .enumerate()
        .map(|(i, src)| {
            let parse = ldh_syntax::check(&format!("f{i}.ldh"), src);
            assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
            parse
        })
        .collect();
    ldh_check::check(&parses).diagnostics
}

/// Each diagnostic as `CODE: message :file:line`.
fn all_files(srcs: &[&str]) -> Vec<String> {
    checked_files(srcs)
        .iter()
        .map(|d| {
            format!(
                "{}: {} :{}:{}",
                d.code.name(),
                d.message,
                d.primary.file,
                d.primary.line
            )
        })
        .collect()
}

fn all(src: &str) -> Vec<String> {
    all_files(&[src])
}

#[test]
fn a_value_re_emitted_through_three_handlers_types_the_last_binder() {
    // The handlers come before the one typed emit, the last link first.
    let src = "actor Z 8x8 {\n  on C(z) {\n    let b: bool = z\n  }\n  yield\n}\nscene S {\n  on B(y) {\n    emit C(y)\n  }\n  yield\n}\nactor X 8x8 {\n  on A(x) {\n    emit B(x)\n  }\n  yield\n}\nvar w: u16 = 0\nproc a() {\n  emit A(w)\n}\n";
    let got = all(src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("D-TYPE-MISMATCH: expected bool in local b, found u16 (z)"),
        "{got:#?}"
    );
}

#[test]
fn a_cycle_of_handlers_with_one_typed_emit_types_every_binder() {
    let src = "actor X 8x8 {\n  on A(x) {\n    yield\n    emit B(x)\n  }\n  yield\n}\nscene S {\n  on B(y) {\n    emit A(y)\n    let q: bool = y\n  }\n  yield\n}\nvar w: u16 = 0\nproc c() {\n  emit A(w)\n}\n";
    let got = all(src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("D-TYPE-MISMATCH: expected bool in local q, found u16 (y)"),
        "{got:#?}"
    );
}

#[test]
fn an_event_that_re_emits_itself_keeps_its_type() {
    // The binder is a u16, named by the one mismatch, and the re-emit
    // agrees with the typed emit (review rv17: green with no binder typed).
    let src = "var w: u16 = 0\nscene S {\n  on A(x) {\n    yield\n    emit A(x)\n    let n: bool = x\n  }\n  yield\n}\nproc c() {\n  emit A(w)\n}\n";
    let got = all(src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("D-TYPE-MISMATCH: expected bool in local n, found u16 (x)"),
        "{got:#?}"
    );
}

#[test]
fn a_cycle_with_two_typed_emits_that_disagree_is_one_mismatch_the_binders_agree_with() {
    // A's typed emit (u8) types B through X's handler; B's own typed emit,
    // a Dir, comes later in the walk and is refused, naming u8, which is
    // what both binders are.
    let src = "var p: u8 = 0\nvar d: Dir = .up\nactor X 8x8 {\n  on A(x) {\n    yield\n    emit B(x)\n    let k: u8 = x\n  }\n  yield\n}\nscene S {\n  on B(y) {\n    emit A(y)\n    let j: u8 = y\n  }\n  yield\n}\nproc a() {\n  emit A(p)\n}\nproc b() {\n  emit B(d)\n}\n";
    let got = all(src);
    // Rulings ▸ Sixty-seventh round 1: each outside `emit` types its event
    // (A `u8`, B `Dir`), both relays are refused at themselves, and `y` is
    // the `Dir` B is.
    if super::shadow::CORE_TYPING {
        assert_eq!(
            got,
            [
                "D-EMIT-MISMATCH: emit B passes u8 as value 1, and the emit at :22 passes Dir :f0.ldh:6",
                "D-EMIT-MISMATCH: emit A passes Dir as value 1, and the emit at :19 passes u8 :f0.ldh:13",
                "D-TYPE-MISMATCH: expected u8 in local j, found Dir (y) :f0.ldh:14",
            ]
        );
        return;
    }
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("D-EMIT-MISMATCH: emit B passes Dir"),
        "{got:#?}"
    );
    assert!(got[0].contains("passes u8"), "{got:#?}");
    assert!(got[0].ends_with(":f0.ldh:22"), "{got:#?}");
}

#[test]
fn a_binder_is_typed_by_emits_in_other_files() {
    let handler = "scene S {\n  on B(y) {\n    let b: bool = y\n  }\n  yield\n}\n";
    let relay = "actor X 8x8 {\n  on A(x) {\n    emit B(x)\n  }\n  yield\n}\nvar w: u16 = 0\nproc a() {\n  emit A(w)\n}\n";
    let got = all_files(&[handler, relay]);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("D-TYPE-MISMATCH: expected bool in local b, found u16 (y)"),
        "{got:#?}"
    );
    assert!(got[0].ends_with(":f0.ldh:3"), "{got:#?}");
}

#[test]
fn a_mismatch_across_files_names_the_type_the_binder_has() {
    // In the walk's order the relayed Mood (file 0) comes first, so B
    // passes Mood; the Dir in file 1 is the later emit.
    let first = "enum Mood { calm, angry }\nvar m: Mood = .calm\nactor X 8x8 {\n  on A(x) {\n    emit B(x)\n  }\n  yield\n}\nscene S {\n  on B(y) {\n    let mm: Mood = y\n  }\n  yield\n}\n";
    let second = "proc c2() {\n  emit B(Dir.up)\n}\nproc a() {\n  emit A(m)\n}\n";
    let got = all_files(&[first, second]);
    // Rulings ▸ Sixty-seventh round 1: `emit B(Dir.up)` types B, the relay
    // of A's `Mood` is refused at itself, and `y` is the `Dir` B is.
    if super::shadow::CORE_TYPING {
        assert_eq!(
            got,
            [
                "D-EMIT-MISMATCH: emit B passes Mood as value 1, and the emit at :2 passes Dir :f0.ldh:5",
                "D-TYPE-MISMATCH: expected Mood in local mm, found Dir (y) :f0.ldh:11",
            ]
        );
        return;
    }
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("D-EMIT-MISMATCH: emit B passes Dir"),
        "{got:#?}"
    );
    assert!(got[0].contains("passes Mood"), "{got:#?}");
    assert!(got[0].ends_with(":f1.ldh:2"), "{got:#?}");
}

#[test]
fn an_event_never_emitted_with_a_typed_value_leaves_its_binders_unknown() {
    // `K`, emitted with a typed value through the same relay, is typed
    // and its mismatch reported; `N` and `M`, emitted only with a literal,
    // stay Unknown and draw nothing in today's checker (review rv17: green
    // with no binder typed, before `K` was added). Under the elaborator a
    // literal-only payload is typed, `u8` here (rulings ▸ Fifty-fourth
    // round 7; part 12 ▸ Inference that stays), so `let b: bool = u` is
    // refused too; today's checker keeps it Unknown until the cut-over.
    let src = "var w: u16 = 0\nscene S {\n  on N(v) {\n    emit M(v)\n  }\n  on M(u) {\n    let b: bool = u\n    let c: u8 = u\n  }\n  on J(j) {\n    emit K(j)\n  }\n  on K(k) {\n    let d: bool = k\n  }\n  yield\n}\nproc a() {\n  emit N(3)\n  emit J(w)\n}\n";
    let got = all(src);
    let k = "D-TYPE-MISMATCH: expected bool in local d, found u16 (k)";
    let u = "D-TYPE-MISMATCH: expected bool in local b, found u8 (u)";
    let want = until_cut_over(vec![k], vec![u, k]);
    assert_eq!(got.len(), want.len(), "{got:#?}");
    for (g, w) in got.iter().zip(want) {
        assert!(g.starts_with(w), "{got:#?}");
    }
}

// ---- cost --------------------------------------------------------------------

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

#[track_caller]
fn grows_at_most(small: &str, large: &str, factor: f64) {
    // The best of three: load from other tests only adds time (as
    // tests/review_probes3.rs does).
    let best = |src: &str| (0..3).map(|_| time(src)).min().expect("three runs");
    let (a, b) = (best(small), best(large));
    let a = a.max(std::time::Duration::from_millis(2));
    eprintln!("small {a:?} large {b:?}");
    assert!(
        b.as_secs_f64() <= a.as_secs_f64() * factor,
        "{a:?} then {b:?}"
    );
}

/// A chain of `n` events, each relayed by its own actor, the last link
/// first and the one typed emit at the end: every binder waits on the one
/// before it.
fn chain_of_actors(n: usize) -> String {
    let mut s = String::from("var w: u16 = 0\n");
    for i in (0..n).rev() {
        s.push_str(&format!(
            "actor X{i} 8x8 {{\n  on E{i}(x) {{\n    emit E{}(x)\n  }}\n  yield\n}}\n",
            i + 1
        ));
    }
    s.push_str("proc a() {\n  emit E0(w)\n}\n");
    s
}

/// The same chain in one scene's handlers.
fn chain_in_one_scene(n: usize) -> String {
    let mut s = String::from("var w: u16 = 0\nscene S {\n");
    for i in (0..n).rev() {
        s.push_str(&format!("  on E{i}(x) {{\n    emit E{}(x)\n  }}\n", i + 1));
    }
    s.push_str("  yield\n}\nproc a() {\n  emit E0(w)\n}\n");
    s
}

#[test]
fn a_long_chain_types_its_last_binder() {
    let mut src = chain_in_one_scene(300);
    src.push_str("actor Z 8x8 {\n  on E300(z) {\n    let b: bool = z\n  }\n  yield\n}\n");
    let got = all(&src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].contains("found u16 (z)"), "{got:#?}");
}

#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_a_chain_of_relaying_actors_is_linear() {
    grows_at_most(&chain_of_actors(500), &chain_of_actors(2000), 8.0);
}

/// [`chain_in_one_scene`] closed into a cycle, no `emit` outside it: every
/// event is D-ANNOTATION-NEEDED (rulings ▸ Sixty-fifth round 2); with
/// `emit E0(nope)`, refused for its own reason, none is, each leaving the
/// set in turn (infer_events_untyped.rs's worklist).
fn cycle_in_one_scene(n: usize, refused_head: bool) -> String {
    let mut s = String::from("var w: u16 = 0\nscene S {\n");
    for i in (0..n).rev() {
        s.push_str(&format!(
            "  on E{i}(x) {{\n    emit E{}(x)\n  }}\n",
            (i + 1) % n
        ));
    }
    s.push_str("  yield\n}\n");
    if refused_head {
        s.push_str("proc a() {\n  emit E0(nope)\n}\n");
    }
    s
}

#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_rv65_a_long_relay_cycle_needing_annotations_is_linear() {
    grows_at_most(
        &cycle_in_one_scene(500, false),
        &cycle_in_one_scene(2000, false),
        8.0,
    );
    grows_at_most(
        &cycle_in_one_scene(500, true),
        &cycle_in_one_scene(2000, true),
        8.0,
    );
}

#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_a_chain_of_relaying_handlers_in_one_scene_is_linear() {
    grows_at_most(&chain_in_one_scene(500), &chain_in_one_scene(2000), 8.0);
}
