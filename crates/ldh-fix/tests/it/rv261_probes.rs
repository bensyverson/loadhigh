//! Review rv261's probes of the diagnostics audit's suggestions for text,
//! maps, budgets and assets (commit 2bba7ba0): the hoisted `let`, the
//! manifest edits, the legend pool and the HUD overlay in layouts their
//! tests do not try, and several suggestions applied together by `ldh fix
//! --all`. Red probes are ignored with the finding they show; green ones
//! pin what was found sound.

use ldh_diag::{Code, Severity};

use crate::support::{after, all, file, fix_one, suggested, suggestions_of};

/// The one-file game `text` after `ldh fix --all`.
fn fixed_all(text: &str) -> String {
    after(&fix_one(text, &all()), "a.ldh").to_owned()
}

/// The one-file game `text` after `ldh fix --all --only code`.
fn fixed_only(code: Code, text: &str) -> String {
    let options = ldh_fix::FixOptions {
        only: vec![code],
        all: true,
        ..ldh_fix::FixOptions::default()
    };
    after(&fix_one(text, &options), "a.ldh").to_owned()
}

/// The errors the one-file game `text` checks with.
fn errors(text: &str) -> Vec<String> {
    ldh_interp::check_game(&[file("a.ldh", text)], &ldh_check::CheckOptions::default())
        .expect("the target settles")
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

// ---- D-TEMPLATE-HOLE-NOT-ADDRESSABLE's hoist ----

/// A hole whose value an `if` expression's condition guards: `n / d` is
/// computed only where `d > 0`.
const GUARDED: &str = "var n: u8 = 6\nvar d: u8 = 0\nvar after: u8 = 0\nscene Main {\n  let msg = if d > 0 { \"{n / d}\" } else { \"none\" }\n  after = 1\n  await say msg\n}\nstart Main\n";

#[test]
fn rv261_f1_a_hole_in_an_if_branch_is_not_hoisted_out_of_its_guard() {
    // The hoist would go before the whole `let`, so `n / d` would run
    // whichever branch is taken: with d = 0 the fixed game would check
    // clean and stop at the division (04 §6). No suggestion is offered
    // (the checker's refusal stays, which the original probe's "checks
    // clean" expectation could not allow).
    assert_eq!(suggestions_of(Code::TemplateHoleNotAddressable, GUARDED), 0);
    let fixed = fixed_only(Code::TemplateHoleNotAddressable, GUARDED);
    assert_eq!(fixed, GUARDED);
}

#[test]
fn rv261_f1_a_hole_in_the_condition_of_an_if_is_still_hoisted() {
    let src = "var n: u8 = 6\nvar d: u8 = 1\nfn pick(t: text) -> bool { return true }\nscene Main {\n  let msg = if pick(\"{n / d}\") { \"a\" } else { \"b\" }\n  await say msg\n}\nstart Main\n";
    assert_eq!(suggestions_of(Code::TemplateHoleNotAddressable, src), 2);
}

#[test]
fn rv261_f1_a_hole_in_the_right_of_a_short_circuit_is_not_hoisted() {
    let src = "var n: u8 = 6\nvar d: u8 = 0\nfn pick(t: text) -> bool { return true }\nscene Main {\n  let ok = d > 0 && pick(\"{n / d}\")\n  let no = d == 0 || pick(\"{n / d}\")\n  wait 1\n}\nstart Main\n";
    assert_eq!(suggestions_of(Code::TemplateHoleNotAddressable, src), 0);
}

#[test]
fn rv261_f1_a_hole_in_the_left_of_a_short_circuit_is_still_hoisted() {
    let src = "var n: u8 = 6\nvar d: u8 = 1\nvar e: bool = true\nfn pick(t: text) -> bool { return true }\nscene Main {\n  let ok = pick(\"{n / d}\") && e\n  wait 1\n}\nstart Main\n";
    assert_eq!(suggestions_of(Code::TemplateHoleNotAddressable, src), 2);
}

#[test]
fn rv261_f1_a_hole_in_the_right_of_a_coalesce_is_not_hoisted() {
    let src = "var n: u8 = 6\nvar d: u8 = 0\nvar q: ring<text, 4>\nscene Main {\n  let msg = q.pop() ?? \"{n / d}\"\n  await say msg\n}\nstart Main\n";
    assert_eq!(suggestions_of(Code::TemplateHoleNotAddressable, src), 0);
}

#[test]
fn rv261_a_proc_in_a_hole_is_refused_before_any_hoist() {
    // A hoist moving an effect before another argument of the same call
    // would reorder it; a proc cannot stand in an expression, so no hole
    // holds an effect.
    let src = "var n: u8 = 0\nvar got: u8 = 9\nproc bump() -> u8 {\n  n += 1\n  return n\n}\nproc tell(k: u8, t: text) { got = k }\nscene Main {\n  tell(n, \"{bump() * 2}\")\n  loop { yield }\n}\n";
    assert!(
        errors(src)
            .iter()
            .any(|e| e.starts_with("D-PROC-IN-EXPRESSION")),
        "{:?}",
        errors(src)
    );
}

#[test]
fn rv261_two_templates_of_one_call_take_two_names_in_order() {
    let src = "var atk: u8 = 3\nvar seen: u8 = 0\nproc tell(a: text, b: text) { seen = 1 }\nscene Main {\n  tell(\"{atk * 2}\", \"{atk + 1}\")\n  loop { yield }\n}\n";
    let fixed = fixed_only(Code::TemplateHoleNotAddressable, src);
    assert!(errors(&fixed).is_empty(), "after --all:\n{fixed}");
    assert!(
        fixed.contains(
            "  let hole = atk * 2\n  let hole2 = atk + 1\n  tell(\"{hole}\", \"{hole2}\")"
        ),
        "after --all:\n{fixed}"
    );
}

#[test]
fn rv261_a_statement_after_a_semicolon_takes_no_hoist() {
    let src = "var atk: u8 = 3\nvar x: u8 = 0\nscene Main {\n  x = 1; let msg = \"{atk * 2}\"\n  await say msg\n}\n";
    assert_eq!(suggestions_of(Code::TemplateHoleNotAddressable, src), 0);
}

#[test]
fn rv261_a_one_line_block_takes_no_hoist() {
    let src = "var atk: u8 = 3\nscene Main {\n  if atk > 1 { let msg = \"{atk * 2}\" }\n  loop { yield }\n}\n";
    assert_eq!(suggestions_of(Code::TemplateHoleNotAddressable, src), 0);
}

#[test]
fn rv261_a_hoist_inside_a_loop_body_stays_in_the_loop() {
    let src = "var atk: u8 = 3\nscene Main {\n  loop {\n    atk += 1\n    let msg = \"{atk * 2}\"\n    await say msg\n  }\n}\n";
    let fixed = suggested(Code::TemplateHoleNotAddressable, src);
    assert!(
        fixed.contains("    atk += 1\n    let hole = atk * 2\n    let msg"),
        "after --all:\n{fixed}"
    );
}

#[test]
fn rv261_two_hoists_in_one_block_take_two_names() {
    let src = "var atk: u8 = 3\nscene Main {\n  let a = \"{atk * 2}\"\n  let b = \"{atk + 1}\"\n  await say a\n  await say b\n}\n";
    let fixed = suggested(Code::TemplateHoleNotAddressable, src);
    assert!(
        fixed.contains("let hole = atk * 2") && fixed.contains("let hole2 = atk + 1"),
        "after --all:\n{fixed}"
    );
}

#[test]
fn rv261_a_hoist_in_a_crlf_file_checks() {
    let src = "var atk: u8 = 3\r\nscene Main {\r\n  let msg = \"Hit for {atk * 2}!\"\r\n  await say msg\r\n}\r\n";
    let fixed = fixed_only(Code::TemplateHoleNotAddressable, src);
    assert!(errors(&fixed).is_empty(), "after --all:\n{fixed:?}");
    assert!(fixed.contains("{hole}"), "after --all:\n{fixed:?}");
}

#[test]
fn rv261_a_hoist_does_not_shadow_a_name_of_another_file() {
    // fresh_name reads this file's words alone; a `hole` declared in b.ldh
    // is shadowed by the hoisted local. Pinned: the fixed game checks with
    // no error.
    let a = "scene Main {\n  let msg = \"{atk * 2}\"\n  await say msg\n}\n";
    let b = "var atk: u8 = 3\nvar hole: u8 = 1\n";
    let sources = [file("a.ldh", a), file("b.ldh", b)];
    let r = ldh_fix::fix(&sources, &all()).expect("the target settles");
    let fixed = after(&r, "a.ldh");
    let checked = ldh_interp::check_game(
        &[file("a.ldh", fixed), file("b.ldh", b)],
        &ldh_check::CheckOptions::default(),
    )
    .expect("the target settles");
    let errs: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| d.code.name())
        .collect();
    assert!(errs.is_empty(), "after --all:\n{fixed}\n{errs:?}");
}

// ---- D-HOLE-ROW-UNNAMED at 256 and 257 rows ----

fn rows_table(n: usize) -> String {
    let mut s = String::from("record R { hp: u8 }\ntable cs: R (hp) {\n  BAT: 3\n");
    for _ in 1..n {
        s.push_str("  4\n");
    }
    s.push_str("}\nproc show(r: cs.Row) { text \"{r}\" at (0, 0) }\nscene Main { show(cs.BAT) }\n");
    s
}

#[test]
fn rv261_a_table_of_256_rows_casts_to_u8() {
    let fixed = suggested(Code::HoleRowUnnamed, &rows_table(256));
    assert!(
        fixed.contains("{r as u8}"),
        "{}",
        &fixed[fixed.len() - 120..]
    );
}

#[test]
fn rv261_a_table_of_257_rows_casts_to_u16() {
    let fixed = suggested(Code::HoleRowUnnamed, &rows_table(257));
    assert!(
        fixed.contains("{r as u16}"),
        "{}",
        &fixed[fixed.len() - 120..]
    );
}

// ---- D-BLIT-OUTSIDE-MAP ----

#[test]
fn rv261_a_blit_past_the_maps_last_row_starts_at_the_last_row_that_fits() {
    let src = "picture tall 16x144 from \"tall.png\"\nscene Main { blit(tall, 0, 20) }\n";
    assert_eq!(
        suggested(Code::BlitOutsideMap, src),
        "picture tall 16x144 from \"tall.png\"\nscene Main { blit(tall, 0, 14) }\n"
    );
}

#[test]
fn rv261_a_blit_at_the_last_start_is_not_refused() {
    let src = "picture full 160x16 from \"full.png\"\nscene Main { blit(full, 12, 0) }\n";
    assert!(errors(src).is_empty(), "{:?}", errors(src));
}

// ---- D-FIXED-ROW-UNDECLARED's overlay ----

#[test]
fn rv261_two_undeclared_rows_take_one_overlay() {
    let src = "scene Stage {\n  hud top 1\n  text \"HI\" at (0, 9) on fixed\n  text \"LO\" at (0, 12) on fixed\n  loop { yield }\n}\nstart Stage\n";
    let fixed = fixed_only(Code::FixedRowUndeclared, src);
    assert_eq!(fixed.matches("overlay").count(), 1, "after --all:\n{fixed}");
    let errs: Vec<_> = errors(&fixed)
        .into_iter()
        .filter(|e| !e.starts_with("D-FIXED-ROW-UNDECLARED"))
        .collect();
    assert!(errs.is_empty(), "after --all:\n{fixed}\n{errs:?}");
}

// ---- D-NO-SAVE-RAM and D-SAVE-NEEDS-SRAM in the manifest ----

const SAVES: &str = "var best: u8 = 0 saved\n";

#[test]
fn rv261_rom_first_with_sram_is_deleted_with_its_comma() {
    let src = format!("game Toy {{ rom: 32k, target: dmg, edition: 1, sram: 8192 }}\n{SAVES}");
    assert_eq!(
        suggested(Code::NoSaveRam, &src),
        format!("game Toy {{ target: dmg, edition: 1, sram: 8192 }}\n{SAVES}")
    );
}

#[test]
fn rv261_rom_last_with_a_trailing_comma_is_deleted() {
    let src = format!("game Toy {{ target: dmg, edition: 1, sram: 8192, rom: 32k, }}\n{SAVES}");
    let fixed = suggested(Code::NoSaveRam, &src);
    assert!(!fixed.contains("rom"), "{fixed}");
}

#[test]
fn rv261_rom_on_its_own_line_is_deleted() {
    let src = format!(
        "game Toy {{\n  target: dmg,\n  edition: 1,\n  sram: 8192,\n  rom: 32k\n}}\n{SAVES}"
    );
    assert_eq!(
        suggested(Code::NoSaveRam, &src),
        format!("game Toy {{\n  target: dmg,\n  edition: 1,\n  sram: 8192\n}}\n{SAVES}")
    );
}

#[test]
fn rv261_rom_with_a_comment_after_its_comma_is_deleted() {
    let src = format!(
        "game Toy {{\n  target: dmg,\n  rom: 32k, // no mapper\n  edition: 1,\n  sram: 8192\n}}\n{SAVES}"
    );
    let fixed = suggested(Code::NoSaveRam, &src);
    assert!(!fixed.contains("rom:"), "{fixed}");
}

#[test]
fn rv261_rom_as_the_only_field_becomes_sram() {
    let src = format!("game Toy {{ rom: 32k }}\n{SAVES}");
    assert_eq!(
        suggested(Code::NoSaveRam, &src),
        format!("game Toy {{ sram: 8192 }}\n{SAVES}")
    );
}

#[test]
fn rv261_fields_on_lines_of_their_own_with_no_commas() {
    // Catalog: D-NO-SAVE-RAM `Always`, and board_edit needs a comma
    // beside `rom: 32k`: a manifest's fields take commas, so a layout
    // without one never reaches it.
    let src = format!("game Toy {{\n  target: dmg\n  sram: 8192\n  rom: 32k\n}}\n{SAVES}");
    assert!(
        errors(&src).iter().any(|e| e.starts_with("D-SYNTAX")),
        "{:?}",
        errors(&src)
    );
}

#[test]
fn rv261_sram_after_a_trailing_comma() {
    let src = format!("game Hi {{ target: dmg, edition: 1, }}\n{SAVES}");
    let fixed = suggested(Code::SaveNeedsSram, &src);
    assert!(fixed.contains("sram: 8192"), "{fixed}");
}

#[test]
fn rv261_sram_after_a_last_field_with_a_comment() {
    let src = format!("game Hi {{\n  target: dmg,\n  edition: 1 // first\n}}\n{SAVES}");
    let fixed = suggested(Code::SaveNeedsSram, &src);
    assert!(fixed.contains("edition: 1, sram: 8192 // first"), "{fixed}");
}

// ---- D-LEGEND-SPAWN-SINGLE's pool ----

#[test]
fn rv261_f2_a_legend_spawn_is_not_sent_into_a_pool_too_small_for_its_cells() {
    // pool_of takes the kind's first pool by name, whatever its slots:
    // with 2 slots for 3 cells, a cell still makes nothing, the silent
    // loss D-LEGEND-SPAWN-SINGLE exists to refuse, and the fixed game
    // checks clean, so --all trades the diagnostic for the same defect.
    let src = "tiles ts (empty)\nmap field cell 8 legend { '.': empty, '@': empty spawn Dot } \"\"\"@.@.@\"\"\"\nactor Dot 8x8 {\n  wait 99\n}\npool spots: Dot[2]\n";
    let fixed = fixed_only(Code::LegendSpawnSingle, src);
    assert!(
        !errors(&fixed).is_empty() || !fixed.contains("in spots"),
        "after --all, a 2-slot pool for 3 cells checks clean:\n{fixed}"
    );
}

#[test]
fn rv261_f2_two_maps_sized_by_the_first_do_not_lose_the_second_maps_cells() {
    // Both maps' suggestions declare `pool dots` at the file's end, so
    // one --all run takes map a's (Dot[2]) and skips map b's; the next run
    // finds `dots` declared and sends map b's 3 cells into its 2 slots,
    // which checks clean.
    let src = "tiles ts (empty)\nmap a cell 8 legend { '.': empty, '@': empty spawn Dot } \"\"\"@.@\"\"\"\nmap b cell 8 legend { '.': empty, '@': empty spawn Dot } \"\"\"@.@.@\"\"\"\nactor Dot 8x8 {\n  wait 99\n}\n";
    let once = fixed_only(Code::LegendSpawnSingle, src);
    let twice = fixed_only(Code::LegendSpawnSingle, &once);
    assert!(
        !errors(&twice).is_empty() || !twice.contains("pool dots: Dot[2]\n"),
        "after two --all runs, 3 cells spawn into 2 slots and check clean:\n{twice}"
    );
}

const TWO_DOTS: &str = "tiles ts (empty)\nmap field cell 8 legend { '.': empty, '@': empty spawn Dot } \"\"\"@.@\"\"\"\nactor Dot 8x8 {\n  wait 99\n}\n";

#[test]
fn rv261_f2_a_pool_that_holds_the_cells_is_still_offered() {
    let src = format!("{TWO_DOTS}pool spots: Dot[2]\n");
    let fixed = fixed_only(Code::LegendSpawnSingle, &src);
    assert!(fixed.contains("spawn Dot in spots"), "{fixed}");
    assert!(errors(&fixed).is_empty(), "{fixed}\n{:?}", errors(&fixed));
}

#[test]
fn rv261_f2_a_pool_already_used_by_another_map_counts_its_cells() {
    // spots holds 3: map b's 2 cells already take 2 of them, and map a's 2
    // would need 4 in all.
    let src = "tiles ts (empty)\nmap a cell 8 legend { '.': empty, '@': empty spawn Dot } \"\"\"@.@\"\"\"\nmap b cell 8 legend { '.': empty, '@': empty spawn Dot in spots } \"\"\"@.@\"\"\"\nactor Dot 8x8 {\n  wait 99\n}\npool spots: Dot[3]\n";
    let fixed = fixed_only(Code::LegendSpawnSingle, src);
    assert!(
        !fixed.contains("map a cell 8 legend { '.': empty, '@': empty spawn Dot in spots"),
        "{fixed}"
    );
}

#[test]
fn rv261_f2_two_maps_that_each_need_a_pool_size_it_by_both() {
    let src = "tiles ts (empty)\nmap a cell 8 legend { '.': empty, '@': empty spawn Dot } \"\"\"@.@\"\"\"\nmap b cell 8 legend { '.': empty, '@': empty spawn Dot } \"\"\"@.@.@\"\"\"\nactor Dot 8x8 {\n  wait 99\n}\n";
    let once = fixed_only(Code::LegendSpawnSingle, src);
    assert!(once.contains("pool dots: Dot[5]\n"), "{once}");
    let twice = fixed_only(Code::LegendSpawnSingle, &once);
    assert!(errors(&twice).is_empty(), "{twice}\n{:?}", errors(&twice));
    assert_eq!(twice.matches("pool dots").count(), 1, "{twice}");
}

#[test]
fn rv261_f2_a_map_with_one_cell_is_not_counted() {
    let src = "tiles ts (empty)\nmap a cell 8 legend { '.': empty, '@': empty spawn Dot } \"\"\"@.@\"\"\"\nmap b cell 8 legend { '.': empty, '@': empty spawn Dot } \"\"\"@..\"\"\"\nactor Dot 8x8 {\n  wait 99\n}\n";
    let fixed = fixed_only(Code::LegendSpawnSingle, src);
    assert!(fixed.contains("pool dots: Dot[2]\n"), "{fixed}");
}

#[test]
fn rv261_f2_maps_in_two_files_get_no_new_pool() {
    let a = "tiles ts (empty)\nmap a cell 8 legend { '.': empty, '@': empty spawn Dot } \"\"\"@.@\"\"\"\nactor Dot 8x8 {\n  wait 99\n}\n";
    let b = "map b cell 8 legend { '.': empty, '@': empty spawn Dot } \"\"\"@.@\"\"\"\n";
    let sources = [file("a.ldh", a), file("b.ldh", b)];
    let options = ldh_fix::FixOptions {
        only: vec![Code::LegendSpawnSingle],
        all: true,
        ..ldh_fix::FixOptions::default()
    };
    let r = ldh_fix::fix(&sources, &options).expect("the target settles");
    assert!(!after(&r, "a.ldh").contains("pool dots"));
    assert!(!after(&r, "b.ldh").contains("pool dots"));
}

// ---- cut and has_save wraps ----

#[test]
fn rv261_a_write_spanning_two_lines_takes_no_cut() {
    let src = "picture title 160x144 from \"title.png\"\nscene Play {\n  wait press a\n  blit(title,\n    0, 0)\n}\n";
    assert_eq!(suggestions_of(Code::WritesExceedBudget, src), 0);
}

#[test]
fn rv261_a_restore_whose_result_is_bound_takes_no_wrap() {
    let src = "game G { target: dmg, edition: 1, sram: 8192 }\nvar best: u8 = 0 saved\nvar ok: bool = false\nscene Title {\n  let r = restore(0)\n  ok = r\n  wait 1\n}\nstart Title\n";
    let lints = ldh_lint::lint_sources(
        &[file("a.ldh", src)],
        None,
        &ldh_lint::LintOptions::default(),
    )
    .expect("the target settles");
    let n: usize = lints
        .diagnostics
        .iter()
        .filter(|d| d.code == Code::SaveWithoutHas)
        .map(|d| d.suggestions.len())
        .sum();
    assert_eq!(n, 0);
}

// ---- several codes in one --all ----

#[test]
fn rv261_several_suggestions_in_one_run_check_clean() {
    let src = "var atk: u8 = 3\nsprite runner 16x16 (a, b) {\n  go: [b, a]\n}\npicture full 160x16 from \"full.png\"\nscene Main {\n  let msg = \"{atk * 2}\"\n  blit(full, 13, 0)\n  await say msg\n}\n";
    let fixed = fixed_all(src);
    assert!(
        errors(&fixed).is_empty(),
        "after --all:\n{fixed}\n{:?}",
        errors(&fixed)
    );
    assert!(fixed.contains("every 8"), "{fixed}");
    assert!(fixed.contains("blit(full, 12, 0)"), "{fixed}");
    assert!(fixed.contains("let hole = atk * 2"), "{fixed}");
}
