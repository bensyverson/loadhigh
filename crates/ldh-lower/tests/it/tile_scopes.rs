//! Leaf KyXAi0: the lowering numbers scoped tilesets from ldh-ir's slots
//! (06 ▸ Memory layout ▸ VRAM, Revision 1929). A program whose scenes'
//! tilesets total more than the background holds builds when no scene
//! needs more than it does; each map's `first_tile` is its tileset's slot,
//! a run holds each tileset's art once, and [`lir::TileScopes`] says which
//! tilesets each scene loads.

use ldh_ir::lir::{self, TilesetArt};
use ldh_lower::HostArt;

const GAME: &str = "game G { target: dmg, edition: 1 }\n";

fn tileset(name: &str, kinds: usize) -> String {
    let names: Vec<String> = (0..kinds).map(|k| format!("{name}_{k}")).collect();
    format!(
        "tiles {name} ({})\nmap m_{name} cell 8 legend {{ '.': {name}_0 }} \"\"\"\n.\n\"\"\"\n",
        names.join(", ")
    )
}

fn scene(name: &str, map: &str, next: Option<&str>) -> String {
    let go = next.map_or(String::new(), |n| {
        format!("  wait 3\n  goto {n} seamless fade 4\n")
    });
    format!("scene {name} {{\n  map {map}\n{go}  loop {{ yield }}\n}}\n")
}

fn three(kinds: usize) -> String {
    format!(
        "{GAME}{}{}{}{}{}{}start A\n",
        tileset("ta", kinds),
        tileset("tb", kinds),
        tileset("tc", kinds),
        scene("A", "m_ta", Some("B")),
        scene("B", "m_tb", Some("C")),
        scene("C", "m_tc", None),
    )
}

fn art(name: &str, kinds: usize, fill: u8) -> TilesetArt {
    TilesetArt {
        name: name.into(),
        side: 1,
        tiles: vec![fill; kinds * 16],
    }
}

fn lowered(text: &str, art: &[TilesetArt]) -> Result<lir::Program, ldh_lower::LowerError> {
    let parses = Box::leak(Box::new(vec![ldh_syntax::check("p.ldh", text)]));
    let c = ldh_check::check(parses);
    assert!(c.runnable().is_some(), "{:?}", c.diagnostics);
    ldh_lower::lower_with_host(
        &c,
        &HostArt {
            tilesets: art,
            ..HostArt::default()
        },
    )
}

#[test]
fn scenes_whose_tilesets_sum_past_256_build_each_in_the_same_slots() {
    let p = lowered(&three(200), &[]).expect("lowers");
    let first: Vec<u8> = p.maps.iter().map(|m| m.first_tile).collect();
    assert_eq!(
        first,
        [1, 1, 1],
        "each scene's tiles start past the blank tile"
    );
    let scopes = p.tile_scopes.as_ref().expect("scoped");
    assert_eq!(scopes.scenes, vec![vec![0], vec![1], vec![2]]);
    assert!(scopes.sets.iter().all(|s| s.first == 1 && s.tiles == 200));
}

#[test]
fn each_tilesets_art_is_a_run_of_its_own_in_the_scenes_shared_slots() {
    let p = lowered(
        &three(200),
        &[
            art("ta", 200, 0x11),
            art("tb", 200, 0x22),
            art("tc", 200, 0x33),
        ],
    )
    .expect("lowers");
    assert_eq!(p.tile_runs.len(), 3);
    let scopes = p.tile_scopes.as_ref().expect("scoped");
    for (i, (run, fill)) in p.tile_runs.iter().zip([0x11, 0x22, 0x33]).enumerate() {
        assert_eq!(run.first, 1);
        assert_eq!(run.tiles, vec![fill; 200 * 16]);
        assert_eq!(scopes.sets[i].run, Some(i));
    }
}

#[test]
fn a_set_with_no_art_has_no_run_and_still_has_its_tiles() {
    let p = lowered(&three(200), &[art("tb", 200, 0x22)]).expect("lowers");
    let scopes = p.tile_scopes.as_ref().expect("scoped");
    assert_eq!(p.tile_runs.len(), 1);
    assert_eq!(scopes.sets[0].run, None);
    assert_eq!(scopes.sets[0].tiles, 200);
    assert_eq!(scopes.sets[1].run, Some(0));
}

#[test]
fn tilesets_that_fit_are_resident_with_no_scopes() {
    let p = lowered(&three(40), &[]).expect("lowers");
    assert!(p.tile_scopes.is_none());
    let first: Vec<u8> = p.maps.iter().map(|m| m.first_tile).collect();
    assert_eq!(first, [1, 41, 81]);
}

#[test]
fn a_scoped_programs_pictures_and_canvases_lie_past_the_largest_scene() {
    let text = format!(
        "{GAME}canvas pad 16x16\n{}{}{}{}{}start A\n",
        tileset("ta", 200),
        tileset("tb", 150),
        scene("A", "m_ta", Some("B")),
        "scene B {\n  map m_tb\n  plot(pad, 0, 0, 1)\n  loop { yield }\n}\n",
        "",
    );
    let p = lowered(&text, &[]).expect("lowers");
    assert!(p.tile_scopes.is_some());
    assert_eq!(
        p.canvases[0].first_tile, 201,
        "past the 200 tiles of the larger scene"
    );
}

#[test]
fn a_scene_over_256_is_refused_naming_the_scene() {
    let text = format!(
        "{GAME}{}{}{}start Big\n",
        tileset("tbig", 300),
        tileset("tsmall", 20),
        scene("Big", "m_tbig", None),
    );
    let e = lowered(&text, &[]).unwrap_err().to_string();
    assert!(e.contains("scene `Big`"), "{e}");
    assert!(e.contains("past the 256 one background map indexes"), "{e}");
}

#[test]
fn a_scene_whose_font_and_tilesets_total_past_256_is_refused_naming_the_scene() {
    // Three glyphs (blank, then 'A', 'B', 'C' take ids 1 to 3): 254 kinds
    // start at id 4 and end at 258.
    let text = format!(
        "{GAME}{}{}{}start Big\n",
        tileset("tbig", 254),
        tileset("tother", 100),
        "scene Big {\n  map m_tbig\n  text \"ABC\" at (0, 0)\n  loop { yield }\n}\n",
    );
    let e = lowered(&text, &[]).unwrap_err().to_string();
    assert!(e.contains("scene `Big`"), "{e}");
}

#[test]
fn a_scene_just_inside_256_with_other_scenes_beyond_builds() {
    // 255 kinds fill ids 1 to 255 exactly; the other scene overlaps them.
    let text = format!(
        "{GAME}{}{}{}{}start Big\n",
        tileset("tbig", 255),
        tileset("tother", 200),
        scene("Big", "m_tbig", Some("Other")),
        scene("Other", "m_tother", None),
    );
    let p = lowered(&text, &[]).expect("lowers");
    assert_eq!(p.maps[0].first_tile, 1);
    assert_eq!(p.maps[1].first_tile, 1);
}

#[test]
fn an_animated_scoped_tileset_reads_its_own_run_whatever_slots_it_shares() {
    // Both tilesets start at id 1; scene B's `animtiles` must read `tb`'s
    // run (index 1), not the first run that starts at the same id.
    let text = format!(
        "{GAME}{}{}animtiles flick (tb_1, tb_2) every 4\n\
         scene A {{\n  map m_ta\n  wait 3\n  goto B\n}}\n\
         scene B {{\n  map m_tb\n  loop {{ yield }}\n}}\nstart A\n",
        tileset("ta", 200),
        tileset("tb", 200),
    );
    let p = lowered(&text, &[art("ta", 200, 0x11), art("tb", 200, 0x22)]).expect("lowers");
    assert_eq!(p.tile_runs.len(), 2);
    let anim = p.anim_tiles.as_ref().expect("a tile animation");
    assert_eq!(anim.scenes, vec![None, Some(0)]);
    let base = &anim.sets[0].decls[0].bases[0];
    assert_eq!(base.dest, lir::background_address(2), "tb_1 is id 2");
    assert!(
        base.frames
            .iter()
            .all(|f| matches!(f, lir::AnimSource::Run { run: 1, .. })),
        "{:?}",
        base.frames
    );
}
