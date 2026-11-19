//! Review rv146 of commit 6e199e68 (leaf U88aro): `rom: 32k`,
//! D-NO-SAVE-RAM, D-SAVE-NEEDS-SRAM and the `32k` token.

use ldh_diag::Diagnostic;

fn checked(files: &[(&str, &str)]) -> Vec<Diagnostic> {
    let parses: Vec<_> = files
        .iter()
        .map(|(name, src)| ldh_syntax::check(name, src))
        .collect();
    ldh_check::check(&parses).diagnostics
}

fn codes(files: &[(&str, &str)]) -> Vec<String> {
    checked(files)
        .iter()
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect()
}

fn one(src: &str) -> Vec<String> {
    codes(&[("t.ldh", src)])
}

const SAVES: &str = "var best: u8 = 0 saved\nscene S {\n  wait 1\n}\nstart S\n";

/// A program with no `game` manifest builds for MBC5 with no save RAM
/// (lir::Cartridge::of(None)), yet saving there is accepted: the header
/// would name no RAM for a program that saves, which D-SAVE-NEEDS-SRAM
/// exists to prevent (rulings ▸ Hundred-second round 1).
#[test]
fn a_program_with_no_manifest_that_saves_is_refused() {
    let got = one(SAVES);
    assert!(
        got.iter()
            .any(|d| d.starts_with("D-SAVE-NEEDS-SRAM") || d.starts_with("D-NO-SAVE-RAM")),
        "{got:#?}"
    );
}

/// The same with a save call and no saved var.
#[test]
fn a_program_with_no_manifest_that_calls_save_is_refused() {
    let got = one("scene S {\n  wait 1\n  save(0)\n}\nstart S\n");
    assert!(
        got.iter().any(|d| d.starts_with("D-SAVE-NEEDS-SRAM")),
        "{got:#?}"
    );
}

/// `32k` in every other manifest setting gives a diagnostic, no panic, and
/// no checker gap.
#[test]
fn kilobytes_in_other_settings_are_judged() {
    for (field, want) in [
        ("target: 32k", "D-UNKNOWN-TARGET"),
        ("sram: 8k", "D-SRAM-SIZE"),
    ] {
        let src = format!("game G {{ edition: 1, {field} }}\nscene S {{\n  wait 1\n}}\nstart S\n");
        let got = one(&src);
        assert!(got.iter().any(|d| d.starts_with(want)), "{field}: {got:#?}");
        assert!(
            !got.iter().any(|d| d.starts_with("D-CHECKER-GAP")),
            "{field}: {got:#?}"
        );
    }
}

/// `font: 1k` and an undesigned setting are refused (D-UNKNOWN-NAME,
/// D-CHECKER-GAP).
#[test]
fn kilobytes_in_font_and_undesigned_settings_are_refused() {
    for field in ["font: 1k", "type_ticks: 2k"] {
        let src = format!("game G {{ target: dmg, {field} }}\nscene S {{\n  wait 1\n}}\nstart S\n");
        assert!(!one(&src).is_empty(), "{field} accepted silently");
    }
}

/// `edition: 1k` was a syntax error before 6e199e68; now the value is no
/// expression, so game_decl.rs ▸ game_edition sees None and returns, and
/// the game checks clean with no edition.
#[test]
fn kilobytes_in_edition_are_refused() {
    let src = "game G { target: dmg, edition: 1k }\nscene S {\n  wait 1\n}\nstart S\n";
    assert!(!one(src).is_empty(), "edition: 1k accepted silently");
}

/// `rom: 32 k` is one syntax error, not also D-ROM-LAYOUT (decl_items.rs
/// ▸ game_rom's field_closed guard, which no test of 6e199e68 covers).
#[test]
fn rom_32_space_k_is_its_syntax_error_alone() {
    let parse = ldh_syntax::check(
        "t.ldh",
        "game G { target: dmg, edition: 1, rom: 32 k }\nscene S {\n  wait 1\n}\nstart S\n",
    );
    assert!(!parse.errors().is_empty());
    let got: Vec<String> = ldh_check::check(&[parse])
        .diagnostics
        .iter()
        .map(|d| d.code.name().to_owned())
        .collect();
    assert!(!got.iter().any(|c| c == "D-ROM-LAYOUT"), "{got:#?}");
}

/// A save call only in a `test` block: the game never saves on the ROM,
/// yet D-SAVE-NEEDS-SRAM names the test's line.
#[test]
fn a_save_in_a_test_block_only() {
    let src = "game G { target: dmg, edition: 1 }\nscene S {\n  wait 1\n}\nstart S\ntest \"t\" {\n  tick 1\n  save(0)\n}\n";
    let got = one(src);
    eprintln!("{got:#?}");
    assert!(
        got.iter().any(|d| d.starts_with("D-SAVE-NEEDS-SRAM")),
        "{got:#?}"
    );
}

/// A user proc named `save`: its calls are the user's, not save memory's.
#[test]
fn a_user_proc_named_save_is_not_a_save() {
    let src = "game G { target: dmg, edition: 1, rom: 32k }\nvar x: u8 = 0\nproc save(n: u8) {\n  x = n\n}\nscene S {\n  save(1)\n  wait 1\n}\nstart S\n";
    let got = one(src);
    assert!(
        !got.iter().any(|d| d.starts_with("D-NO-SAVE-RAM")),
        "{got:#?}"
    );
}

/// The manifest in the second file only, the saved var in the first.
#[test]
fn a_manifest_in_the_second_file_rules_the_first() {
    let got = codes(&[
        (
            "a.ldh",
            "var best: u8 = 0 saved\nscene S {\n  wait 1\n}\nstart S\n",
        ),
        ("b.ldh", "game G { target: dmg, edition: 1, rom: 32k }\n"),
    ]);
    assert!(
        got.iter().any(|d| d.starts_with("D-NO-SAVE-RAM")),
        "{got:#?}"
    );
}

/// A save call in a fn's body, in a default, and as an expression.
#[test]
fn save_calls_anywhere_in_an_item_count() {
    for body in [
        "fn f() -> bool {\n  return has_save(0)\n}\nscene S {\n  wait 1\n}\nstart S\n",
        "scene S {\n  let ok = restore(0)\n  wait 1\n}\nstart S\n",
        "actor A {\n  on press a {\n    save(0)\n  }\n}\nscene S {\n  wait 1\n}\nstart S\n",
    ] {
        let src = format!("game G {{ target: dmg, edition: 1, rom: 32k }}\n{body}");
        let got = one(&src);
        assert!(
            got.iter().any(|d| d.starts_with("D-NO-SAVE-RAM")),
            "{body}: {got:#?}"
        );
    }
}

/// With no `game`, every kind of place that saves is found (the built-in
/// call's resolution is always `Builtin`, so save_ram.rs needs no arm for
/// a call with none).
#[test]
fn a_program_with_no_manifest_finds_every_kind_of_save_call() {
    for body in [
        "fn f() -> bool {\n  return has_save(0)\n}\nscene S {\n  wait 1\n}\nstart S\n",
        "scene S {\n  let ok = restore(0)\n  wait 1\n}\nstart S\n",
        "actor A {\n  on press a {\n    save(0)\n  }\n}\nscene S {\n  wait 1\n}\nstart S\n",
    ] {
        let got = one(body);
        assert!(
            got.iter().any(|d| d.starts_with("D-SAVE-NEEDS-SRAM")),
            "{body}: {got:#?}"
        );
    }
}

/// `edition: 1k` is D-UNKNOWN-EDITION once, as `edition: 2` is.
#[test]
fn kilobytes_in_edition_are_d_unknown_edition_once() {
    for value in ["1k", "2"] {
        let src = format!(
            "game G {{ target: dmg, edition: {value} }}\nscene S {{\n  wait 1\n}}\nstart S\n"
        );
        let got = one(&src);
        let n = got
            .iter()
            .filter(|d| d.starts_with("D-UNKNOWN-EDITION"))
            .count();
        assert_eq!(n, 1, "{value}: {got:#?}");
    }
}
