//! Leaf KyXAi0: background tile slots by scene (04 §7 ▸ Tile data under
//! `seamless`; 06 ▸ Memory layout ▸ VRAM, Revision 1929). The shared
//! function [`ldh_ir::tile_slots::place`] numbers each tileset's slots,
//! says which tilesets each scene holds and gives each pair of scenes a
//! seamless change can join its stream set; the lowering and the
//! interpreter both read it. Resident while the tilesets total 255 tiles
//! or fewer, scoped to scenes past that.

use ldh_ir::tile_slots::{self, SlotError, TileSlots};

const GAME: &str = "game G { target: dmg, edition: 1 }\n";

/// `tiles NAME (k0 .. k{n-1})` and `map m_NAME` of it, drawn `cell` pixels.
fn tileset(name: &str, kinds: usize, cell: u8) -> String {
    let names: Vec<String> = (0..kinds).map(|k| format!("{name}_{k}")).collect();
    format!(
        "tiles {name} ({})\nmap m_{name} cell {cell} legend {{ '.': {name}_0 }} \"\"\"\n.\n\"\"\"\n",
        names.join(", ")
    )
}

/// `scene S { map m_T ... }`, going on to `next` by a seamless goto.
fn scene(name: &str, map: &str, next: Option<&str>) -> String {
    let go = next.map_or(String::new(), |n| {
        format!("  wait 3\n  goto {n} seamless fade 4\n")
    });
    format!("scene {name} {{\n  map {map}\n{go}  loop {{ yield }}\n}}\n")
}

fn slots(text: &str, base: usize) -> Result<TileSlots, SlotError> {
    let parses = Box::leak(Box::new(vec![ldh_syntax::check("p.ldh", text)]));
    let c = ldh_check::check(parses);
    assert!(c.runnable().is_some(), "{:?}", c.diagnostics);
    tile_slots::place(c.runnable().unwrap(), base)
}

/// Scenes A, B and C, each its own tileset of `kinds` kinds, A to B and
/// B to C by `goto seamless fade 4`.
fn three(kinds: usize) -> String {
    format!(
        "{GAME}{}{}{}{}{}{}start A\n",
        tileset("ta", kinds, 8),
        tileset("tb", kinds, 8),
        tileset("tc", kinds, 8),
        scene("A", "m_ta", Some("B")),
        scene("B", "m_tb", Some("C")),
        scene("C", "m_tc", None),
    )
}

#[test]
fn three_scenes_of_200_tiles_are_scoped_and_overlap_in_the_same_slots() {
    let s = slots(&three(200), 1).expect("places");
    assert!(s.scoped);
    assert_eq!(s.sets.len(), 3);
    assert!(s.sets.iter().all(|x| x.offset == 0 && x.tiles == 200));
    assert_eq!(s.width, 200, "the region is the largest scene's, not 600");
    assert_eq!(s.scenes, vec![vec![0], vec![1], vec![2]]);
}

#[test]
fn a_change_between_scenes_streams_the_new_scenes_whole_tileset() {
    let s = slots(&three(200), 1).expect("places");
    assert_eq!(s.stream_tiles(0, 1), 200);
    assert_eq!(s.stream_tiles(1, 2), 200);
    assert_eq!(
        s.stream_tiles(2, 0),
        200,
        "a pair no goto joins has a set too"
    );
    assert_eq!(s.stream_tiles(0, 0), 0, "a scene's own tiles are in place");
    assert_eq!(s.scene_tiles(1), 200);
}

#[test]
fn the_stream_counts_do_not_depend_on_the_base() {
    let a = slots(&three(200), 1).expect("places");
    let b = slots(&three(200), 37).expect("places");
    assert_eq!(a.stream_tiles(0, 1), 200);
    for (from, to) in [(0, 1), (1, 2), (2, 0), (1, 1)] {
        assert_eq!(a.stream_tiles(from, to), b.stream_tiles(from, to));
    }
}

#[test]
fn tilesets_that_total_255_or_fewer_are_resident_and_stream_nothing() {
    // 3 x 85 = 255: all resident, in declaration order, none shared.
    let s = slots(&three(85), 1).expect("places");
    assert!(!s.scoped);
    assert_eq!(
        s.sets.iter().map(|x| x.offset).collect::<Vec<_>>(),
        [0, 85, 170]
    );
    assert_eq!(s.width, 255);
    assert_eq!(s.stream_tiles(0, 1), 0);
    // One more kind in one tileset tips the program into scoping.
    let more = three(85).replace("ta (", "ta (extra, ");
    assert!(slots(&more, 1).expect("places").scoped);
}

#[test]
fn a_tileset_two_scenes_share_has_one_slot_set_and_does_not_stream_between_them() {
    // A and B draw `ta` (two maps of it); C draws `tc`.
    let text = format!(
        "{GAME}{}{}map m_ta2 cell 8 tiles ta legend {{ '.': ta_1 }} \"\"\"\n.\n\"\"\"\n{}{}{}start A\n",
        tileset("ta", 200, 8),
        tileset("tc", 200, 8),
        scene("A", "m_ta", Some("B")),
        scene("B", "m_ta2", Some("C")),
        scene("C", "m_tc", None),
    );
    let s = slots(&text, 1).expect("places");
    assert!(s.scoped);
    assert_eq!(s.sets.len(), 2, "ta once, however many maps draw it");
    assert_eq!(s.scenes, vec![vec![0], vec![0], vec![1]]);
    assert_eq!(s.stream_tiles(0, 1), 0, "ta stays in its slots from A to B");
    assert_eq!(s.stream_tiles(1, 2), 200);
    assert_eq!(s.stream_tiles(2, 1), 200);
}

#[test]
fn tilesets_one_scene_holds_together_take_slots_of_their_own() {
    // Scene S can show a map of `ta` or of `tb`: both are held, apart; T
    // shows `tc`, which overlaps them.
    let text = format!(
        "{GAME}{}{}{}let MS: map[2] = [m_ta, m_tb]\nvar pick: u8 = 0\n\
         scene S {{\n  map MS[pick]\n  loop {{ yield }}\n}}\n{}start S\n",
        tileset("ta", 100, 8),
        tileset("tb", 100, 8),
        tileset("tc", 150, 8),
        scene("T", "m_tc", None),
    );
    let s = slots(&text, 1).expect("places");
    assert!(s.scoped);
    let held = &s.scenes[0];
    assert_eq!(held.len(), 2);
    let (a, b) = (&s.sets[held[0]], &s.sets[held[1]]);
    assert!(a.offset + a.tiles <= b.offset || b.offset + b.tiles <= a.offset);
    assert_eq!(s.scene_tiles(0), 200);
    assert_eq!(s.width, 200);
    assert_eq!(s.sets[s.scenes[1][0]].offset, 0, "tc lies over ta and tb");
}

#[test]
fn a_tileset_no_scene_holds_is_never_loaded_and_takes_no_room() {
    let text = format!(
        "{GAME}{}{}{}{}start A\n",
        tileset("ta", 200, 8),
        tileset("tb", 200, 8),
        tileset("unused", 100, 8),
        scene("A", "m_ta", None),
    );
    let s = slots(&text, 1).expect("places");
    assert!(s.scoped);
    assert!(s.scenes[0].len() == 1);
    assert_eq!(s.width, 200);
    assert_eq!(s.stream_tiles(0, 0), 0);
}

#[test]
fn a_tileset_drawn_at_two_cell_sizes_is_refused_naming_the_second_map() {
    let text = format!(
        "{GAME}{}map m_wide cell 16 tiles ta legend {{ '.': ta_0 }} \"\"\"\n.\n\"\"\"\n{}start A\n",
        tileset("ta", 40, 8),
        scene("A", "m_ta", None),
    );
    assert_eq!(
        slots(&text, 1),
        Err(SlotError::CellSizes {
            map: "m_wide".into()
        })
    );
}

#[test]
fn a_scene_holding_more_than_sixteen_tilesets_is_refused_naming_the_scene() {
    let mut text = String::from(GAME);
    let names: Vec<String> = (0..17).map(|i| format!("m_t{i}")).collect();
    for i in 0..17 {
        text.push_str(&tileset(&format!("t{i}"), 20, 8));
    }
    text.push_str(&format!(
        "let MS: map[17] = [{}]\nvar pick: u8 = 0\nscene Big {{\n  map MS[pick]\n  loop {{ yield }}\n}}\nstart Big\n",
        names.join(", ")
    ));
    assert_eq!(
        slots(&text, 1),
        Err(SlotError::TooManySets {
            scene: "Big".into(),
            sets: 17
        })
    );
}

#[test]
fn an_animated_cell_16_tileset_starts_at_a_multiple_of_four_ids_in_either_layout() {
    let animated = |kinds: usize| {
        let names: Vec<String> = (0..kinds).map(|k| format!("w{k}")).collect();
        format!(
            "{GAME}tiles ts ({})\nanimtiles water (w1, w2) every 4\n\
             map m cell 16 legend {{ '.': w0 }} \"\"\"\n.\n\"\"\"\n{}start A\n",
            names.join(", "),
            scene("A", "m", None)
        )
    };
    for (kinds, scoped) in [(8, false), (70, true)] {
        let s = slots(&animated(kinds), 3).expect("places");
        assert_eq!(s.scoped, scoped, "{kinds} kinds of four tiles");
        assert_eq!((3 + s.sets[0].offset) % 4, 0, "{kinds} kinds");
    }
}
