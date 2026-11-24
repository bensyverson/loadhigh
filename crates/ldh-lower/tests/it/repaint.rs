//! `repaint(m, x, y)` in the lowering: the statement `settile(m, x, y,
//! tile_at(m, x, y))` stands for, built from the same two ops with the
//! same refusals as a `settile` of the map, so the ROM's `settile` routines
//! run it and the oracle's repaint_rom.rs compares it with the interpreter.

use ldh_ir::lir::{self, Op, Operand};
use ldh_lower::LowerError;

use crate::support::lower_text;

const HEAD: &str = "game P { target: dmg, edition: 1 }\ntiles t (empty, coin)\n";

fn map(name: &str, storage: &str) -> String {
    format!("map {name} cell 8 {storage} legend {{ '.': empty, 'o': coin }} \"\"\"\no.\n\"\"\"\n")
}

fn ops(p: &lir::Program) -> Vec<&Op> {
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .chain(p.routines.iter().flat_map(|r| &r.blocks))
        .flat_map(|b| &b.ops)
        .collect()
}

fn refused(text: &str, why: &str) {
    match lower_text("p", text) {
        Err(LowerError::Unsupported { what, .. }) => assert!(what.contains(why), "{what}"),
        other => panic!("not refused for {why}: {other:?}"),
    }
}

/// The map-cell ops of the program, in order, as (word, map, cx, cy, tile
/// or result).
fn cell_ops(p: &lir::Program) -> Vec<(&'static str, Operand, Operand, Operand, Operand)> {
    ops(p)
        .into_iter()
        .filter_map(|op| match op {
            Op::TileAt { dst, map, cx, cy } => {
                Some(("TileAt", map.clone(), cx.clone(), cy.clone(), dst.clone()))
            }
            Op::SetTile {
                map, cx, cy, tile, ..
            } => Some(("SetTile", map.clone(), cx.clone(), cy.clone(), tile.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn a_repaint_reads_the_cell_then_sets_it_with_what_it_read() {
    for storage in ["ram", "edits 3"] {
        let src = format!(
            "{HEAD}{}scene S {{\n  map lv\n  repaint(lv, 1, 0)\n  loop {{ yield }}\n}}\nstart S\n",
            map("lv", storage)
        );
        let p = lower_text("p", &src).expect("lowers");
        let got = cell_ops(&p);
        let words: Vec<&str> = got.iter().map(|g| g.0).collect();
        assert_eq!(words, ["TileAt", "SetTile"], "{storage}");
        let (read, set) = (&got[0], &got[1]);
        // The same map and cell, and the byte read is the tile set.
        assert_eq!((&read.1, &read.2, &read.3), (&set.1, &set.2, &set.3));
        assert_eq!(read.4, set.4, "the tile read is the tile set");
    }
}

#[test]
fn a_repaint_costs_what_the_statement_it_stands_for_costs() {
    let lowered = |call: &str| {
        let src = format!(
            "{HEAD}{}scene S {{\n  map lv\n  {call}\n  loop {{ yield }}\n}}\nstart S\n",
            map("lv", "ram")
        );
        let p = lower_text("p", &src).expect("lowers");
        cell_ops(&p).len()
    };
    assert_eq!(
        lowered("repaint(lv, 1, 0)"),
        lowered("settile(lv, 1, 0, tile_at(lv, 1, 0))")
    );
}

#[test]
fn a_repaint_in_an_allow_tear_scene_opts_its_group_in() {
    for (tear, want) in [(" allow tear", true), ("", false)] {
        let src = format!(
            "{HEAD}{}scene S{tear} {{\n  map lv\n  repaint(lv, 1, 0)\n  loop {{ yield }}\n}}\nstart S\n",
            map("lv", "ram")
        );
        let p = lower_text("p", &src).expect("lowers");
        let got: Vec<bool> = ops(&p)
            .into_iter()
            .filter_map(|op| match op {
                Op::SetTile { allow_tear, .. } => Some(*allow_tear),
                _ => None,
            })
            .collect();
        assert_eq!(got, vec![want], "{tear}");
    }
}

#[test]
fn a_repaint_of_a_map_with_neither_ram_nor_edits_is_refused_as_a_settile_is() {
    let src = format!(
        "{HEAD}{}scene S {{\n  map lv\n  repaint(lv, 1, 0)\n  loop {{ yield }}\n}}\nstart S\n",
        map("lv", "")
    );
    refused(&src, "a `settile` on a map not named beside a `ram` map");
}

/// A handle beside a `ram` map the scene shows lowers, `repaint` as
/// `settile` (leaf DDhKVq; edits_maps.rs holds the refusals).
#[test]
fn a_repaint_through_a_handle_beside_a_ram_map_lowers() {
    let src = format!(
        "{HEAD}{}{}let MS: map[2] = [a, b]\nvar k: u8 = 0\nfn pick() -> map {{ return MS[k] }}\nscene S {{\n  map a\n  repaint(pick(), 0, 0)\n  loop {{ yield }}\n}}\nstart S\n",
        map("a", "ram"),
        map("b", "edits 2")
    );
    let p = lower_text("p", &src).expect("lowers");
    let words: Vec<&str> = cell_ops(&p).iter().map(|g| g.0).collect();
    assert_eq!(words, ["TileAt", "SetTile"]);
}

/// A `ram` map past the hardware map is the streamer's ring, and its cell
/// past the map's hardware columns is the shadow's alone until its line
/// comes in (leaf MbIu2X): `repaint` lowers as a `settile` does.
#[test]
fn a_repaint_past_the_hardware_map_of_a_streamed_ram_map_lowers() {
    let wide = ".".repeat(33);
    let src = format!(
        "{HEAD}map lv cell 8 ram legend {{ '.': empty, 'o': coin }} \"\"\"\n{wide}\n\"\"\"\nscene S {{\n  map lv\n  repaint(lv, 32, 0)\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let p = lower_text("p", &src).expect("lowers");
    let words: Vec<&str> = cell_ops(&p).iter().map(|g| g.0).collect();
    assert_eq!(words, ["TileAt", "SetTile"]);
}

/// A `ram` map the scene does not show has its shadow in another scene's
/// memory (run_scenes.rs ▸ ram_map_reach).
#[test]
fn a_repaint_of_a_ram_map_from_a_scene_that_does_not_show_it_is_refused() {
    let src = format!(
        "{HEAD}{}{}scene S {{\n  map a\n  repaint(b, 0, 0)\n  loop {{ yield }}\n}}\nscene T {{\n  map b\n  loop {{ yield }}\n}}\nstart S\n",
        map("a", "ram"),
        map("b", "ram")
    );
    refused(&src, "which does not show it");
}
