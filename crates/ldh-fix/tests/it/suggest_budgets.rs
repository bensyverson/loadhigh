//! The suggestions of the diagnostics audit ▸ Part 1 §10, Budgets,
//! cartridge and saving: each spends a budget or changes what the game
//! does, so each is a suggestion (rulings ▸ Hundred-twenty-first round 4),
//! left by plain `ldh fix`, applied by `--all`, and the game then checks
//! (and lints) without its code.

use ldh_diag::Code;

use crate::support::{suggested, suggestions_of};

#[test]
fn a_write_past_the_budget_moves_into_a_cut() {
    let src = "picture title 160x144 from \"title.png\"\nscene Play {\n  wait press a\n  blit(title, 0, 0)\n}\n";
    assert_eq!(
        suggested(Code::WritesExceedBudget, src),
        "picture title 160x144 from \"title.png\"\nscene Play {\n  wait press a\n  cut { blit(title, 0, 0) }\n}\n"
    );
}

#[test]
fn an_sram_size_no_cartridge_offers_rounds_up() {
    let src = "game Quest { target: dmg, edition: 1, sram: 8000 }\n";
    assert_eq!(
        suggested(Code::SramSize, src),
        "game Quest { target: dmg, edition: 1, sram: 8192 }\n"
    );
    let mid = "game Quest { target: dmg, edition: 1, sram: 9000 }\n";
    assert_eq!(
        suggested(Code::SramSize, mid),
        "game Quest { target: dmg, edition: 1, sram: 32768 }\n"
    );
}

#[test]
fn an_sram_size_past_the_largest_takes_no_edit() {
    let src = "game Quest { target: dmg, edition: 1, sram: 40000 }\n";
    assert_eq!(suggestions_of(Code::SramSize, src), 0);
}

#[test]
fn saving_on_a_32k_board_asks_for_save_ram_in_its_place() {
    let src = "game Toy { target: dmg, edition: 1, rom: 32k }\nvar best: u8 = 0 saved\n";
    assert_eq!(
        suggested(Code::NoSaveRam, src),
        "game Toy { target: dmg, edition: 1, sram: 8192 }\nvar best: u8 = 0 saved\n"
    );
}

#[test]
fn a_32k_board_with_sram_drops_the_rom_line() {
    let src =
        "game Toy { target: dmg, edition: 1, rom: 32k, sram: 8192 }\nvar best: u8 = 0 saved\n";
    assert_eq!(
        suggested(Code::NoSaveRam, src),
        "game Toy { target: dmg, edition: 1, sram: 8192 }\nvar best: u8 = 0 saved\n"
    );
}

#[test]
fn a_game_that_saves_declares_8_kib_of_save_ram() {
    let src = "game Hi { target: dmg, edition: 1 }\nvar best: u16 = 0 saved\n";
    assert_eq!(
        suggested(Code::SaveNeedsSram, src),
        "game Hi { target: dmg, edition: 1, sram: 8192 }\nvar best: u16 = 0 saved\n"
    );
}

#[test]
fn a_program_with_no_game_takes_no_edit() {
    let src = "var best: u16 = 0 saved\n";
    assert_eq!(suggestions_of(Code::SaveNeedsSram, src), 0);
}

const HEAD: &str = "sprite ship 16x16 (a)
sprite dot 8x8 (a)
actor Ship 16x16 sprite ship {}
actor Guard 16x16 sprite ship {}
actor Shot 8x8 sprite dot {}
pool guards: Guard[18]
pool shots: Shot[16]
";

#[test]
fn a_scene_past_the_object_table_cycles_its_sprites() {
    let body = "  spawn Ship(pos: (1, 1))\n  spawn Guard() in guards else { return }\n  spawn Shot() in shots else { return }\n";
    let src = format!("{HEAD}scene Stage {{\n{body}}}\nstart Stage\n");
    assert_eq!(
        suggested(Code::OamOversubscribed, &src),
        format!("{HEAD}scene Stage {{\n  sprites cycle\n{body}}}\nstart Stage\n")
    );
}

const SAVING: &str = "game G { target: dmg, edition: 1, sram: 8192 }\nvar best: u8 = 0 saved\n";

#[test]
fn an_unguarded_restore_is_wrapped_in_its_test() {
    let src = format!("{SAVING}scene Title {{\n  restore(0)\n  wait 1\n}}\nstart Title\n");
    assert_eq!(
        suggested(Code::SaveWithoutHas, &src),
        format!(
            "{SAVING}scene Title {{\n  if has_save(0) {{ restore(0) }}\n  wait 1\n}}\nstart Title\n"
        )
    );
}
