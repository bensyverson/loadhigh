//! Leaf qxjUwv's tests beside review rv51's probes: relay detection that
//! follows a value through locals, `if`s and patterns
//! (core_lang/elab/infer_event_flow.rs), the worklist's backstop that joins
//! a rotating cycle of relays it does not count as plain, and a binder
//! poisoned through a destructuring `let`. Rulings ▸ Sixty-seventh round 1
//! replaced the backstop; the tests whose verdict it changed say so.

use super::core_elab_stmts::probe;

/// rv50's four-event cycle E1 → E3 → E0 → E4 → E1, each relay's handler
/// body `body` (with `{to}` for the event it emits), fed by `emit E1(a)`,
/// `emit E4(b)`, `emit E0(c)`.
fn cycle(body: &str, a: &str, b: &str, c: &str) -> String {
    let relay = |owner: &str, on: &str, to: &str| {
        let body = body.replace("{to}", to);
        format!(
            "actor {owner} 8x8 {{\n  on {on}(v) {{\n    yield\n    {body}\n  }}\n  loop {{ yield }}\n}}\n"
        )
    };
    format!(
        "{}{}{}{}proc p0() {{\n  emit E1({a})\n}}\nproc p1() {{\n  emit E4({b})\n}}\nproc p2() {{\n  emit E0({c})\n}}",
        relay("R4", "E4", "E1"),
        relay("R2", "E1", "E3"),
        relay("R5", "E0", "E4"),
        relay("R3", "E3", "E0"),
    )
}

/// Relays that keep their binder's type but that the scan does not count
/// as plain: a call of a built-in that gives its operand's type, an `if`
/// with a literal arm, a `var` written with the binder and a literal.
const NOT_PLAIN: [&str; 3] = [
    "emit {to}(min(v, v))",
    "emit {to}(if ok { v } else { 0 })",
    "var t = v\n    t = 0\n    emit {to}(t)",
];

/// Fed by literals of two sizes, such a cycle rotated its types to the cap
/// and was reported as a relay building from its own binder (rv50 F5's
/// fault, through a form rv50's fix did not read); the backstop joins it
/// into one class, which takes `u16` from its literals, clean.
///
/// Rewritten (rulings ▸ Sixty-seventh round 1): no typed value reaches the
/// cycle, so each literal types its own event (E1, E4 `u16`, E0 `u8`) and
/// the relays into E4 and E0 are refused at themselves, the same in each
/// spelling; nothing rotates.
#[test]
fn a_literal_fed_cycle_of_relays_that_are_not_plain_settles() {
    for body in NOT_PLAIN {
        let p = probe(&cycle(body, "300", "300", "1"));
        assert!(
            p.defects.is_empty()
                && p.diags.len() == 2
                && p.diags[0].contains(" emit E4 passes u8 as value 1")
                && p.diags[1].contains(" emit E0 passes u16 as value 1")
                && p.diags.iter().all(|d| d.starts_with("D-EMIT-MISMATCH")),
            "{body}: {:?} {:?}",
            p.diags,
            p.defects
        );
    }
}

/// Fed by two typed values, it is one D-EMIT-MISMATCH, no self-building
/// relay.
#[test]
fn a_typed_fed_cycle_of_relays_that_are_not_plain_is_an_emit_mismatch() {
    for body in NOT_PLAIN {
        let p = probe(&cycle(body, "w", "w", "x"));
        assert!(
            p.defects.is_empty()
                && !p.diags.iter().any(|d| d.contains("from its own binder"))
                && p.diags.iter().any(|d| d.starts_with("D-EMIT-MISMATCH")),
            "{body}: {:?} {:?}",
            p.diags,
            p.defects
        );
    }
}

const TWO_BUILDING: &str = "scene S {\n  on A(a) {\n    yield\n    emit B([a, a])\n  }\n  on B(b) {\n    yield\n    emit A([b, b])\n  }\n  loop { yield }\n}\n";
const FEED_A: &str = "proc p() {\n  emit A(x)\n}\n";

/// Two relays that each build a value from their binder, around one
/// cycle, before the outside `emit`. Rewritten (rulings ▸ Sixty-seventh
/// round 1): `emit A(x)` types A `u8`, B takes `u8[2]` along the first
/// relay, and the second relay's `u8[2][2]` is refused at itself; no lap,
/// no depth the cap stopped at.
#[test]
fn a_cycle_of_two_building_relays_needs_an_annotation() {
    let p = probe(&format!("{TWO_BUILDING}{FEED_A}"));
    assert!(
        p.defects.is_empty()
            && p.diags.len() == 1
            && p.diags[0].starts_with("D-TYPE-MISMATCH [[b, b]] expected u8 in value 1 of emit A")
            && !p.diags.iter().any(|d| d.contains("[2][2][2]")),
        "{:?} {:?}",
        p.diags,
        p.defects
    );
}

/// The same with the outside `emit` first (leaf K0cXUh): source order
/// picked the code. Rewritten (rulings ▸ Sixty-seventh round 1): one
/// answer in either order, the second relay's array refused at itself.
#[test]
fn a_cycle_of_two_building_relays_in_either_order() {
    let first = probe(&format!("{FEED_A}{TWO_BUILDING}"));
    let after = probe(&format!("{TWO_BUILDING}{FEED_A}"));
    let cut = |d: &[String]| -> Vec<String> {
        d.iter()
            .map(|d| d.split(" | ").next().unwrap_or("").to_owned())
            .collect()
    };
    assert!(
        first.defects.is_empty()
            && first.diags.len() == 1
            && first.diags[0].starts_with("D-TYPE-MISMATCH [[b, b]]")
            && cut(&first.diags) == cut(&after.diags),
        "{:?} {:?}\n{:?}",
        first.diags,
        first.defects,
        after.diags
    );
}

/// A cycle that builds a value one way and takes it apart the other has a
/// fixed point (`A` is `u8`, `B` is `u8[2]`): clean, never a self-building
/// relay.
#[test]
fn a_cycle_that_builds_and_takes_apart_types() {
    let src = "scene S {\n  on A(a) {\n    yield\n    let t = [a, a]\n    emit B(t)\n  }\n  on B(b) {\n    yield\n    let u = b[0]\n    emit A(u)\n  }\n  loop { yield }\n}\nproc p() {\n  emit A(x)\n}";
    let p = probe(src);
    assert!(
        p.diags.is_empty() && p.defects.is_empty(),
        "{:?} {:?}",
        p.diags,
        p.defects
    );
}

/// A relay through a `var` written twice with the binder, through a
/// destructuring `let`, and through a `let` of a parenthesized `if`, is
/// plain: a self-relay through any of them, with no other `emit`, is the
/// relay cycle's D-ANNOTATION-NEEDED, no defect.
#[test]
fn a_self_relay_through_each_form_needs_an_annotation() {
    for body in [
        "var t = a\n    t = a + 0\n    emit A(t)",
        "let (t, u) = (a, 1)\n    emit A(t)",
        "let t = (if ok { (a) } else { a })\n    emit A(t)",
    ] {
        let src = format!(
            "scene S {{\n  on A(a) {{\n    yield\n    {body}\n  }}\n  loop {{ yield }}\n}}"
        );
        let p = probe(&src);
        assert!(
            p.defects.is_empty()
                && p.diags.len() == 1
                && p.diags[0].starts_with("D-ANNOTATION-NEEDED [A]")
                && p.diags[0].contains("relay cycle"),
            "{body}: {:?} {:?}",
            p.diags,
            p.defects
        );
    }
}

/// A binder read only inside a form the scan does not pass through (a
/// `for` over it, an array rule's bound) still makes the `emit` a relay of
/// the handler's event: with that event untyped, the relayed event is
/// D-ANNOTATION-NEEDED too, never silently untyped, and the loop's binder
/// reads Unknown, no checker defect. (A `match` on such a binder is left
/// out: the elaborator does not run its arms, so their `emit`s are never
/// seen.)
#[test]
fn a_binder_read_through_a_pattern_is_a_relay() {
    for body in [
        "for t in a {\n      emit B(t)\n    }",
        "emit B([for i in 0..a: 1])",
    ] {
        let src = format!(
            "scene S {{\n  on A(a) {{\n    yield\n    emit A(a)\n    {body}\n  }}\n  loop {{ yield }}\n}}"
        );
        let p = probe(&src);
        assert!(
            p.defects.is_empty()
                && p.diags
                    .iter()
                    .any(|d| d.starts_with("D-ANNOTATION-NEEDED [A]"))
                && p.diags
                    .iter()
                    .any(|d| d.starts_with("D-ANNOTATION-NEEDED [B]")),
            "{body}: {:?} {:?}",
            p.diags,
            p.defects
        );
    }
}

/// One handler passing its binder down a chain of n locals, `var`s
/// declared first and assigned last to first, so each write's reading
/// rises only after the one below it: the scan's worklist evaluates each
/// write again only when a local it reads rises, so the chain costs about
/// what the same chain fed from a global does.
#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_rv51_a_long_chain_of_locals_stays_linear() {
    let program = |n: usize, source: &str| {
        let mut s = String::from("scene S {\n  on A(a) {\n    yield\n");
        for i in 0..n {
            s.push_str(&format!("    var t{i} = w\n"));
        }
        for i in 0..n - 1 {
            s.push_str(&format!("    t{i} = t{}\n", i + 1));
        }
        s.push_str(&format!("    t{} = {source}\n    emit B(t0)\n  }}\n  loop {{ yield }}\n}}\nproc p() {{\n  emit A(w)\n}}\n", n - 1));
        s
    };
    let time = |s: String| {
        let t = std::time::Instant::now();
        let p = probe(&s);
        assert!(p.defects.is_empty(), "{:?}", p.defects);
        t.elapsed().as_secs_f64()
    };
    let n = 3000;
    let base = time(program(n, "w"));
    let chain = time(program(n, "a"));
    eprintln!("n={n}: from a global {base:.3}s, from the binder {chain:.3}s");
    assert!(chain < base * 4.0, "global {base:.3}s, binder {chain:.3}s");
}

/// A binder of an untyped event destructured into locals: the locals read
/// Unknown after the event's one diagnostic, no checker defect (review
/// rv51 F5's family).
#[test]
fn an_untyped_binder_destructured_is_no_defect() {
    let src = "scene S {\n  on A(a) {\n    yield\n    emit A(a)\n    let (t, u) = (a, 1)\n    w = t\n  }\n  loop { yield }\n}";
    let p = probe(src);
    assert!(
        p.defects.is_empty() && p.diags.len() == 1,
        "{:?} {:?}",
        p.diags,
        p.defects
    );
}
