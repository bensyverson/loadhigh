//! Review rv57's probes of c24be1b: the one-pass event payload inference
//! (core_lang/elab/infer_events.rs and its neighbors) and the 1K8r5s
//! refusal of a handler of an event no `emit` names, in both checkers.
//! Each red probe is marked with its finding.

use ldh_check::core_lang::debug::elaborated;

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

#[track_caller]
fn clean_in_both(src: &str) {
    let p = probe(src);
    assert!(
        p.diags.is_empty() && p.defects.is_empty(),
        "elaborator: {:?} {:?}\n{src}",
        p.diags,
        p.defects
    );
    let old = old_diags(src);
    assert!(old.is_empty(), "today's checker: {old:?}\n{src}");
}

// ---- F1: a relay's literals are left out of step 3 ---------------------------

/// 04:30 (Revision 114): "once no typed value can reach a position, one
/// where literals were passed (by any `emit`, relays included) takes the
/// smallest type holding them all". Here B's literals are 7 (outside) and
/// 1, 300 (the relay, whose value does not depend on `a`'s type): B is
/// `u16`. Before the fix the relay's literals were captured only once its
/// handler ran again after A was typed (infer_events.rs ▸ along_relays),
/// and step 3 typed A (5) and B (7) in one batch, so B was `u8` before
/// the relay's 300 was seen, and the relay was refused. Step 1 now reads
/// the relay's value with its binder taken as two types in turn
/// (infer_event_own.rs), and its literals wait for step 3 with the rest.
const RELAY_LITERALS: &str = "scene S {\n  on A(a) {\n    yield\n    emit B(if a > 0 { 1 } else { 300 })\n  }\n  on B(b) {\n    yield\n    w = b\n  }\n  loop { yield }\n}\nproc p() {\n  emit A(5)\n  emit B(7)\n}";

#[test]
fn rv57_a_relays_literals_count_in_step_3() {
    clean_in_both(RELAY_LITERALS);
}

/// With `emit A(x)` (typed in step 1) in place of `emit A(5)`, the relay
/// runs in step 2 before step 3, its literals count, and B is `u16`: the
/// verdict on B hangs on how A happened to be typed.
#[test]
fn rv57_f1_the_same_relay_after_a_typed_emit_is_clean() {
    clean_in_both(&RELAY_LITERALS.replace("emit A(5)", "emit A(x)"));
}

// ---- F2: a cycle fed by one literal emit no longer types as it did -----------

/// 04:30 (Revision 114) says "A relay chain or cycle fed by one `emit`
/// types as it did". In each program the relay out of A gives `u16`
/// whatever `a`'s type (an index by the binder, a typed local written from
/// it, the binder only in a condition), and the cycle's one outside `emit`
/// is a literal. Before the fix step 3 typed A `u8` by that literal before
/// the relay out of A could run, so `emit A(b)` was refused; rulings ▸
/// Sixty-eighth round 2 makes such a relay a step-1 typed value, so B is
/// `u16` first, then A along the relay, as today's checker has it.
fn f2_cycles() -> [String; 3] {
    let cycle = |relay: &str| {
        format!(
            "var arr: u16[4] = [0, 0, 0, 0]\nscene S {{\n  on A(a) {{\n    yield\n{relay}\n  }}\n  on B(b) {{\n    yield\n    emit A(b)\n  }}\n  loop {{ yield }}\n}}\nproc p() {{\n  emit A(1)\n}}"
        )
    };
    [
        cycle("    emit B(arr[a])"),
        cycle("    var t: u16 = 0\n    t = a\n    emit B(t)"),
        cycle("    emit B(if a > 0 { w } else { w })"),
    ]
}

#[test]
fn rv57_a_cycle_fed_by_one_literal_types_as_it_did() {
    for src in f2_cycles() {
        clean_in_both(&src);
    }
}

/// A relay whose value is typed by its binder (`a`, `a + 1`) still waits
/// for step 2: A is `u16` (`w`), so B is `u16` along the relay, before
/// its literal could type it. Taking such a relay's value in step 1 (its
/// binder read as `u8`) would type B `u8` and refuse the relay.
#[test]
fn rv57_f2_a_relay_typed_by_its_binder_waits_for_step_2() {
    for relay in ["    emit B(a)", "    emit B(a + 1)"] {
        let src = format!(
            "scene S {{\n  on A(a) {{\n    yield\n{relay}\n  }}\n  on B(b) {{\n    yield\n    w = b\n  }}\n  loop {{ yield }}\n}}\nproc p() {{\n  emit A(w)\n  emit B(1)\n}}"
        );
        clean_in_both(&src);
    }
}

// ---- F3: a handler binding more values than the event's emits pass -----------

/// `on Z(z)` where every `emit Z` passes no value (or `on Z(y, z)` beside
/// `emit Z(w)`): nothing types `z`, as with 1K8r5s's handler of an event
/// no `emit` names. The elaborator recorded a checker defect ("an event
/// binder with no type") where a diagnostic belongs, and today's checker
/// accepted it with `z` Unknown; both give D-ANNOTATION-NEEDED at `z` now
/// (04:30).
fn f3_programs() -> [&'static str; 3] {
    [
        "scene S {\n  on Z(z) {\n    yield\n    w = z\n  }\n  loop { yield }\n}\nproc p() {\n  emit Z()\n}",
        "scene S {\n  on Z(z) {\n    yield\n    w = z\n  }\n  loop { yield }\n}\nproc p() {\n  emit Z\n}",
        "scene S {\n  on Z(y, z) {\n    yield\n    w = z\n  }\n  loop { yield }\n}\nproc p() {\n  emit Z(w)\n}",
    ]
}

#[test]
fn rv57_a_handler_binding_more_values_than_emitted_is_a_diagnostic() {
    for src in f3_programs() {
        let p = probe(src);
        assert!(p.defects.is_empty(), "{:?}\n{src}", p.defects);
        assert_eq!(p.diags.len(), 1, "{:?}\n{src}", p.diags);
        assert_eq!(old_diags(src).len(), 1, "{:?}\n{src}", old_diags(src));
    }
}

/// Both checkers word it alike, at the binder.
#[test]
fn rv57_f3_the_extra_binder_is_named_at_itself() {
    let src = f3_programs()[2];
    let want = "D-ANNOTATION-NEEDED [z] the type of z is not known here: emit Z passes 1 value, so nothing types it";
    let p = probe(src);
    assert!(p.diags[0].starts_with(want), "{:?}", p.diags);
    assert!(old_diags(src)[0].starts_with(want), "{:?}", old_diags(src));
}

/// A binder that only an `emit` refused for its count passes is that
/// refusal's alone (04:30, Revision 108's rule): one D-EMIT-MISMATCH, no
/// D-ANNOTATION-NEEDED at `z`, in both checkers.
#[test]
fn rv57_f3_a_binder_only_a_refused_emit_passes_is_that_refusals() {
    let src = "scene S {\n  on Z(y, z) {\n    yield\n    w = z\n  }\n  loop { yield }\n}\nproc p() {\n  emit Z(w)\n  emit Z(w, w)\n}";
    let p = probe(src);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert_eq!(p.diags.len(), 1, "{:?}", p.diags);
    assert!(p.diags[0].starts_with("D-EMIT-MISMATCH"), "{:?}", p.diags);
    let old = old_diags(src);
    assert_eq!(old.len(), 1, "{old:?}");
    assert!(old[0].starts_with("D-EMIT-MISMATCH"), "{old:?}");
}

// ---- not a finding: the self-building wording on a condition read ----------

/// `emit A(if a > 0 { [1, 2] } else { [3, 4] })` reads `a` only in its
/// condition. rv57 found it worded as building "from its own binder" with
/// the "restructure" remedy, and no cast helps either: `as u8[2]` makes
/// `a` an array and `a > 0` is refused. Since rulings ▸ Sixty-eighth round
/// 2 the relay's literals are its own (they do not change with `a`'s
/// type), so they type A in step 3, `u8[2]`, as any `emit`'s literals do,
/// and the condition is then refused at `a`.
#[test]
fn rv57_the_self_building_wording_on_a_condition_read_holds() {
    let p = probe(
        "scene S {\n  on A(a) {\n    yield\n    emit A(if a > 0 { [1, 2] } else { [3, 4] })\n  }\n  loop { yield }\n}",
    );
    assert_eq!(p.diags.len(), 1, "{:?}", p.diags);
    assert!(
        p.diags[0]
            .starts_with("D-TYPE-MISMATCH [a] expected a number in operand of >, found u8[2]"),
        "{:?}",
        p.diags
    );
    let p = probe(
        "scene S {\n  on A(a) {\n    yield\n    emit A((if a > 0 { [1, 2] } else { [3, 4] }) as u8[2])\n  }\n  loop { yield }\n}",
    );
    assert!(
        p.diags.iter().any(|d| d.starts_with("D-TYPE-MISMATCH [a]")),
        "{:?}",
        p.diags
    );
}

// ---- sound: checked and found right ------------------------------------------

/// An `emit` nested in a loop and an `if` in a handler, and one in a
/// `match` arm on an untyped scrutinee, are checked.
#[test]
fn rv57_nested_emits_are_checked() {
    let lp = "scene S {\n  on Z(z) {\n    yield\n    for i in 0..3 {\n      if ok {\n        emit Z(w)\n      }\n    }\n  }\n  loop { yield }\n}\nproc p() {\n  emit Z(x)\n}";
    let p = probe(lp);
    assert_eq!(p.diags.len(), 1, "{:?}", p.diags);
    assert!(
        p.diags[0].starts_with("D-EMIT-MISMATCH [x]"),
        "{:?}",
        p.diags
    );
    let m = "scene S {\n  on Z(z) {\n    yield\n    w = z\n  }\n  loop { yield }\n}\nproc p() {\n  emit Z(x)\n  match nope {\n    0 => { emit Z(w) }\n    _ => {}\n  }\n}";
    let p = probe(m);
    assert!(
        p.diags.iter().any(|d| d.starts_with("D-EMIT-MISMATCH [w]")),
        "{:?}",
        p.diags
    );
}

/// 1K8r5s does not fire where the event's only `emit` is in a test body,
/// a `match` arm, refused for another reason, or only a relay (that one
/// is the relay cycle's D-ANNOTATION-NEEDED at the `emit`).
#[test]
fn rv57_the_unnamed_refusal_sees_every_emit() {
    for body in [
        "test T \"t\" in S {\n  emit Z(w)\n}",
        "proc p() {\n  match x {\n    0 => { emit Z(w) }\n    _ => {}\n  }\n}",
    ] {
        let src = format!(
            "scene S {{\n  on Z(z) {{\n    yield\n    w = z\n  }}\n  loop {{ yield }}\n}}\n{body}"
        );
        clean_in_both(&src);
    }
    let bad = "scene S {\n  on Z(z) {\n    yield\n    w = z\n  }\n  loop { yield }\n}\nproc p() {\n  emit Z(nope)\n}";
    assert!(probe(bad).diags.is_empty());
    assert_eq!(old_diags(bad).len(), 1, "{:?}", old_diags(bad));
    let selfish = "scene S {\n  on Z(z) {\n    yield\n    emit Z(z)\n  }\n  loop { yield }\n}";
    let p = probe(selfish);
    assert_eq!(p.diags.len(), 1, "{:?}", p.diags);
    assert!(p.diags[0].contains("relay cycle"), "{:?}", p.diags);
}

/// The event's only `emit` in the other file, in both file orders: no
/// refusal in either checker.
#[test]
fn rv57_the_unnamed_refusal_sees_an_emit_in_another_file() {
    let handler = format!(
        "{DECLS}scene S {{\n  on Z(z) {{\n    yield\n    w = z\n  }}\n  loop {{ yield }}\n}}\n"
    );
    let emitter = "proc p() {\n  emit Z(7)\n}\n";
    for (a, b) in [(&handler[..], emitter), (emitter, &handler[..])] {
        let files = [ldh_syntax::check("a.ldh", a), ldh_syntax::check("b.ldh", b)];
        let p = elaborated(&files);
        assert!(
            p.diags.is_empty() && p.defects.is_empty(),
            "{:?} {:?}",
            p.diags,
            p.defects
        );
        let old: Vec<_> = ldh_check::check(&files)
            .diagnostics
            .iter()
            .filter(|d| d.code.name().starts_with("D-"))
            .map(|d| d.message.clone())
            .collect();
        assert!(old.is_empty(), "{old:?}");
    }
}

/// Two handlers of one event, one relaying through a local; a shadowed
/// binder name read after `let a = 3` is no relay.
#[test]
fn rv57_relays_of_two_handlers_and_a_shadowed_binder() {
    clean_in_both(
        "scene S {\n  on A(a) {\n    yield\n    emit B(a)\n  }\n  loop { yield }\n}\nactor K 8x8 {\n  on A(q) {\n    yield\n    let t = q\n    emit C(t)\n  }\n  on C(c) {\n    yield\n    w = c\n  }\n  on B(b) {\n    yield\n    w = b\n  }\n  loop { yield }\n}\nproc p() {\n  emit A(w)\n}",
    );
    // B is typed by the literal 3 (no relay), so the relay back into the
    // `u16` A is refused: the rule's verdict.
    let p = probe(
        "scene S {\n  on A(a) {\n    yield\n    let a = 3\n    emit B(a)\n  }\n  on B(b) {\n    yield\n    emit A(b)\n  }\n  loop { yield }\n}\nproc p() {\n  emit A(w)\n}",
    );
    assert!(
        p.diags
            .iter()
            .any(|d| d.starts_with("D-EMIT-MISMATCH [b] emit A passes u8")),
        "{:?}",
        p.diags
    );
}

/// A literal `emit` of a relayed-into event: the relay from the typed
/// event reaches B before its literal types it (step 2 before 3).
#[test]
fn rv57_a_relay_from_a_typed_event_beats_a_literal() {
    clean_in_both(
        "scene S {\n  on A(a) {\n    yield\n    emit B(a)\n  }\n  on B(b) {\n    yield\n    w = b\n  }\n  loop { yield }\n}\nproc p() {\n  emit A(w)\n  emit B(7)\n}",
    );
}

/// F1's and F2's programs give the same verdict with the `proc` before the
/// scene: no answer hangs on declaration order.
#[test]
fn rv57_f1_and_f2_do_not_hang_on_item_order() {
    let mut srcs = vec![RELAY_LITERALS.to_owned()];
    srcs.extend(f2_cycles());
    let cut = |ds: Vec<String>| -> Vec<String> {
        ds.iter()
            .map(|d| d.split(" :").next().unwrap_or("").to_owned())
            .collect()
    };
    for src in srcs {
        let at = src.find("proc p()").unwrap_or(0);
        let (head, tail) = src.split_at(at);
        let (decl, rest) = match head.split_once("scene S") {
            Some((d, r)) => (d.to_owned(), format!("scene S{r}")),
            None => (String::new(), head.to_owned()),
        };
        let swapped = format!("{decl}{tail}\n{rest}");
        assert_eq!(
            cut(probe(&src).diags),
            cut(probe(&swapped).diags),
            "\n{src}\n---\n{swapped}"
        );
    }
}
