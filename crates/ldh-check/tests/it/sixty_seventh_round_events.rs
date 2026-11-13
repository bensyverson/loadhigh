//! Rulings ▸ Sixty-seventh round in the event payload inference: a payload
//! is typed once, by the `emit`s that read no binder and then along the
//! relays, and every relay is checked after (round 1, leaf `omQZhc`;
//! rv49 to rv54's probes are the oracle); an `emit` inside a `match` on a
//! scrutinee of no type is still seen (leaf `K0cXUh`); and a handler that
//! binds the values of an event no `emit` names is D-ANNOTATION-NEEDED at
//! the event's name (round 5, decision `1K8r5s`), in both checkers.

use super::core_elab_stmts::{DECLS, probe};

/// Today's checker's error diagnostics, by code, span text and message.
fn old_diags(src: &str) -> Vec<String> {
    let src = format!("{DECLS}{src}\n");
    let p = ldh_syntax::check("t.ldh", &src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let text = src.clone();
    ldh_check::check(&[p])
        .diagnostics
        .iter()
        .filter(|d| d.code.name().starts_with("D-"))
        .map(|d| {
            let at = &text[d.primary.start..d.primary.end];
            format!("{} [{at}] {}", d.code.name(), d.message)
        })
        .collect()
}

// ---- round 5: a handler of an event no emit names ---------------------------

const UNNAMED: &str = "scene S {\n  on Z(z) { w = z }\n  loop { yield }\n}";
const UNNAMED_SAYS: &str =
    "the type of Z is not known here: no emit names Z, so nothing types its values";

#[test]
fn a_handler_of_an_event_no_emit_names_needs_an_annotation() {
    let p = probe(UNNAMED);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert_eq!(
        p.diags,
        [format!(
            "D-ANNOTATION-NEEDED [Z] {UNNAMED_SAYS} | emit Z with a typed value, or delete the handler"
        )],
    );
}

#[test]
fn todays_checker_refuses_a_handler_of_an_event_no_emit_names() {
    assert_eq!(
        old_diags(UNNAMED),
        [format!("D-ANNOTATION-NEEDED [Z] {UNNAMED_SAYS}")],
    );
}

/// Each such handler is refused at its own trigger; one of an event some
/// `emit` names, a handler binding nothing, and `on press a` are not.
#[test]
fn only_handlers_binding_an_unnamed_events_values_are_refused() {
    let src = "scene S {\n  on Z(z) { w = z }\n  on Y { w = 1 }\n  on press a { w = 2 }\n  on E(e) { w = e }\n  emit E(w)\n  loop { yield }\n}\nactor K 8x8 {\n  on Z(q) { w = q }\n  loop { yield }\n}";
    let old = old_diags(src);
    assert_eq!(old.len(), 2, "{old:?}");
    assert!(
        old.iter().all(|d| d.starts_with("D-ANNOTATION-NEEDED [Z]")),
        "{old:?}"
    );
    let p = probe(src);
    let annotations: Vec<&String> = p
        .diags
        .iter()
        .filter(|d| d.starts_with("D-ANNOTATION-NEEDED"))
        .collect();
    assert_eq!(annotations.len(), 2, "{:?}", p.diags);
    assert!(
        annotations
            .iter()
            .all(|d| d.starts_with("D-ANNOTATION-NEEDED [Z]")),
        "{:?}",
        p.diags
    );
}

// ---- leaf K0cXUh: an emit inside a match on a scrutinee of no type -----------

/// A's only `emit` is refused (an unknown name), so A's binder reads
/// Unknown, unreported; the `emit B(w)` inside the `match` on it reads no
/// binder and types B as `u16`, so `x = b` (a `u8` `x`) is D-NARROWING. The
/// match ran no arm, so B was untyped and the narrowing silent.
#[test]
fn an_emit_inside_a_match_on_an_untyped_binder_types_its_event() {
    let src = "scene S {\n  on A(a) {\n    yield\n    match a {\n      _ => {\n        emit B(w)\n      }\n    }\n  }\n  on B(b) { x = b }\n  emit A(nope)\n  loop { yield }\n}";
    let p = probe(src);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert!(
        p.diags.iter().any(|d| d.starts_with("D-NARROWING [x = b]")),
        "{:?}",
        p.diags
    );
}

/// A refused value inside such a `match`'s arm is still reported: the arms
/// are judged with the pattern's binders Unknown.
#[test]
fn a_match_on_an_untyped_value_still_judges_its_arms() {
    let src = "proc p() {\n  match nope {\n    _ => {\n      x = w\n    }\n  }\n}";
    let p = probe(src);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert!(
        p.diags.iter().any(|d| d.starts_with("D-NARROWING [x = w]")),
        "{:?}",
        p.diags
    );
}

// ---- round 1: typed once, then checked ---------------------------------------

/// A literal constrains nothing (04:30): `emit A(1)` waits while a typed
/// value can still reach A, and the relay of C's `u16` types it, so A is
/// `u16` and every `emit` is clean.
#[test]
fn a_typed_value_along_a_relay_comes_before_a_literal() {
    let src = "actor R1 8x8 {\n  on C(y) { emit A(y) }\n  loop { yield }\n}\nactor H 8x8 {\n  on A(a) { x = a }\n  loop { yield }\n}\nproc p() {\n  emit A(1)\n  emit C(w)\n}";
    let p = probe(src);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert_eq!(p.diags.len(), 1, "{:?}", p.diags);
    assert!(
        p.diags[0].starts_with("D-NARROWING [x = a]"),
        "{:?}",
        p.diags
    );
}

/// A relay never widens what an `emit` reading no binder gave: `emit A(x)`
/// types A `u8` at once, and the relay `emit A(y)` of C's `u16` is the
/// D-EMIT-MISMATCH, at the relay, naming `emit A(x)`.
#[test]
fn a_relay_is_checked_against_the_type_an_outside_emit_gave() {
    let src = "actor R1 8x8 {\n  on C(y) { emit A(y) }\n  loop { yield }\n}\nproc p() {\n  emit A(x)\n  emit C(w)\n}";
    let p = probe(src);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert_eq!(p.diags.len(), 1, "{:?}", p.diags);
    assert!(
        p.diags[0]
            .starts_with("D-EMIT-MISMATCH [y] emit A passes u16 as value 1, and the emit at :"),
        "{:?}",
        p.diags
    );
}

/// The relays type breadth first: B is reached from A (`u8`) in one step
/// and from C (`u16`) in two, so it takes A's type (`x = b` is clean) and
/// the longer path's relay is the mismatch, whatever order the items stand
/// in.
#[test]
fn a_position_takes_the_type_of_the_relay_that_reaches_it_first() {
    let items = [
        "actor R1 8x8 {\n  on A(a) { emit B(a) }\n  loop { yield }\n}\n",
        "actor R2 8x8 {\n  on C(c) { emit D(c) }\n  loop { yield }\n}\n",
        "actor R3 8x8 {\n  on D(d) { emit B(d) }\n  loop { yield }\n}\n",
        "actor H 8x8 {\n  on B(b) { x = b }\n  loop { yield }\n}\n",
        "proc p() {\n  emit A(x)\n  emit C(w)\n}\n",
    ];
    let mut answers = Vec::new();
    for order in [[0, 1, 2, 3, 4], [4, 3, 2, 1, 0], [2, 4, 0, 3, 1]] {
        let src: String = order.iter().map(|&i| items[i]).collect();
        let p = probe(&src);
        assert!(p.defects.is_empty(), "{:?}", p.defects);
        let codes: Vec<String> = p
            .diags
            .iter()
            .map(|d| d.split(" emit at").next().unwrap_or("").to_owned())
            .collect();
        answers.push(codes);
    }
    assert!(answers.iter().all(|a| *a == answers[0]), "{answers:?}");
    assert_eq!(answers[0].len(), 1, "{answers:?}");
    assert!(
        answers[0][0].starts_with("D-EMIT-MISMATCH [d] emit B passes u16 as value 1, and the"),
        "{answers:?}"
    );
}
