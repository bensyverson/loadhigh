//! Leaf nAfYnz: `animtiles` reaches the LIR (04 §7 ▸ Background tile
//! animation ▸ Built). Each scene runs the declarations of its map's
//! tileset, in source order, with the offsets the rate rule gives; each
//! base has the address of its tile data and each frame its pixels' place
//! in the tileset's run, or a blank where the host gave no art; a `cell
//! 16` tileset an `animtiles` animates starts at a multiple of 4 tiles.

use ldh_ir::lir::{self, AnimSource, TilesetArt};
use ldh_lower::HostArt;

use crate::support::lower_text;

const GAME: &str = "game G { target: dmg, edition: 1 }\n";

fn lowered(body: &str, art: &[TilesetArt]) -> lir::Program {
    let text = format!("{GAME}{body}");
    let parses = Box::leak(Box::new(vec![ldh_syntax::check("p.ldh", &text)]));
    let c = ldh_check::check(parses);
    assert!(c.runnable().is_some(), "{:?}", c.diagnostics);
    ldh_lower::lower_with_host(
        &c,
        &HostArt {
            tilesets: art,
            ..HostArt::default()
        },
    )
    .expect("lowers")
}

fn art(name: &str, side: u8, kinds: usize) -> TilesetArt {
    TilesetArt {
        name: name.into(),
        side,
        tiles: vec![7; kinds * usize::from(side).pow(2) * 16],
    }
}

const TWO_SCENES: &str = "tiles ts (grass, w1, w2, w3)\n\
     tiles other (rock, ore)\n\
     animtiles water (w1, w2, w3) every 6\n\
     animtiles flame (w2, w3) every 4\n\
     map m cell 8 legend { '.': grass, 'w': w1 } \"\"\"\n.w\n\"\"\"\n\
     map o cell 8 legend { 'r': rock } \"\"\"\nr\n\"\"\"\n\
     scene A {\n  map m\n  loop { yield }\n}\n\
     scene B {\n  map o\n  loop { yield }\n}\n\
     start A\n";

#[test]
fn a_scene_runs_the_declarations_of_its_maps_tileset_and_another_runs_none() {
    let p = lowered(TWO_SCENES, &[art("ts", 1, 4), art("other", 1, 2)]);
    let anim = p.anim_tiles.as_ref().expect("a tile animation");
    assert_eq!(anim.scenes, vec![Some(0), None]);
    assert_eq!(anim.sets.len(), 1);
    // water (every 6) and flame (every 4), source order; flame is numbered
    // first by rate (o = 0), water takes the smallest offset the gcd
    // leaves it: gcd(4, 6) = 2, so o = 1 and the first step is at 6 - 1.
    let d = &anim.sets[0].decls;
    assert_eq!(
        d.iter().map(|d| (d.every, d.first)).collect::<Vec<_>>(),
        [(6, 5), (4, 4)]
    );
    assert_eq!(d[0].frames(), 3);
    assert_eq!(d[1].frames(), 2);
}

#[test]
fn a_bases_address_and_frames_follow_the_tilesets_tiles() {
    let p = lowered(TWO_SCENES, &[art("ts", 1, 4), art("other", 1, 2)]);
    let first = u16::from(p.maps[0].first_tile);
    let water = &p.anim_tiles.as_ref().unwrap().sets[0].decls[0];
    let b = &water.bases[0];
    // The base is kind 1 (w1): its tile is the tileset's first plus 1.
    assert_eq!(b.dest, lir::background_address((first + 1) as u8));
    assert_eq!(b.bytes, 16);
    // Frames w1, w2, w3 are kinds 1, 2, 3 of the tileset's run.
    let run = p.tile_runs.iter().position(|r| u16::from(r.first) == first);
    let want: Vec<AnimSource> = (1..=3)
        .map(|k| AnimSource::Run {
            run: run.unwrap(),
            offset: k * 16,
        })
        .collect();
    assert_eq!(b.frames, want);
}

#[test]
fn a_tileset_the_host_gave_no_art_has_blank_frames() {
    let p = lowered(TWO_SCENES, &[]);
    let water = &p.anim_tiles.as_ref().unwrap().sets[0].decls[0];
    assert!(
        water.bases[0]
            .frames
            .iter()
            .all(|f| *f == AnimSource::Blank)
    );
}

#[test]
fn a_cell_16_base_is_one_64_byte_entry_and_its_tileset_starts_at_a_multiple_of_4() {
    let body = "tiles ts (grass, t1, t2)\nanimtiles torch (t1, t2) every 4\n\
        map m cell 16 legend { '.': grass, 't': t1 } \"\"\"\n.t\n\"\"\"\n\
        scene S {\n  map m\n  loop { yield }\n}\nstart S\n";
    let p = lowered(body, &[art("ts", 2, 3)]);
    assert_eq!(p.maps[0].first_tile % 4, 0, "{}", p.maps[0].first_tile);
    let b = &p.anim_tiles.as_ref().unwrap().sets[0].decls[0].bases[0];
    assert_eq!(b.bytes, 64);
    assert_eq!(b.dest % 64, 0, "{:#x}", b.dest);
    // Kinds are four tiles each: t1 is kind 1, four tiles on.
    assert_eq!(b.dest, lir::background_address(p.maps[0].first_tile + 4));
}

#[test]
fn a_cell_16_tileset_nothing_animates_keeps_its_place() {
    let body = "tiles ts (grass, t1)\n\
        map m cell 16 legend { '.': grass, 't': t1 } \"\"\"\n.t\n\"\"\"\n\
        scene S {\n  map m\n  loop { yield }\n}\nstart S\n";
    let p = lowered(body, &[art("ts", 2, 2)]);
    assert!(p.anim_tiles.is_none());
    assert_eq!(p.maps[0].first_tile, lir::FIRST_GLYPH);
}

#[test]
fn a_program_with_no_animtiles_has_none_in_its_lir() {
    let body = "tiles ts (grass)\nmap m cell 8 legend { '.': grass } \"\"\"\n.\n\"\"\"\n\
        scene S {\n  map m\n  loop { yield }\n}\nstart S\n";
    assert!(lowered(body, &[]).anim_tiles.is_none());
}

#[test]
fn a_scene_that_can_show_two_tilesets_one_of_them_animated_is_refused() {
    let text = format!(
        "{GAME}tiles ts (grass, w1, w2)\ntiles other (rock, ore)\n\
         animtiles water (w1, w2) every 4\n\
         map m cell 8 legend {{ '.': grass, 'w': w1 }} \"\"\"\n.w\n\"\"\"\n\
         map o cell 8 legend {{ 'r': rock }} \"\"\"\nr\n\"\"\"\n\
         let MAPS: map[2] = [m, o]\nvar pick: u8 = 0\n\
         scene S {{\n  map MAPS[pick]\n  loop {{ yield }}\n}}\nstart S\n"
    );
    match lower_text("two", &text) {
        Err(ldh_lower::LowerError::Unsupported { what, .. }) => {
            assert!(what.contains("two tilesets"), "{what}")
        }
        other => panic!("{:?}", other.map(|_| "lowered")),
    }
}

#[test]
fn more_declarations_than_the_cartridge_keeps_are_refused() {
    let mut body = String::from("tiles ts (grass");
    for i in 0..10 {
        body.push_str(&format!(", a{i}, b{i}"));
    }
    body.push_str(")\n");
    for i in 0..9 {
        body.push_str(&format!("animtiles an{i} (a{i}, b{i}) every {}\n", 2 + i));
    }
    body.push_str(
        "map m cell 8 legend { '.': grass } \"\"\"\n.\n\"\"\"\nscene S {\n  map m\n  loop { yield }\n}\nstart S\n",
    );
    match lower_text("many", &format!("{GAME}{body}")) {
        Err(ldh_lower::LowerError::Unsupported { what, .. }) => {
            assert!(what.contains("`animtiles` declarations"), "{what}")
        }
        other => panic!("{:?}", other.map(|_| "lowered")),
    }
}
