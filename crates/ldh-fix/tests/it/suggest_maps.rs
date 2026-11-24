//! The suggestions of the diagnostics audit ▸ Part 1 §9, Maps, tiles,
//! raster and the screen: each is left by plain `ldh fix`, applied by
//! `--all`, and the game then checks without its code.

use ldh_diag::Code;

use crate::support::suggested;

const TILES: &str = "tiles ts from \"t.png\" (empty, a, b, c, d, e)\n";

#[test]
fn unequal_animtiles_lists_are_written_out_to_a_common_length() {
    let src = format!("{TILES}animtiles fall (a, b) (c, d, e) every 4\n");
    assert_eq!(
        suggested(Code::AnimtilesUnequalLists, &src),
        format!("{TILES}animtiles fall (a, b, a, b, a, b) (c, d, e, c, d, e) every 4\n")
    );
}

#[test]
fn every_list_steps_to_the_common_length() {
    let tiles = "tiles ts from \"t.png\" (empty, a, b, c, d, e, f, g)\n";
    let src = format!("{tiles}animtiles fall (a, b) (c, d) (e, f, g) every 4\n");
    assert_eq!(
        suggested(Code::AnimtilesUnequalLists, &src),
        format!(
            "{tiles}animtiles fall (a, b, a, b, a, b) (c, d, c, d, c, d) (e, f, g, e, f, g) every 4\n"
        )
    );
}

#[test]
fn a_legend_spawn_on_many_cells_spawns_into_a_new_pool() {
    let src = "tiles ts (empty)\nmap field cell 8 legend { '.': empty, '@': empty spawn Dot } \"\"\"@.@.@\"\"\"\nactor Dot 8x8 {\n  wait 99\n}\n";
    assert_eq!(
        suggested(Code::LegendSpawnSingle, src),
        "tiles ts (empty)\nmap field cell 8 legend { '.': empty, '@': empty spawn Dot in dots } \"\"\"@.@.@\"\"\"\nactor Dot 8x8 {\n  wait 99\n}\npool dots: Dot[3]\n"
    );
}

#[test]
fn a_legend_spawn_takes_the_kinds_declared_pool() {
    let src = "tiles ts (empty)\nmap field cell 8 legend { '.': empty, '@': empty spawn Dot } \"\"\"@.@.@\"\"\"\nactor Dot 8x8 {\n  wait 99\n}\npool spots: Dot[4]\n";
    assert_eq!(
        suggested(Code::LegendSpawnSingle, src),
        src.replace("spawn Dot }", "spawn Dot in spots }")
    );
}

#[test]
fn a_new_pool_takes_a_name_the_game_does_not_use() {
    let src = "tiles ts (empty)\nmap field cell 8 legend { '.': empty, '@': empty spawn Dot } \"\"\"@.@.@\"\"\"\nactor Dot 8x8 {\n  wait 99\n}\nvar dots: u8 = 0\n";
    assert_eq!(
        suggested(Code::LegendSpawnSingle, src),
        format!(
            "{}pool dot_pool: Dot[3]\n",
            src.replace("spawn Dot }", "spawn Dot in dot_pool }")
        )
    );
}
