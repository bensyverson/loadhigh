//! Probes from the independent review rv17 of `10f4324`: event binder
//! types to a fixed point (event_types.rs), `admit` (events.rs), holes in
//! a top-level `let` (const_let.rs) and the shared literal ranges
//! (write.rs). Each asserts the behavior the design states; the ignored
//! ones are red today, each with its reason.

use ldh_diag::Diagnostic;

use super::shadow::until_cut_over;

fn checked(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses).diagnostics
}

/// Each diagnostic as `CODE: message :line`.
fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| format!("{}: {} :{}", d.code.name(), d.message, d.primary.line))
        .collect()
}

fn of(src: &str, code: &str) -> Vec<Diagnostic> {
    checked(src)
        .into_iter()
        .filter(|d| d.code.name() == code)
        .collect()
}

// ---- the fixed point's give-up ---------------------------------------------

/// A cycle whose binder types have no fixed point. `B`'s second value is
/// `u16` while `A`'s binder is `u8` (the relayed `emit B(x, w)` agrees at
/// value 1 and types value 2 from `w`), and `u8` otherwise (that emit is
/// refused at value 1, so value 2 is typed by the last emit, `p`); `A`'s
/// binder is `B`'s second. So the pre-pass flips forever and spends its
/// budget (event_types.rs:86-90), and then clears every event's types.
const NO_FIXED_POINT: &str = "var p: u8 = 0\nvar w: u16 = 0\nproc e1() {\n  emit B(p, 0)\n}\nactor X 8x8 {\n  on A(x) {\n    emit B(x, w)\n  }\n  yield\n}\nproc e3() {\n  emit B(p, p)\n}\nscene S {\n  on B(a, y) {\n    emit A(y)\n  }\n  yield\n}\n";

/// The unrelated event `C`, emitted only with a `u16`, loses its type with
/// the rest: `let b: bool = c` is D-TYPE-MISMATCH alone (the control) and
/// silent beside the cycle. 04 ▸ Events types `C`'s binder from `C`'s
/// emits; nothing in the cycle touches them.
#[test]
fn a_cycle_with_no_fixed_point_does_not_untype_an_unrelated_event() {
    let unrelated = "scene T {\n  on C(c) {\n    let b: bool = c\n  }\n  yield\n}\nproc e4() {\n  emit C(w)\n}\n";
    let control = format!("var w: u16 = 0\n{unrelated}");
    assert_eq!(
        of(&control, "D-TYPE-MISMATCH").len(),
        1,
        "{:#?}",
        all(&control)
    );
    let src = format!("{NO_FIXED_POINT}{unrelated}");
    let got = all(&src);
    assert!(
        got.iter().any(|d| d.starts_with("D-TYPE-MISMATCH")),
        "{got:#?}"
    );
}

/// The same cycle with `e3`'s second value a binder (`z`, of an event
/// emitted only with a `u8`) in place of `p`. Every assignment of types
/// leaves `B`'s second value both `u16` (`w`) and `u8` (`z`), so the
/// program is illegal whatever the binders are; but once the budget is
/// spent every binder is Unknown, the walk sees `B(u8, 0)`, `B(?, u16)`,
/// `B(u8, ?)`, which agree, and the program checks clean.
#[test]
fn emits_that_disagree_around_a_cycle_with_no_fixed_point_are_reported() {
    let src = "var p: u8 = 0\nvar w: u16 = 0\nproc e1() {\n  emit B(p, 0)\n}\nactor X 8x8 {\n  on A(x) {\n    emit B(x, w)\n  }\n  yield\n}\nactor Y 8x8 {\n  on D(z) {\n    emit B(p, z)\n  }\n  yield\n}\nscene S {\n  on B(a, y) {\n    emit A(y)\n  }\n  yield\n}\nproc e4() {\n  emit D(p)\n}\n";
    let got = all(src);
    assert!(!got.is_empty(), "an illegal program checked clean");
    assert!(
        got.iter().any(|d| d.starts_with("D-EMIT-MISMATCH")),
        "{got:#?}"
    );
}

/// A legal program can spend the budget too: an event with nine values,
/// each typed by its own relay, changes nine times, and each change
/// re-types all of its `k` handlers that emit (9k against a budget of
/// 8(k + 10)). Every binder is then Unknown and `let q: bool = z`, `z` a
/// `u16` by 04 ▸ Events, goes silent. With eight values or fewer a legal
/// program cannot reach the budget (each value changes once, from
/// Unknown), so this needs nine.
#[test]
fn a_legal_event_of_nine_values_keeps_its_binders_typed() {
    // The control: with 10 handlers (9k = 99 against 8(k + 10) = 160)
    // the binder is typed; with 200 (1,809 against 1,680) it is not.
    for k in [10, 200] {
        let got = all(&nine_values(k));
        assert_eq!(got.len(), 1, "k = {k}: {got:#?}");
        assert!(got[0].starts_with("D-TYPE-MISMATCH"), "{got:#?}");
    }
}

fn nine_values(k: usize) -> String {
    let names = "a1, a2, a3, a4, a5, a6, a7, a8, a9";
    let mut s = String::from("var w: u16 = 0\nscene S {\n");
    for _ in 0..k {
        s.push_str(&format!("  on Big({names}) {{\n    emit Z(a1)\n  }}\n"));
    }
    s.push_str("  yield\n}\n");
    for j in 0..9 {
        let vals: Vec<&str> = (0..9).map(|i| if i == j { "x" } else { "0" }).collect();
        s.push_str(&format!(
            "actor P{j} 8x8 {{\n  on P{j}(x) {{\n    emit Big({})\n  }}\n  yield\n}}\n",
            vals.join(", ")
        ));
    }
    s.push_str("proc seed() {\n");
    for j in 0..9 {
        s.push_str(&format!("  emit P{j}(w)\n"));
    }
    s.push_str("}\nscene T {\n  on Z(z) {\n    let q: bool = z\n  }\n  yield\n}\n");
    s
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

/// `n` handlers in one scene, each on its own typed event, each emitting
/// one shared event `E`. Each handler is re-typed once, and each re-type
/// replays every `emit E` of the program (event_types.rs:99-100, `merged`)
/// and splices `E`'s list (`record`), so the pre-pass is quadratic in `n`.
fn fan_in(n: usize) -> String {
    let mut s = String::from("var w: u16 = 0\nscene S {\n");
    for i in 0..n {
        s.push_str(&format!("  on A{i}(x) {{\n    emit E(x)\n  }}\n"));
    }
    s.push_str("  yield\n}\nproc a() {\n");
    for i in 0..n {
        s.push_str(&format!("  emit A{i}(w)\n"));
    }
    s.push_str("}\n");
    s
}

/// 1,000 against 8,000 handlers: linear is 8 times, and the control (the
/// same handlers with `let y = x` for the emit) measures about that; the
/// fan-in measured 9.3 times from 1,000 to 4,000 alone (debug build, M1).
#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_many_handlers_emitting_one_event_are_linear() {
    let (a, b) = (time(&fan_in(1000)), time(&fan_in(8000)));
    eprintln!("1000: {a:?}  8000: {b:?}");
    assert!(
        b.as_secs_f64() <= a.as_secs_f64() * 16.0,
        "{a:?} then {b:?}"
    );
}

/// The control for the above: the same handlers without an emit are linear.
#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_many_handlers_without_an_emit_are_linear() {
    let control = |n| fan_in(n).replace("emit E(x)", "let y = x");
    let (a, b) = (time(&control(1000)), time(&control(8000)));
    eprintln!("1000: {a:?}  8000: {b:?}");
    assert!(
        b.as_secs_f64() <= a.as_secs_f64() * 16.0,
        "{a:?} then {b:?}"
    );
}

/// An event that re-emits itself from its own handler, many times over,
/// and a long cycle of handlers: both settle quickly. Each handler waits
/// first, which keeps the cycles legal (D-EVENT-CYCLE counts only the
/// `emit`s before a wait; leaf `1RMWGH`).
#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_self_emitting_events_and_long_cycles_settle() {
    let mut s = String::from("var w: u16 = 0\nscene S {\n");
    for i in 0..500 {
        s.push_str(&format!(
            "  on E{i}(x) {{\n    yield\n    emit E{i}(x)\n    emit E{}(x)\n  }}\n",
            (i + 1) % 500
        ));
    }
    s.push_str(
        "  on E250(z) {\n    let b: bool = z\n  }\n  yield\n}\nproc a() {\n  emit E0(w)\n}\n",
    );
    let t = std::time::Instant::now();
    let got = all(&s);
    eprintln!("{:?}", t.elapsed());
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].contains("found u16 (z)"), "{got:#?}");
}

// ---- admit: green coverage ---------------------------------------------------

#[test]
fn literals_are_held_to_fx_px_and_int_ranges_at_their_edges() {
    let cases: &[(&str, &str, usize)] = &[
        ("fx = 0.5", "127.996", 0),
        ("fx = 0.5", "128.0", 1),
        ("fx = 0.5", "-128", 0),
        ("fx = 0.5", "-129", 1),
        ("fx = 0.5", "-128.0", 0),
        ("fx = 0.5", "127", 0),
        ("fx = 0.5", "128", 1),
        ("px = 0", "32767", 0),
        ("px = 0", "32768", 1),
        ("px = 0", "-32768", 0),
        ("px = 0", "-32768.5", 1),
        ("u8 = 0", "255", 0),
        ("u8 = 0", "256", 1),
        ("u8 = 0", "-1", 1),
        ("u8 = 0", "0.5", 1),
        ("i8 = 0", "-128", 0),
        ("i8 = 0", "-129", 1),
        ("u16 = 0", "99999999999999999999.5", 1),
    ];
    for &(decl, lit, want) in cases {
        for (first, second) in [("v", lit), (lit, "v")] {
            let src =
                format!("var v: {decl}\nproc a() {{\n  emit E({first})\n  emit E({second})\n}}\n");
            let got = of(&src, "D-EMIT-MISMATCH");
            assert_eq!(got.len(), want, "{decl} / {lit}: {:#?}", all(&src));
            if want == 1 {
                assert_eq!(got[0].primary.line, 4, "{:#?}", all(&src));
            }
        }
    }
}

#[test]
fn a_count_mismatch_and_a_type_mismatch_are_each_reported_once() {
    let src = "var p: u8 = 0\nvar w: u16 = 0\nproc a() {\n  emit E(p, p)\n  emit E(p)\n  emit E(w, p)\n  emit E(p, p)\n}\nscene S {\n  on E(a, b) {\n    let k: u8 = a\n    let j: u8 = b\n  }\n  yield\n}\n";
    let got = all(src);
    assert_eq!(got.len(), 2, "{got:#?}");
    assert!(
        got[0].contains("passes 1 value") && got[0].ends_with(":5"),
        "{got:#?}"
    );
    assert!(
        got[1].contains("passes u16") && got[1].ends_with(":6"),
        "{got:#?}"
    );
}

/// The relay is typed through a field and through `self.field` in a
/// handler typed again alone (items.rs `owner_handler`), as in the walk.
#[test]
fn a_relaying_handler_reads_its_owners_fields_when_typed_again() {
    for field in ["hp", "self.hp"] {
        let src = format!(
            "var w: u16 = 0\nactor X 8x8 {{\n  hp: u8 = 1\n  on A(x) {{\n    emit B(x, {field})\n  }}\n  yield\n}}\nproc a() {{\n  emit A(w)\n  emit B(w, w)\n}}\nscene S {{\n  on B(p, q) {{\n    let k: u8 = q\n  }}\n  yield\n}}\n"
        );
        let got = all(&src);
        assert_eq!(got.len(), 1, "{got:#?}");
        assert!(
            got[0].starts_with("D-EMIT-MISMATCH: emit B passes u16 as value 2"),
            "{got:#?}"
        );
    }
}

/// A diamond: one typed emit reaches `D` through two relays; legal.
#[test]
fn a_diamond_of_relays_is_legal() {
    let src = "var w: u16 = 0\nactor L 8x8 {\n  on S(x) {\n    emit L1(x)\n  }\n  on L1(x) {\n    emit D(x)\n  }\n  yield\n}\nactor R 8x8 {\n  on S(x) {\n    emit R1(x)\n  }\n  on R1(x) {\n    emit D(x)\n  }\n  yield\n}\nscene T {\n  on D(d) {\n    let k: u16 = d\n  }\n  yield\n}\nproc a() {\n  emit S(w)\n}\n";
    assert_eq!(all(src), Vec::<String>::new());
}

/// Determinism: the same program, checked many times, gives the same
/// diagnostics (the pre-pass iterates HashMaps).
#[test]
fn the_cycle_probes_are_deterministic() {
    let first = all(NO_FIXED_POINT);
    for _ in 0..20 {
        assert_eq!(all(NO_FIXED_POINT), first);
    }
}

/// 04 ▸ Events: "Two typed values agree only when their types are the
/// same: a `u8` and a `u16` disagree". A `u8[3]` and a `u16[3]` are not
/// the same type, nor an `fx[2]` and a `px[2]`, yet events.rs `same`
/// (line 349) compares numbers exactly only at the top level and sends an
/// array to `mismatch`, where a number is never a mismatch for a number.
#[test]
fn arrays_of_different_number_types_disagree() {
    let pairs = [
        ("var a: u8[3] = [1, 2, 3]", "var b: u16[3] = [1, 2, 3]"),
        ("var a: fx[2] = [0.5, 0.5]", "var b: px[2] = [0, 0]"),
    ];
    for (da, db) in pairs {
        // The control: each value emitted twice is clean.
        let src = format!(
            "{da}\n{db}\nproc p() {{\n  emit E(a)\n  emit E(a)\n  emit F(b)\n  emit F(b)\n}}\n"
        );
        assert_eq!(all(&src), Vec::<String>::new());
    }
    for (da, db) in pairs {
        for (x, y) in [("a", "b"), ("b", "a")] {
            let src = format!("{da}\n{db}\nproc p() {{\n  emit E({x})\n  emit E({y})\n}}\n");
            let got = of(&src, "D-EMIT-MISMATCH");
            assert_eq!(got.len(), 1, "{da} / {db}: {:#?}", all(&src));
        }
    }
}

/// A top-level `let` passed to an `emit`: whatever type the checker gives
/// it, the binder and the emit comparison give the same one (the pre-pass
/// does not walk the `let`'s item, so this would split if the walk typed it
/// from state it gathers item by item). An untyped `let K = 300` stays
/// Unknown in both, which is the checker's existing limit for an inferred
/// top-level `let`, not this commit's.
#[test]
fn a_top_level_let_in_an_emit_has_one_type_in_both_passes() {
    for (decl, binder) in [
        ("let K: u16 = 5", "u16"),
        ("let K: Mood = .calm", "Mood"),
        // `K` is a `u16`, or a `Mood`, by its value (03 ▸ Inference;
        // rulings ▸ Fifty-sixth round 2); today's checker gives each `u8`
        // until the cut-over.
        ("let K = w0", until_cut_over("u8", "u16")),
        ("let K = Mood.calm", until_cut_over("u8", "Mood")),
    ] {
        let src = format!(
            "enum Mood {{ calm, angry }}\nlet w0: u16 = 1\n{decl}\nvar p: u8 = 0\nproc a() {{\n  emit E(K)\n  emit E(p)\n}}\nscene S {{\n  on E(e) {{\n    let z: bool = e\n  }}\n  yield\n}}\n"
        );
        let got = all(&src);
        let want = format!("found {binder} (e)");
        assert!(got.iter().any(|d| d.contains(&want)), "{decl}: {got:#?}");
        if binder != "u8" {
            assert!(
                got.iter().any(|d| d.contains(&format!("passes {binder}"))),
                "{got:#?}"
            );
        }
    }
}

/// Two typed emits around a cycle that disagree have two fixed points (all
/// `u8`, or all `u16`); which one the pre-pass reaches depends on which
/// handler it types first, so swapping the two relaying items moves the
/// one D-EMIT-MISMATCH from `emit B(w)` to `emit A(p)`. The design says
/// "the fixed point" without saying which, so this probe only asserts one
/// mismatch either way (design question for the report).
/// X's handler waits before its relay, so the cycle is legal (D-EVENT-CYCLE
/// counts only the `emit`s before a wait; leaf `1RMWGH`).
#[test]
fn two_fixed_points_give_one_mismatch_in_either_item_order() {
    let x = "actor X 8x8 {\n  on A(x) {\n    yield\n    emit B(x)\n  }\n  yield\n}\n";
    let s = "scene S {\n  on B(y) {\n    emit A(y)\n  }\n  yield\n}\n";
    let tail = "proc a() {\n  emit A(p)\n}\nproc b() {\n  emit B(w)\n}\n";
    let head = "var p: u8 = 0\nvar w: u16 = 0\n";
    for (first, second) in [(x, s), (s, x)] {
        let src = format!("{head}{first}{second}{tail}");
        let got = all(&src);
        eprintln!("{got:#?}");
        // Rulings ▸ Sixty-seventh round 1: each outside `emit` types its
        // event, so there is one typing, and each relay is refused at
        // itself, in either item order.
        assert_eq!(got.len(), until_cut_over(1, 2), "{got:#?}");
        assert!(
            got.iter().all(|d| d.starts_with("D-EMIT-MISMATCH")),
            "{got:#?}"
        );
    }
}

// ---- holes in a top-level `let` ----------------------------------------------

/// 08 ▸ D-PROC-IN-EXPRESSION ▸ Revision 42: a qualified proc call in a hole
/// (`m.f()`) is refused, and it is in a body; Revision 45 then says the
/// top-level `let` case is "a bare-name call only", so this is a stated
/// limit, not a slip: const_let.rs:117-124 takes only a `NameRef` callee.
#[test]
fn a_qualified_proc_in_a_hole_of_a_top_level_let_is_refused() {
    // `sequencer.load` has no result: D-NO-RESULT, and not
    // D-PROC-IN-EXPRESSION as well (rulings ▸ Forty-seventh round 1; this
    // expected D-PROC-IN-EXPRESSION before), in a body and at top level.
    let body = "use std.sequencer\nproc q() {\n  text \"a {sequencer.load(1)}\" at (0, 0)\n}\n";
    assert_eq!(
        all(body),
        ["D-NO-RESULT: sequencer.load(1) has no result, so it is no value :3"]
    );
    let top = "use std.sequencer\nlet T: text = \"a {sequencer.load(1)}\"\n";
    assert_eq!(
        all(top),
        ["D-NO-RESULT: sequencer.load(1) has no result, so it is no value :2"]
    );
}

/// A top-level `var`'s template with a proc in a hole: a body would refuse
/// it (Revision 24) and a top-level `let` does now (Revision 45), but a
/// `var`'s initializer is neither, and it is silent.
#[test]
fn a_proc_in_a_hole_of_a_top_level_var_is_refused() {
    let src = "var T: text = \"{rand(0, 3)}\"\n";
    assert_eq!(of(src, "D-PROC-IN-EXPRESSION").len(), 1, "{:#?}", all(src));
}

#[test]
fn holes_in_a_top_level_let_are_judged_as_built() {
    // An imported proc by its bare name, a proc inside a fn's argument, two
    // holes: each call is reported once, and nothing else.
    // `load` has no result: D-NO-RESULT as well (Forty-sixth round 9).
    // A call with no result is that alone, not D-PROC-IN-EXPRESSION as well
    // (rulings ▸ Forty-seventh round 1; this expected both before).
    let src = "use std.sequencer { load }\nlet T: text = \"a {load(1)}\"\n";
    assert_eq!(
        all(src),
        ["D-NO-RESULT: load(1) has no result, so it is no value :2"],
    );
    let src =
        "fn f(x: u8) -> u8 {\n  return x\n}\nlet T: text = \"{f(rand(0, 3))} {rand(0, 3)}\"\n";
    let got = all(src);
    assert_eq!(got.len(), 2, "{got:#?}");
    assert!(
        got.iter().all(|d| d.starts_with("D-PROC-IN-EXPRESSION")),
        "{got:#?}"
    );
    // Run-time state in a hole is read where the template is shown.
    let src = "var n: u8 = 0\nlet T: text = \"{n} {held.a} {ticks}\"\n";
    assert_eq!(all(src), Vec::<String>::new());
    // Outside the hole it is still refused, once.
    let src = "var n: u8 = 0\nlet T: u8 = n + 1\nlet U: text = \"{n}\"\n";
    let got = all(src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].starts_with("D-LET-NOT-CONSTANT"), "{got:#?}");
}

/// Thousands of top-level lets with holes are linear.
#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_many_top_level_lets_with_holes_are_linear() {
    let mk = |n: usize| {
        let mut s = String::from("var n: u8 = 0\n");
        for i in 0..n {
            s.push_str(&format!("let T{i}: text = \"hp {{n}} {{rand(0, 3)}}\"\n"));
        }
        s
    };
    let (a, b) = (time(&mk(1000)), time(&mk(8000)));
    eprintln!("1000: {a:?}  8000: {b:?}");
    assert!(
        b.as_secs_f64() <= a.as_secs_f64() * 16.0,
        "{a:?} then {b:?}"
    );
}
