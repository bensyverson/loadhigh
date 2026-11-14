//! Rulings ▸ Sixty-sixth round in the elaborator: a second `game` manifest
//! is refused, pointing at the first (07 ▸ `--target T`, Revision 29); the
//! self-building relay's D-ANNOTATION-NEEDED says to restructure the relay,
//! where a relay cycle's keeps the cast at an `emit` (04:30, Revision 108);
//! and an event relayed only from a handler of an event no `emit` names is
//! D-ANNOTATION-NEEDED too (leaf `3771tG`).

use super::core_elab_stmts::{DECLS, probe};
use ldh_check::core_lang::debug::elaborated;

/// The elaborator's diagnostics on `srcs`, one file each (`a.ldh`, `b.ldh`).
fn probe_files(srcs: &[&str]) -> Vec<String> {
    let parses: Vec<_> = srcs
        .iter()
        .zip(["a.ldh", "b.ldh"])
        .map(|(s, name)| {
            let p = ldh_syntax::check(name, s);
            assert!(p.errors().is_empty(), "{:?}", p.errors());
            p
        })
        .collect();
    elaborated(&parses).diags
}

/// Today's checker's error diagnostics, by code and message.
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

// ---- round 1: one manifest per game ------------------------------------------

const SCENE: &str = "scene S {\n  wait 1\n}\nstart S";

#[test]
fn a_second_manifest_is_refused_pointing_at_the_first() {
    // DECLS holds four lines, so the first manifest stands at :5.
    let src = format!("game A {{ target: dmg, edition: 1 }}\ngame B {{ edition: 1 }}\n{SCENE}");
    let p = probe(&src);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert_eq!(
        p.diags,
        [
            "D-MEMBER-TWICE [game] game is named twice in the program; it is declared at :5, \
          and again here | delete one: a game has one manifest"
        ],
    );
    assert!(p.program.is_none());
}

#[test]
fn a_second_manifest_in_another_file_names_that_file() {
    let diags = probe_files(&[
        "game A { target: dmg, edition: 1 }\nscene S {\n  wait 1\n}\nstart S\n",
        "game B { edition: 1 }\n",
    ]);
    assert_eq!(
        diags,
        [
            "D-MEMBER-TWICE [game] game is named twice in the program; it is declared at a.ldh:1, \
          and again here | delete one: a game has one manifest"
        ],
    );
}

#[test]
fn a_third_manifest_is_refused_too_each_pointing_at_the_first() {
    let src = format!(
        "game A {{ edition: 1 }}\ngame B {{ edition: 1 }}\ngame C {{ edition: 1 }}\n{SCENE}"
    );
    let p = probe(&src);
    assert_eq!(p.diags.len(), 2, "{:?}", p.diags);
    assert!(
        p.diags.iter().all(|d| d.contains("it is declared at :5,")),
        "{:?}",
        p.diags
    );
}

#[test]
fn two_manifests_of_one_name_are_refused_once() {
    // A manifest's name is declared nowhere (declared_twice.rs reads no
    // `game`), so the one refusal is the manifest's.
    let src = format!("game G {{ edition: 1 }}\ngame G {{ edition: 1 }}\n{SCENE}");
    let p = probe(&src);
    assert_eq!(p.diags.len(), 1, "{:?}", p.diags);
    assert!(
        p.diags[0].starts_with("D-MEMBER-TWICE [game] game is named twice"),
        "{:?}",
        p.diags
    );
}

#[test]
fn the_checker_refuses_a_second_manifest() {
    // Rulings ▸ Sixty-sixth round 1: a false accept of today's checker,
    // frozen until the cut-over (07, Revision 29), which made the
    // elaborator's D-MEMBER-TWICE the checker's.
    for names in [("A", "B"), ("G", "G")] {
        let src = format!(
            "game {} {{ edition: 1 }}\ngame {} {{ edition: 1 }}\n{SCENE}",
            names.0, names.1
        );
        let got = old_diags(&src);
        assert!(
            got.len() == 1 && got[0].starts_with("D-MEMBER-TWICE game is named twice"),
            "{got:?}"
        );
    }
}

// ---- round 2: the self-building relay's remedy -----------------------------

// No `emit A(1)` beside it now: with one, A is `u8` and the array a
// D-TYPE-MISMATCH at the relay (rulings ▸ Sixty-seventh round 1).
#[test]
fn a_self_building_relay_says_to_restructure_the_relay() {
    let src = "scene S {\n  on A(a) {\n    yield\n    emit A([a, a])\n  }\n  loop { yield }\n}";
    let p = probe(src);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert_eq!(
        p.diags,
        [
            "D-ANNOTATION-NEEDED [A] the type of A is not known here: the emit at :8 builds its \
          value from its own binder, so no one type holds it | restructure the relay at :8 so \
          each emit of A passes one type"
        ],
    );
}

#[test]
fn a_relay_cycle_keeps_the_cast_at_an_emit() {
    let src = "scene S {\n  on A(a) {\n    yield\n    emit B(a)\n  }\n  on B(b) {\n    yield\n    emit A(b)\n  }\n  loop { yield }\n}";
    let p = probe(src);
    assert!(
        p.diags
            .iter()
            .all(|d| d.contains("| write the type: emit ") && d.contains(" as T)")),
        "{:?}",
        p.diags
    );
}

// ---- leaf 3771tG: a relay from a handler of an event no emit names ---------

/// The handler of X, which no `emit` names, kept its own defect at its
/// binder; it is D-ANNOTATION-NEEDED at `X` now (rulings ▸ Sixty-seventh
/// round 5), so no defect is left.
#[track_caller]
fn only_xs_defects(defects: &[String]) {
    assert!(defects.is_empty(), "{defects:?}");
}

/// The handler's own D-ANNOTATION-NEEDED (rulings ▸ Sixty-seventh round 5).
const XS: &str = "D-ANNOTATION-NEEDED [X] the type of X is not known here: no emit names X, so nothing types its values | emit X with a typed value, or delete the handler";

#[test]
fn an_event_relayed_only_from_a_never_emitted_event_needs_an_annotation() {
    // Today's checker accepts B, its binder untyped, and refuses X's
    // handler (rulings ▸ Sixty-seventh round 5).
    let src =
        "scene S {\n  on X(x) {\n    emit B(x)\n  }\n  on B(b) { w = b }\n  loop { yield }\n}";
    assert_eq!(
        old_diags(src),
        [
            "D-ANNOTATION-NEEDED the type of X is not known here: no emit names X, so nothing types its values"
        ]
    );
    let p = probe(src);
    only_xs_defects(&p.defects);
    assert_eq!(
        p.diags,
        [
            "D-ANNOTATION-NEEDED [B] the type of B is not known here: its value is relayed \
          from X, which no emit names | write the type: emit B(x as T)",
            XS,
        ],
    );
}

#[test]
fn an_event_relayed_on_from_it_needs_an_annotation_too() {
    let src = "scene S {\n  on X(x) {\n    emit B(x)\n  }\n  on B(b) {\n    emit C(b)\n  }\n  on C(c) { w = c }\n  loop { yield }\n}";
    let p = probe(src);
    only_xs_defects(&p.defects);
    // C is no relay cycle's: it names the chain's root, X.
    assert_eq!(
        p.diags,
        [
            "D-ANNOTATION-NEEDED [B] the type of B is not known here: its value is relayed \
             from X, which no emit names | write the type: emit B(x as T)",
            "D-ANNOTATION-NEEDED [C] the type of C is not known here: its value is relayed \
             from X, which no emit names | write the type: emit C(b as T)",
            XS,
        ],
    );
}

#[test]
fn a_cycle_fed_only_from_a_never_emitted_event_keeps_the_cycle_wording() {
    // A and B relay each other and X feeds A: the cycle is a cycle still.
    let src = "scene S {\n  on X(x) {\n    emit A(x)\n  }\n  on A(a) {\n    yield\n    emit B(a)\n  }\n  on B(b) {\n    yield\n    emit A(b)\n  }\n  loop { yield }\n}";
    let p = probe(src);
    only_xs_defects(&p.defects);
    assert_eq!(p.diags.len(), 3, "{:?}", p.diags);
    assert!(
        p.diags[..2]
            .iter()
            .all(|d| d.contains("no emit outside a relay cycle gives its value a type"))
            && p.diags[2] == XS,
        "{:?}",
        p.diags
    );
}

#[test]
fn a_relay_from_a_never_emitted_event_beside_a_typed_emit_is_typed() {
    // A guard: B's typed `emit` types it, so nothing is said of B (green
    // before the change too); X's handler is its own refusal.
    let src = "scene S {\n  on X(x) {\n    emit B(x)\n  }\n  on B(b) { w = b }\n  emit B(w)\n  loop { yield }\n}";
    let p = probe(src);
    only_xs_defects(&p.defects);
    assert_eq!(p.diags, [XS]);
}
