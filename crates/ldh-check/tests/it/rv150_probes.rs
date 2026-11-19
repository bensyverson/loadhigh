//! Review rv150 of commit d49ec012 (rv146's fixes to `rom: 32k`,
//! D-SAVE-NEEDS-SRAM and D-NO-SAVE-RAM).

use ldh_diag::Diagnostic;

fn checked(files: &[(&str, &str)]) -> Vec<Diagnostic> {
    let parses: Vec<_> = files
        .iter()
        .map(|(name, src)| ldh_syntax::check(name, src))
        .collect();
    ldh_check::check(&parses).diagnostics
}

fn render(ds: &[Diagnostic]) -> Vec<String> {
    ds.iter()
        .map(|d| {
            format!(
                "{}: {} | {} {}:{}:{}",
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or(""),
                d.primary.file,
                d.primary.line,
                d.primary.col
            )
        })
        .collect()
}

fn one(src: &str) -> Vec<String> {
    render(&checked(&[("t.ldh", src)]))
}

fn has(got: &[String], code: &str) -> bool {
    got.iter().any(|d| d.starts_with(&format!("{code}:")))
}

/// Every kind of place that saves, with no `game`, with an MBC5 game and
/// no `sram:`, and under `rom: 32k`, is refused; with `sram: 8192` none is.
const SAVERS: [&str; 4] = [
    "var best: u8 = 0 saved\nscene S {\n  wait 1\n}\nstart S\n",
    "scene S {\n  wait 1\n  save(0)\n}\nstart S\n",
    "fn f() -> bool {\n  return has_save(0)\n}\nscene S {\n  wait 1\n}\nstart S\n",
    "proc p() {\n  let ok = restore(0)\n}\nscene S {\n  p()\n  wait 1\n}\nstart S\n",
];

#[test]
fn every_saver_is_refused_without_sram_and_accepted_with_it() {
    for body in SAVERS {
        let none = one(body);
        assert!(has(&none, "D-SAVE-NEEDS-SRAM"), "no game: {body}{none:#?}");
        let mbc5 = one(&format!("game G {{ target: dmg, edition: 1 }}\n{body}"));
        assert!(has(&mbc5, "D-SAVE-NEEDS-SRAM"), "mbc5: {body}{mbc5:#?}");
        let plain = one(&format!(
            "game G {{ target: dmg, edition: 1, rom: 32k }}\n{body}"
        ));
        assert!(has(&plain, "D-NO-SAVE-RAM"), "32k: {body}{plain:#?}");
        assert!(!has(&plain, "D-SAVE-NEEDS-SRAM"), "32k: {body}{plain:#?}");
        let ok = one(&format!(
            "game G {{ target: dmg, edition: 1, sram: 8192 }}\n{body}"
        ));
        assert_eq!(ok, Vec::<String>::new(), "sram: {body}");
    }
}

/// A program that does not save is never refused for save RAM, with or
/// without a game.
#[test]
fn a_program_that_does_not_save_is_not_refused() {
    let body = "var best: u8 = 0\nscene S {\n  wait 1\n}\nstart S\n";
    assert_eq!(one(body), Vec::<String>::new());
    let g = format!("game G {{ target: dmg, edition: 1 }}\n{body}");
    assert_eq!(one(&g), Vec::<String>::new());
    let g = format!("game G {{ target: dmg, edition: 1, rom: 32k }}\n{body}");
    assert_eq!(one(&g), Vec::<String>::new());
}

/// With no game, D-SAVE-NEEDS-SRAM is once per program, at the first place
/// that saves (files in order), in the second wording.
#[test]
fn no_game_is_one_refusal_at_the_first_saver_across_files() {
    let got = render(&checked(&[
        ("a.ldh", "scene S {\n  wait 1\n}\nstart S\n"),
        (
            "b.ldh",
            "var best: u8 = 0 saved\nproc p() {\n  save(0)\n}\n",
        ),
    ]));
    let n: Vec<_> = got
        .iter()
        .filter(|d| d.starts_with("D-SAVE-NEEDS-SRAM:"))
        .collect();
    assert_eq!(n.len(), 1, "{got:#?}");
    assert!(
        n[0].contains("the program saves here but declares no game with sram:"),
        "{got:#?}"
    );
    assert!(n[0].ends_with("b.ldh:1:5"), "{got:#?}");
}

/// With an MBC5 game in one file and the saver in another, the refusal's
/// `at` names the other file.
#[test]
fn mbc5_refusal_names_a_place_in_another_file() {
    let got = render(&checked(&[
        (
            "a.ldh",
            "game G { target: dmg, edition: 1 }\nscene S {\n  wait 1\n}\nstart S\n",
        ),
        ("b.ldh", "\n\nvar best: u8 = 0 saved\n"),
    ]));
    assert!(
        got.iter()
            .any(|d| d.starts_with("D-SAVE-NEEDS-SRAM: game G saves at b.ldh:3 ")),
        "{got:#?}"
    );
}

/// `edition: 1k` beside other mistakes: one D-UNKNOWN-EDITION, no gap.
#[test]
fn edition_kilobytes_with_rom_32k_and_a_saved_var() {
    let src = "game G { target: dmg, edition: 1k, rom: 32k }\nvar best: u8 = 0 saved\nscene S {\n  wait 1\n}\nstart S\n";
    let got = one(src);
    assert_eq!(
        got.iter()
            .filter(|d| d.starts_with("D-UNKNOWN-EDITION:"))
            .count(),
        1,
        "{got:#?}"
    );
    assert!(has(&got, "D-NO-SAVE-RAM"), "{got:#?}");
    assert!(!has(&got, "D-CHECKER-GAP"), "{got:#?}");
}

/// Other `rom:` values are D-ROM-LAYOUT, and the save rules then judge
/// nothing more (no second refusal of the same cause).
#[test]
fn other_rom_values_are_d_rom_layout() {
    for v in ["64k", "16k", "32", "mbc5"] {
        let src = format!(
            "game G {{ target: dmg, edition: 1, rom: {v} }}\nscene S {{\n  wait 1\n}}\nstart S\n"
        );
        let got = one(&src);
        assert!(has(&got, "D-ROM-LAYOUT"), "{v}: {got:#?}");
    }
}

/// The typed AST's `saved` (item_bodies.rs, a word search of the item's
/// text) agrees with save_ram.rs's (the syntax's `saved` word): a comment
/// inside the initializer that says "saved" does not make a var saved.
#[test]
fn a_comment_saying_saved_does_not_make_a_var_saved() {
    let src =
        "var t: u8[2] = [\n  1, // saved\n  2\n]\nscene S {\n  t[0] = 3\n  wait 1\n}\nstart S\n";
    let parses = [ldh_syntax::check("t.ldh", src)];
    let checked = ldh_check::check(&parses);
    assert_eq!(render(&checked.diagnostics), Vec::<String>::new());
    let g = checked
        .runnable()
        .expect("runnable")
        .globals
        .iter()
        .find(|g| g.name == "t")
        .expect("t");
    assert!(!g.saved, "the typed AST calls t saved");
}

/// The reverse: a `saved` var is saved in the typed AST however the line
/// goes on after the word.
#[test]
fn a_saved_var_is_saved_in_the_typed_ast_whatever_follows() {
    for tail in [" saved// keep", " saved/* keep */", "\n  saved"] {
        let src = format!(
            "game G {{ target: dmg, edition: 1, sram: 8192 }}\nvar x: u8 = 0{tail}\nscene S {{\n  x = 3\n  save(0)\n  wait 1\n}}\nstart S\n"
        );
        let parses = [ldh_syntax::check("t.ldh", &src)];
        let checked = ldh_check::check(&parses);
        let Some(p) = checked.runnable() else {
            eprintln!(
                "{tail:?}: refused {:#?} {:?}",
                render(&checked.diagnostics),
                parses[0].errors()
            );
            continue;
        };
        let g = p.globals.iter().find(|g| g.name == "x").expect("x");
        assert!(g.saved, "{tail:?}: the typed AST calls x not saved");
    }
}

/// `saved` on a scene's or an actor's `var`, which save_ram.rs does not
/// visit (it reads top-level items only), is never accepted: only a
/// top-level `var` joins the save record.
#[test]
fn saved_on_a_scene_or_actor_var_is_refused() {
    for src in [
        "game G { target: dmg, edition: 1, sram: 8192 }\nscene S {\n  var best: u8 = 0 saved\n  save(0)\n  wait 1\n}\nstart S\n",
        "game G { target: dmg, edition: 1, sram: 8192 }\nactor A {\n  var best: u8 = 0 saved\n}\nscene S {\n  save(0)\n  wait 1\n}\nstart S\n",
    ] {
        let parses = [ldh_syntax::check("t.ldh", src)];
        let checked = ldh_check::check(&parses);
        assert!(
            !parses[0].errors().is_empty() || checked.runnable().is_none(),
            "accepted: {src}"
        );
    }
}

/// A save call only in a `test` block is refused under MBC5 with no
/// `sram:`, though the game itself never saves on the ROM: every save
/// needs an explicit `sram:` (rulings ▸ Hundred-third round 1).
#[test]
fn a_save_only_in_a_test_needs_sram() {
    let src = "game G { target: dmg, edition: 1 }\nscene S {\n  wait 1\n}\nstart S\ntest \"t\" {\n  tick 1\n  save(0)\n}\n";
    assert!(has(&one(src), "D-SAVE-NEEDS-SRAM"));
}

/// `game G { sram: 8192 }` alone (no target, no edition) satisfies the
/// remedy of the second wording.
#[test]
fn a_bare_game_with_sram_satisfies_the_remedy() {
    let src = "game G { sram: 8192 }\nvar best: u8 = 0 saved\nscene S {\n  wait 1\n}\nstart S\n";
    assert_eq!(one(src), Vec::<String>::new());
}
