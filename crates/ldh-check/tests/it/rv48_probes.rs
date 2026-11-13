//! Review rv48's probes of the elaborator's event and literal-local
//! inference (commit 2c6b320) and its declaration facts (1ae4bbc), copied
//! from the review's probe file for the findings leaf `CwEQD3` fixes. Each
//! `rv48_red_…` probe asserts what the design or today's checker says and
//! failed on the code as reviewed; `rv48_suspected_…` rests on a reading no
//! ruling settles.

use super::core_elab_stmts::{DECLS, probe};

/// Today's checker's event payload types, as `Name(ty, …)` debug text.
fn old_events(src: &str) -> String {
    let src = format!("{DECLS}{src}\n");
    let p = ldh_syntax::check("t.ldh", &src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let files = [p];
    let c = ldh_check::check(&files);
    let mut v: Vec<String> = c
        .program
        .event_types
        .iter()
        .map(|(k, t)| format!("{k}{t:?}"))
        .collect();
    v.sort();
    v.join(" ")
}

/// Today's checker's error diagnostics.
fn old_diags(src: &str) -> Vec<String> {
    let src = format!("{DECLS}{src}\n");
    let p = ldh_syntax::check("t.ldh", &src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    ldh_check::check(&[p])
        .diagnostics
        .iter()
        .filter(|d| d.code.name().starts_with("D-"))
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

// ---- event payloads --------------------------------------------------------

/// A relay whose bound event moves to an earlier `emit` after the relay's
/// own `emit` was recorded: `on A(q) { emit B(q) }` first records B as A's
/// first type (u8, from the later `emit A(x)`); then `emit C(w)` types C,
/// `on C(y) { emit A(y) }` (earlier in source) moves A to u16, and the relay
/// runs again, but its `emit B(q)` stood at the same rank, so `record`
/// skipped it and B kept u8. 04:30 gives B the type of its earliest typed
/// `emit`, which passes q, A's binder, a u16. (A refused program: `emit
/// A(x)` disagrees with A's u16. Today's checker gives that one
/// D-EMIT-MISMATCH; the elaborator added a second at `q` naming its own
/// `emit` as the one it disagrees with.)
#[test]
fn rv48_red_a_relay_rerun_at_the_same_rank_keeps_a_stale_type() {
    let src = "actor H 8x8 {\n  on B(v) { w = v }\n  loop { yield }\n}\n\
actor R1 8x8 {\n  on C(y) { emit A(y) }\n  loop { yield }\n}\n\
actor R2 8x8 {\n  on A(q) { emit B(q) }\n  loop { yield }\n}\n\
proc p() {\n  emit A(x)\n}\nproc q() {\n  emit C(w)\n}";
    let old = old_events(src);
    let p = probe(src);
    assert!(
        p.diags.len() == 1,
        "old: {old}, old diags {:?}\nnew diags {:?}",
        old_diags(src),
        p.diags
    );
}

/// The same stale rank in a legal program, through the literal fallback:
/// A's only typed `emit` passes C's binder, and C is literal-only (u16 by
/// `emit C(300)`). The fallback first types A u8 by `emit A(1)`, the relay
/// `on A(q) { emit B(q) }` (earlier in source) records B u8, then the C
/// relay moves A to u16 and the A relay's re-run was skipped at its own
/// rank. 04:30 and Revision 98 give A u16 and B u16.
#[test]
fn rv48_red_a_literal_fallback_relay_keeps_a_stale_type_in_a_legal_program() {
    let src = "actor H 8x8 {\n  on B(v) { w = v }\n  loop { yield }\n}\n\
actor R2 8x8 {\n  on A(q) { emit B(q) }\n  loop { yield }\n}\n\
actor R1 8x8 {\n  on C(y) { emit A(y) }\n  loop { yield }\n}\n\
proc p() {\n  emit A(1)\n}\nproc q() {\n  emit C(300)\n}";
    // Shadow mode carries the elaborator's verdict below into `check`.
    if !super::shadow::CORE_TYPING {
        assert!(old_diags(src).is_empty(), "{:?}", old_diags(src));
    }
    // Rewritten (rulings ▸ Sixty-seventh round 1): no typed value reaches A
    // or C, so each takes its own literals' type (`u8`, `u16`), B takes A's
    // along the relay, and the relay `emit A(y)` of C's `u16` is refused at
    // itself: a relay never widens a type a position was given.
    let p = probe(src);
    assert!(
        p.defects.is_empty()
            && p.diags.len() == 1
            && p.diags[0].starts_with("D-EMIT-MISMATCH [y] emit A passes u16 as value 1"),
        "new diags {:?} defects {:?}",
        p.diags,
        p.defects
    );
}

/// D-EMIT-MISMATCH names "the emit at :N" whose type the value disagrees
/// with; program_decls.rs ▸ event_lines gave the line of the event's first
/// `emit` of all, a literal one included, where the payload's type comes
/// from the earliest typed `emit` (04:30). Today's checker names the line
/// of the typed one.
#[test]
fn rv48_red_emit_mismatch_names_the_emit_that_typed_the_payload() {
    let src = "actor H 8x8 {\n  on Ev(v) { w = v }\n  loop { yield }\n}\n\
proc e() {\n  emit Ev(1)\n  emit Ev(w)\n  emit Ev(x)\n}";
    let old = old_diags(src);
    let p = probe(src);
    assert_eq!(p.diags.len(), 1, "{:?}", p.diags);
    let (o, n) = (&old[0], &p.diags[0]);
    let at = |d: &str| d.split("the emit at ").nth(1).map(|r| r[..3].to_owned());
    assert_eq!(at(o), at(n), "old: {o}\nnew: {n}");
}

/// An owner's handlers were units before its script (infer_events.rs:
/// "the handlers stand first in the source too"), so the event's count was
/// set by the first `emit` met in that order, and the loud `emit` of
/// another count drew a defect, never D-EMIT-MISMATCH. 04:30 takes the
/// count of the event's earliest `emit` in source order (file, then
/// offset): the script's `emit Ev(w, w)` at :10, so the handler's one value
/// at :11 is refused. (The review read today's checker as taking the
/// script's count; it takes the handler's, "emit Ev passes 2 values, and
/// the emit at :11 passes 1 value", since its walk also visits an owner's
/// handlers first: a difference recorded in part 12, Revision 14.)
#[test]
fn rv48_suspected_an_emit_in_a_script_before_a_handler_sets_the_count() {
    let src = "actor H 8x8 {\n  on Ev(v) { w = v }\n  loop { yield }\n}\n\
actor A 8x8 {\n  emit Ev(w, w)\n  on press a { emit Ev(w) }\n  loop { yield }\n}";
    let new = probe(src).diags;
    assert_eq!(new.len(), 1, "{new:?}");
    assert!(
        new[0].contains("D-EMIT-MISMATCH")
            && new[0].contains("emit Ev passes 1 value, and the emit at :10 passes 2 values"),
        "{new:?}"
    );
}

/// An `emit` with fewer values than the event's earliest `emit` passes was
/// never refused by the elaborator (forms.rs ▸ emit_stmt checked only the
/// values it was given); it is D-EMIT-MISMATCH's first wording, as today's
/// checker gives it, word for word.
#[test]
fn rv48_an_emit_with_fewer_values_is_refused_as_today() {
    let src = "actor H 8x8 {\n  on Ev(v, u) { w = v }\n  loop { yield }\n}\n\
proc e() {\n  emit Ev(w, w)\n  emit Ev(w)\n}";
    let old = old_diags(src);
    let new = probe(src).diags;
    assert_eq!(new.len(), 1, "{new:?}");
    assert_eq!(old.len(), 1, "{old:?}");
    let message = old[0].trim_start_matches("D-EMIT-MISMATCH ");
    assert!(
        new[0].starts_with("D-EMIT-MISMATCH") && new[0].contains(message),
        "old {old:?}\nnew {new:?}"
    );
}

/// A relay cycle no `emit` outside it reaches leaves both events with no
/// typed value and no literal. Today's checker accepts it (binders
/// Unknown); the elaborator recorded defects ("an emit value with no
/// payload type", review rv48 S2). Rulings ▸ Sixty-fifth round 2: each
/// event is D-ANNOTATION-NEEDED, once, at its earliest `emit`, and nothing
/// else is said (04:30, Revision 108).
#[test]
fn rv48_a_cycle_no_emit_reaches_needs_an_annotation_at_each_event() {
    let src = "scene S {\n  on A(a) {\n    yield\n    emit B(a)\n  }\n  on B(b) {\n    yield\n    emit A(b)\n  }\n  loop { yield }\n}";
    assert!(old_diags(src).is_empty(), "{:?}", old_diags(src));
    let p = probe(src);
    assert!(
        p.defects.is_empty(),
        "defects {:?} diags {:?}",
        p.defects,
        p.diags
    );
    assert_eq!(p.diags.len(), 2, "{:?}", p.diags);
    for (event, cast) in [("A", "emit A(b as T)"), ("B", "emit B(a as T)")] {
        let want = format!(
            "D-ANNOTATION-NEEDED [{event}] the type of {event} is not known here: \
             no emit outside a relay cycle gives its value a type | write the type: {cast}"
        );
        assert!(p.diags.contains(&want), "{want}\n{:?}", p.diags);
    }
}

/// An event only relayed out of the cycle's events has no type either, and
/// is D-ANNOTATION-NEEDED too; an event an outside `emit` types is not.
#[test]
fn rv65_an_event_relayed_from_a_cycle_needs_an_annotation_too() {
    let src = "scene S {\n  on A(a) {\n    yield\n    emit B(a)\n    emit C(a)\n    emit D(w)\n  }\n  on B(b) {\n    yield\n    emit A(b)\n  }\n  on C(c) { w = 1 }\n  on D(d) { w = d }\n  loop { yield }\n}";
    let p = probe(src);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    let named: Vec<&str> = p
        .diags
        .iter()
        .map(|d| {
            assert!(d.starts_with("D-ANNOTATION-NEEDED ["), "{d}");
            &d["D-ANNOTATION-NEEDED [".len().."D-ANNOTATION-NEEDED [".len() + 1]
        })
        .collect();
    assert_eq!(named, ["A", "B", "C"], "{:?}", p.diags);
}

/// A payload left untyped by an `emit` refused for another reason is that
/// refusal's, not D-ANNOTATION-NEEDED: so is one relayed only from it.
#[test]
fn rv65_a_payload_an_unknown_name_leaves_untyped_needs_no_annotation() {
    let src = "scene S {\n  on A(a) {\n    yield\n    emit B(a)\n  }\n  on B(b) { w = 1 }\n  emit A(nope)\n  loop { yield }\n}";
    let p = probe(src);
    assert!(
        p.diags
            .iter()
            .all(|d| !d.starts_with("D-ANNOTATION-NEEDED")),
        "{:?}",
        p.diags
    );
}

/// A relay that builds its payload's type from its own binder has no fixed
/// point (the worklist's cap ends it, infer_event_types.rs ▸ record): rulings ▸
/// Sixty-fifth round 2 makes it D-ANNOTATION-NEEDED at the event, never a
/// defect and never a mismatch against a type the cap happened to stop at.
/// No cast helps it, so its remedy says to restructure the relay (rulings
/// ▸ Sixty-sixth round 2; it suggested `emit A(1 as T)`).
///
/// Rewritten (rulings ▸ Sixty-seventh round 1): with `emit A(1)` A is `u8`
/// and the relay's array is refused at itself; the annotation, with its
/// restructure remedy, is for the relay no `emit` reaches.
#[test]
fn rv65_a_relay_that_builds_its_payload_from_its_own_binder_needs_an_annotation() {
    let typed = "scene S {\n  on A(a) {\n    yield\n    emit A([a, a])\n  }\n  emit A(1)\n  loop { yield }\n}";
    let p = probe(typed);
    assert!(
        p.defects.is_empty()
            && p.diags.len() == 1
            && p.diags[0].starts_with("D-TYPE-MISMATCH [[a, a]] expected u8 in value 1 of emit A"),
        "{:?} {:?}",
        p.diags,
        p.defects
    );
    let src = "scene S {\n  on A(a) {\n    yield\n    emit A([a, a])\n  }\n  loop { yield }\n}";
    let p = probe(src);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert_eq!(p.diags.len(), 1, "{:?}", p.diags);
    let d = &p.diags[0];
    assert!(
        d.starts_with("D-ANNOTATION-NEEDED [A] the type of A is not known here: "),
        "{d}"
    );
    assert!(
        d.contains("the emit at :") && d.contains("builds its value from its own"),
        "{d}"
    );
    assert!(
        d.ends_with("| restructure the relay at :8 so each emit of A passes one type"),
        "{d}"
    );
}

/// A re-run `emit` now replaces its own record (F1), so the worklist's end
/// no longer follows from a position's `emit` only moving earlier: a relay
/// that builds a new type from its own binder each time around a cycle
/// has no fixed point, and the cap on the changes an `emit` makes at its
/// own rank ends it (infer_event_types.rs ▸ EventTypes::record). Each body here
/// must finish, refused or not; none may pass silently with a defect.
#[test]
fn rv48_a_relay_that_builds_a_type_from_its_own_binder_ends() {
    for value in ["[a, a]", "a * 256", "(a, a)", "a + 1", "-a", "a as u16"] {
        let src = format!(
            "scene S {{\n  on A(a) {{\n    yield\n    emit A({value})\n  }}\n  emit A(1)\n  loop {{ yield }}\n}}"
        );
        let p = ldh_syntax::check("t.ldh", &format!("{DECLS}{src}\n"));
        if !p.errors().is_empty() {
            continue;
        }
        let p = probe(&src);
        assert!(p.defects.is_empty(), "{value}: {:?}", p.defects);
        if value == "[a, a]" {
            assert!(!p.diags.is_empty(), "{value}: no fixed point, refused");
        }
    }
}

/// A difference from today's checker the review found and part 12
/// Revision 14 records: a literal-only local stepped by `k = k + 1` and
/// then given a typed value is D-ANNOTATION-NEEDED in the elaborator (the
/// step reads `k`, whose type the typed write would change, 03:94), where
/// today's checker accepts it.
#[test]
fn rv48_a_stepped_literal_local_then_a_typed_write_needs_an_annotation() {
    let src = "proc p() {\n  var k = 0\n  k = k + 1\n  k = w\n}";
    assert!(old_diags(src).is_empty(), "{:?}", old_diags(src));
    let p = probe(src);
    assert!(
        p.diags.iter().any(|d| d.starts_with("D-ANNOTATION-NEEDED")),
        "{:?}",
        p.diags
    );
}

// ---- cost ------------------------------------------------------------------

/// Seconds `ldh_check::check` takes on `src` (best of three).
fn secs(src: &str) -> f64 {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}", &p.errors()[..1]);
    let files = [p];
    (0..3)
        .map(|_| {
            let t = std::time::Instant::now();
            let c = ldh_check::check(&files);
            assert!(
                c.typed.is_some(),
                "{:?}",
                c.diagnostics.iter().take(2).collect::<Vec<_>>()
            );
            t.elapsed().as_secs_f64()
        })
        .fold(f64::MAX, f64::min)
}

/// infer_locals.rs ▸ scan ended with `writes.retain(|s, _| decls.iter().any(
/// |d| d.slot == *s))`: for each local written, a scan of every
/// literal-only declaration, so a body of n literal-only locals each
/// written cost n². Measured as the time of a body of n such locals over
/// the time of a body of n locals never written (no retain work), at two
/// sizes: linear work keeps the excess per local flat.
#[test]
#[ignore = "pre-release: a timing probe"]
fn prerelease_rv48_literal_locals_with_writes_stay_linear() {
    let body = |n: usize, written: bool| {
        let mut s = String::from("proc go() {\n");
        for i in 0..n {
            s.push_str(&format!("  var k{i} = 0\n"));
            if written {
                s.push_str(&format!("  k{i} = 1\n"));
            } else {
                s.push_str(&format!("  x = k{i}\n"));
            }
        }
        s.push_str("}\nvar x: u8 = 0\n");
        s
    };
    let excess = |n: usize| {
        let (w, r) = (secs(&body(n, true)), secs(&body(n, false)));
        eprintln!("n={n}: written {w:.3}s, read {r:.3}s");
        (w - r).max(0.0) / n as f64
    };
    let (small, big) = (excess(4000), excess(16000));
    eprintln!("excess per local: n=4000 {small:e}s, n=16000 {big:e}s");
    assert!(
        big < small * 2.0 + 1e-6,
        "n=4000 {small:e}, n=16000 {big:e}"
    );
}

/// program_facts.rs ▸ fact found each actor's kind with
/// `prog.kinds.iter_mut().find(|k| k.name == name)`, and every item of no
/// other case (procs, records, vars, assets…) its asset with
/// `prog.assets.iter_mut().find(…)`: items × kinds and items × assets.
/// Measured as the time per actor of a program of n actors at two sizes.
#[test]
#[ignore = "pre-release: a timing probe"]
fn prerelease_rv48_many_actors_stay_linear() {
    let prog = |n: usize| {
        let mut s = String::new();
        for i in 0..n {
            s.push_str(&format!("actor A{i} 8x8 {{\n  loop {{ yield }}\n}}\n"));
        }
        s
    };
    let per = |n: usize| {
        let t = secs(&prog(n));
        eprintln!("n={n}: {t:.3}s");
        t / n as f64
    };
    let (small, big) = (per(2000), per(8000));
    assert!(big < small * 2.0, "n=2000 {small:e}, n=8000 {big:e}");
}
