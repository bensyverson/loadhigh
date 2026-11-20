//! Rulings ▸ Eighty-fourth round 6 and Eighty-fifth round 1 (leaf U88aro):
//! `rom: 32k` in the `game` manifest asks for a plain 32 KB cartridge with
//! no mapper; leaving it out builds for MBC5. Any other value is
//! D-ROM-LAYOUT. A 32 KB cartridge has no save RAM, so under `rom: 32k`
//! an `sram:`, a `saved` var and a call of `save`, `restore` or `has_save`
//! are D-NO-SAVE-RAM, each at its own place, in whichever file holds it.

use ldh_diag::Diagnostic;
use ldh_target::RomLayout;

fn checked_files(files: &[(&str, &str)]) -> Vec<Diagnostic> {
    let parses: Vec<_> = files
        .iter()
        .map(|(name, src)| {
            let p = ldh_syntax::check(name, src);
            assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
            p
        })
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

fn all(src: &str) -> Vec<String> {
    render(&checked_files(&[("t.ldh", src)]))
}

const BODY: &str = "scene S {\n  wait 1\n}\nstart S\n";

fn layout(src: &str) -> RomLayout {
    let parses = [ldh_syntax::check("t.ldh", src)];
    let checked = ldh_check::check(&parses);
    checked
        .runnable()
        .unwrap_or_else(|| panic!("not runnable: {:?}", render(&checked.diagnostics)))
        .game
        .as_ref()
        .expect("a manifest")
        .rom
}

#[test]
fn rom_32k_checks_clean_and_reaches_the_typed_ast() {
    let src = format!("game G {{ target: dmg, edition: 1, rom: 32k }}\n{BODY}");
    assert_eq!(all(&src), Vec::<String>::new());
    assert_eq!(layout(&src), RomLayout::Plain32k);
}

#[test]
fn no_rom_setting_is_mbc5() {
    let src = format!("game G {{ target: dmg, edition: 1 }}\n{BODY}");
    assert_eq!(layout(&src), RomLayout::Mbc5);
}

#[test]
fn the_typed_ast_prints_the_setting() {
    let src = format!("game G {{ target: dmg, edition: 1, rom: 32k }}\n{BODY}");
    let parses = [ldh_syntax::check("t.ldh", &src)];
    let checked = ldh_check::check(&parses);
    let printed = ldh_ir::ast::Printer::new(checked.runnable().unwrap()).program();
    assert!(
        printed.contains("game G { target: dmg, edition: 1, rom: 32k }"),
        "{printed}"
    );
}

#[test]
fn any_other_rom_value_is_refused_at_the_value() {
    for (value, col) in [("64k", 40), ("32768", 40), ("mbc5", 40), ("true", 40)] {
        let src = format!("game G {{ target: dmg, edition: 1, rom: {value} }}\n{BODY}");
        assert_eq!(
            all(&src),
            vec![format!(
                "D-ROM-LAYOUT: rom: {value} is no layout a dmg cartridge offers | write rom: 32k for 32 KB with no mapper, or leave rom: out for MBC5 t.ldh:1:{col}"
            )],
            "rom: {value}"
        );
    }
}

#[test]
fn rom_written_twice_is_refused_at_the_later_one() {
    let src = format!("game G {{ target: dmg, edition: 1, rom: 32k, rom: 32k }}\n{BODY}");
    let got = all(&src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("D-MEMBER-TWICE: rom is named twice"),
        "{got:#?}"
    );
}

#[test]
fn sram_under_rom_32k_is_refused_at_its_value() {
    let src = format!("game G {{ target: dmg, edition: 1, rom: 32k, sram: 8192 }}\n{BODY}");
    assert_eq!(
        all(&src),
        vec![
            "D-NO-SAVE-RAM: sram: 8192 asks for save RAM, which a rom: 32k cartridge has none of | delete rom: 32k to build for MBC5, which can carry save RAM, or save nothing t.ldh:1:51"
        ]
    );
}

#[test]
fn sram_under_mbc5_stays_legal() {
    let src =
        format!("game G {{ target: dmg, edition: 1, sram: 8192 }}\nvar best: u8 = 0 saved\n{BODY}");
    assert_eq!(all(&src), Vec::<String>::new());
}

#[test]
fn a_saved_var_under_rom_32k_is_refused_at_its_name() {
    let src =
        format!("game G {{ target: dmg, edition: 1, rom: 32k }}\nvar best: u8 = 0 saved\n{BODY}");
    assert_eq!(
        all(&src),
        vec![
            "D-NO-SAVE-RAM: var best is saved, but a rom: 32k cartridge has no save RAM | delete rom: 32k to build for MBC5, which can carry save RAM, or save nothing t.ldh:2:5"
        ]
    );
}

/// The manifest is the program's, wherever the `var` is.
#[test]
fn a_saved_var_in_another_file_is_refused_too() {
    let got = render(&checked_files(&[
        (
            "main.ldh",
            &format!("game G {{ target: dmg, edition: 1, rom: 32k }}\n{BODY}"),
        ),
        ("more.ldh", "var best: u8 = 0 saved\n"),
    ]));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("D-NO-SAVE-RAM: var best is saved") && got[0].ends_with("more.ldh:1:5"),
        "{got:#?}"
    );
}

#[test]
fn a_save_call_under_rom_32k_is_refused_at_the_call() {
    let src = "game G { target: dmg, edition: 1, rom: 32k }\nscene S {\n  if has_save(0) {\n    let ok = restore(0)\n  }\n  wait 1\n  save(0)\n}\nstart S\n";
    let got = all(src);
    let want = |call: &str, at: &str| {
        format!(
            "D-NO-SAVE-RAM: {call} reads or writes save RAM, which a rom: 32k cartridge has none of | delete rom: 32k to build for MBC5, which can carry save RAM, or save nothing t.ldh:{at}"
        )
    };
    assert_eq!(
        got,
        vec![
            want("has_save(0)", "3:6"),
            want("restore(0)", "4:14"),
            want("save(0)", "7:3"),
        ]
    );
}

/// A user proc named like a built-in is D-SHADOWS-BUILTIN, not a save;
/// a plain `var` is not saved.
#[test]
fn a_plain_var_under_rom_32k_is_legal() {
    let src = format!("game G {{ target: dmg, edition: 1, rom: 32k }}\nvar best: u8 = 0\n{BODY}");
    assert_eq!(all(&src), Vec::<String>::new());
}

/// `8k` now lexes, so `sram: 8k` is judged by the checker: it is no byte
/// count (rv15 H1's syntax error is gone; forty_second_round.rs keeps a
/// value the parser stops inside).
#[test]
fn sram_8k_is_no_size() {
    let src = "game G { target: dmg, edition: 1, sram: 8k }\n";
    assert_eq!(
        all(src),
        vec![
            "D-SRAM-SIZE: sram: 8k is no size a dmg cartridge offers | write sram: 8192 (8 KiB) or sram: 32768 (32 KiB) t.ldh:1:41"
        ]
    );
}

/// Ben's ruling on question 733 (rulings ▸ Hundred-second round 1): a
/// game that saves declares its save RAM, so the header always names what
/// the program asked for. One D-SAVE-NEEDS-SRAM per program, at the
/// manifest's name, naming the first place that saves.
#[test]
fn a_saved_var_with_no_sram_is_refused_at_the_manifest() {
    let src = format!(
        "game G {{ target: dmg, edition: 1 }}\n{BODY}var best: u8 = 0 saved\nvar runs: u8 = 0 saved\n"
    );
    assert_eq!(
        all(&src),
        vec![
            "D-SAVE-NEEDS-SRAM: game G saves at :6 but declares no sram: | declare save RAM in a game block: sram: 8192 for 8 KiB, or 32768 t.ldh:1:6"
        ]
    );
}

#[test]
fn a_save_call_with_no_sram_is_refused_too() {
    let src = "game G { target: dmg, edition: 1 }\nscene S {\n  wait 1\n  if has_save(0) {\n    let ok = restore(0)\n  }\n}\nstart S\n";
    assert_eq!(
        all(src),
        vec![
            "D-SAVE-NEEDS-SRAM: game G saves at :4 but declares no sram: | declare save RAM in a game block: sram: 8192 for 8 KiB, or 32768 t.ldh:1:6"
        ]
    );
}

#[test]
fn a_save_in_another_file_is_named_by_its_file() {
    let got = render(&checked_files(&[
        (
            "main.ldh",
            &format!("game G {{ target: dmg, edition: 1 }}\n{BODY}"),
        ),
        ("more.ldh", "var best: u8 = 0 saved\n"),
    ]));
    assert_eq!(
        got,
        vec![
            "D-SAVE-NEEDS-SRAM: game G saves at more.ldh:1 but declares no sram: | declare save RAM in a game block: sram: 8192 for 8 KiB, or 32768 main.ldh:1:6"
        ]
    );
}

/// Under `rom: 32k` the cause is the board, D-NO-SAVE-RAM's, alone.
#[test]
fn rom_32k_gives_no_second_diagnostic() {
    let src =
        format!("game G {{ target: dmg, edition: 1, rom: 32k }}\nvar best: u8 = 0 saved\n{BODY}");
    let got = all(&src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].starts_with("D-NO-SAVE-RAM"), "{got:#?}");
}
