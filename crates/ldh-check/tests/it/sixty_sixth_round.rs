//! Rulings ▸ Sixty-sixth round in the elaborator: a second `game` manifest
//! is refused, pointing at the first (07 ▸ `--target T`, Revision 29); the
//! self-building relay's D-ANNOTATION-NEEDED says to restructure the relay,
//! where a relay cycle's keeps the cast at an `emit` (04:30, Revision 108);
//! and an event relayed only from a handler of an event no `emit` names is
//! D-ANNOTATION-NEEDED too (leaf `3771tG`).
//!
//! Its probes of the event payload inference went with the inference
//! (rulings ▸ Eighty-first round 1: a payload is declared).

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

// ---- leaf 3771tG: a relay from a handler of an event no emit names ---------
