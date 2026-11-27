//! Leaf Nl77o3: on the DMG the objects have `$8000-$87FF` (ids 0 to 127)
//! and the background, with LCDC bit 4 clear, its 256 ids at `$8800`
//! (128 to 255) and `$9000` (0 to 127), so 128 object tiles and a
//! background of 163 or more tile kinds are resident at once (06 ▸ Memory
//! layout ▸ VRAM, Revision 1927). Each case builds a ROM with converted
//! art given the lowering directly and reads video memory after it runs:
//! every background tile where `background_address` says, every object
//! tile at `$8000` up, and LCDC with bit 4 clear.

use ldh_ir::Input;
use ldh_ir::lir::{
    self, ArtObject, FontArt, FontArtGlyph, PictureArt, SheetArt, TilesetArt, background_address,
};
use ldh_oracle::gbcli::{Plan, Serve, Symbols, read_background_tiles, read_memory, run_rom};

use crate::built_roms::build;
use crate::rv114_probes::{must_agree, ticks};
use crate::support::{gbcli, workdir};

const GAME: &str = "game G { target: dmg, edition: 1 }\n";

/// A tileset of `kinds` kinds, a map of it, a sprite and a scene showing
/// the map beside an actor of the sprite.
fn stage(kinds: usize) -> String {
    let names: Vec<String> = (0..kinds).map(|k| format!("k{k}")).collect();
    format!(
        "{GAME}sprite dot 8x16 (d)\ntiles ts ({})\n\
         map stage cell 8 legend {{ '.': k0, 'a': k{} }} \"\"\"\n.a\n\"\"\"\n\
         actor B 8x16 sprite dot {{\n  every frame {{ pos.x += 1 }}\n}}\n\
         scene S {{\n  map stage\n  spawn B(pos: (8, 16))\n  loop {{ yield }}\n}}\nstart S\n",
        names.join(", "),
        kinds - 1
    )
}

/// `n` tiles of art, each byte `seed` plus its place, so no two tiles
/// match and a tile's bytes say which one it is.
fn tile_bytes(n: usize, seed: usize) -> Vec<u8> {
    (0..n * 16)
        .map(|i| (seed + i / 16 * 7 + i % 16) as u8)
        .collect()
}

fn sheet(tiles: usize) -> SheetArt {
    SheetArt {
        name: "dot".into(),
        tiles: tile_bytes(tiles, 3),
        width: 8,
        height: 16,
        frames: vec![vec![ArtObject {
            dx: 0,
            dy: 0,
            tile: 0,
            flip_x: false,
            flip_y: false,
        }]],
    }
}

fn run(
    name: &str,
    source: &str,
    sheets: &[SheetArt],
    tilesets: &[TilesetArt],
    n: u32,
) -> Option<(Serve, lir::Program)> {
    let host = ldh_lower::HostArt {
        sheets,
        tilesets,
        ..Default::default()
    };
    run_with(name, source, &host, n)
}

/// The ROM of `source` lowered with `host`'s art, run for `n` ticks and
/// left standing for reads; None where gbcli or RGBDS is absent.
fn run_with(
    name: &str,
    source: &str,
    host: &ldh_lower::HostArt<'_>,
    n: u32,
) -> Option<(Serve, lir::Program)> {
    let bin = gbcli()?;
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), source)];
    let checked = ldh_check::check(&parses);
    assert!(
        checked.runnable().is_some(),
        "{name} does not check: {:?}",
        checked
            .diagnostics
            .iter()
            .map(|d| d.message.clone())
            .collect::<Vec<_>>()
    );
    let lir = crate::built_roms::optimized(
        ldh_lower::lower_with_host(&checked, host).expect("it lowers"),
    );
    let asm = ldh_gb::emit(&lir).expect("it emits");
    let layout = ldh_lower::layout_map(&lir);
    let work = workdir("tile-blocks", name);
    let rom = build(&bin, &work, name, &asm)?;
    let sym = std::fs::read_to_string(rom.with_extension("sym")).expect("the ROM's .sym");
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).expect("the lowered layout");
    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).expect("gbcli serve");
    let input = Input::from_json(&ticks(n)).unwrap();
    run_rom(&mut serve, &plan, &input).expect("the ROM runs");
    Some((serve, lir))
}

/// A stage of 170 kinds: its tileset's tiles straddle ids 127 and 128,
/// and 128 sprite tiles lie beside them.
#[test]
fn a_stage_of_170_kinds_and_128_sprite_tiles_are_resident_at_once() {
    let src = stage(170);
    must_agree("tile-blocks-stage", &src, &ticks(4));
    let tileset = TilesetArt {
        name: "ts".into(),
        side: 1,
        tiles: tile_bytes(170, 100),
    };
    let Some((mut serve, lir)) = run("tile-blocks-stage-art", &src, &[sheet(128)], &[tileset], 4)
    else {
        eprintln!("skipped tile-blocks-stage-art: no gbcli or RGBDS");
        return;
    };
    let first = u16::from(lir.maps[0].first_tile);
    assert_eq!(first, 1, "the background starts past the blank tile");
    let got = read_background_tiles(&mut serve, first, 170).expect("the background's tiles");
    assert_eq!(got, tile_bytes(170, 100), "the tileset, id by id");
    let objects = read_memory(&mut serve, 0x8000, 128 * 16).expect("the objects' tiles");
    assert_eq!(
        objects,
        tile_bytes(128, 3),
        "the sheet, object id by object id"
    );
    // The blank tile, at $9000, stays blank beside both.
    let blank = read_memory(&mut serve, background_address(0), 16).expect("tile 0");
    assert_eq!(blank, vec![0; 16]);
    let lcdc = read_memory(&mut serve, 0xFF40, 1).expect("LCDC")[0];
    assert_eq!(lcdc & 0x10, 0, "LCDC bit 4 clear: ${lcdc:02X}");
    assert_eq!(lcdc & 0x01, 1, "the background is on: ${lcdc:02X}");
}

/// A canvas whose tiles straddle ids 127 and 128 lands each tile where
/// the background reads it (canvas_trickle.asm).
#[test]
fn a_canvas_across_ids_127_and_128_lands_each_tile_where_the_background_reads_it() {
    let names: Vec<String> = (0..100).map(|k| format!("k{k}")).collect();
    let src = format!(
        "{GAME}tiles ts ({})\ncanvas pad 64x64\n\
         map stage cell 8 legend {{ '.': k0 }} \"\"\"\n.\n\"\"\"\n\
         scene S {{\n  map stage\n  fill(pad, 1)\n  hline(pad, 0, 63, 63, 3)\n  vline(pad, 0, 0, 63, 2)\n  wait 1\n  plot(pad, 40, 30, 3)\n  loop {{ yield }}\n}}\nstart S\n",
        names.join(", ")
    );
    must_agree("tile-blocks-canvas", &src, &ticks(12));
    let Some((mut serve, lir)) = run("tile-blocks-canvas-slots", &src, &[], &[], 12) else {
        eprintln!("skipped tile-blocks-canvas-slots: no gbcli or RGBDS");
        return;
    };
    let c = &lir.canvases[0];
    assert!(
        c.first_tile < 128 && c.first_tile + c.tiles() > 128,
        "the canvas straddles ids 127 and 128: {}..{}",
        c.first_tile,
        c.first_tile + c.tiles()
    );
    let buffer = read_memory(&mut serve, c.buffer, u32::from(c.bytes())).expect("the buffer");
    let slots =
        read_background_tiles(&mut serve, c.first_tile, usize::from(c.tiles())).expect("the slots");
    assert!(buffer.iter().any(|b| *b != 0), "drawn");
    assert_eq!(slots, buffer, "every slot holds its tile of the buffer");
}

/// A declared font whose glyph ids run from 3 to 142 loads as two copies,
/// each glyph at the id its number names (fonts.rs; font_rows.asm).
#[test]
fn a_declared_fonts_glyphs_across_ids_127_and_128_load_where_the_background_reads_them() {
    // 140 distinct ideographs, 14 to a text, beside the game font's A and B.
    let chars: Vec<char> = (0x4E00u32..0x4E00 + 140)
        .map(|c| char::from_u32(c).unwrap())
        .collect();
    let texts: String = chars
        .chunks(14)
        .enumerate()
        .map(|(r, cs)| {
            format!(
                "  text \"{}\" at (0, {}) font talk\n",
                cs.iter().collect::<String>(),
                r + 1
            )
        })
        .collect();
    let src = format!(
        "{GAME}font talk fixed from \"assets/fonts/talk.yaff\"\nscene S {{\n  text \"AB\" at (0, 0)\n{texts}  loop {{ yield }}\n}}\nstart S\n"
    );
    let rows = |i: usize| (i as u8).wrapping_mul(3) | 0x81;
    let art = FontArt {
        name: "talk".into(),
        glyphs: chars
            .iter()
            .enumerate()
            .map(|(i, c)| FontArtGlyph {
                key: c.to_string(),
                width: 8,
                rows: [rows(i); 8],
            })
            .collect(),
    };
    let fonts = [art];
    let host = ldh_lower::HostArt {
        fonts: &fonts,
        ..Default::default()
    };
    let Some((mut serve, lir)) = run_with("tile-blocks-font", &src, &host, 4) else {
        eprintln!("skipped tile-blocks-font: no gbcli or RGBDS");
        return;
    };
    let run = &lir.fonts[1];
    assert_eq!(
        (run.first, run.len),
        (3, 140),
        "talk's glyphs from id 3 to 142"
    );
    let got = read_background_tiles(&mut serve, run.first, usize::from(run.len)).expect("glyphs");
    let want: Vec<u8> = (0..usize::from(run.len))
        .flat_map(|i| {
            let c = lir.font[usize::from(run.first) - 1 + i];
            let at = chars.iter().position(|&x| x == c).unwrap();
            [rows(at); 16]
        })
        .collect();
    assert_eq!(got, want, "each glyph's tile at its id");
}

/// A picture whose tiles straddle ids 127 and 128, beside a tileset with a
/// tile animation (pictures.rs).
#[test]
fn a_picture_across_ids_127_and_128_lands_where_the_background_reads_it() {
    let names: Vec<String> = (0..121).map(|k| format!("k{k}")).collect();
    let src = format!(
        "{GAME}tiles ts ({})\npicture pic 64x40 from \"pic.pixels\"\n\
         animtiles flick (k119, k120) every 2\n\
         map stage cell 8 legend {{ '.': k0, 'a': k119 }} \"\"\"\n.a\n\"\"\"\n\
         scene S {{\n  map stage\n  blit(pic, 2, 2)\n  loop {{ yield }}\n}}\nstart S\n",
        names.join(", ")
    );
    let tileset = TilesetArt {
        name: "ts".into(),
        side: 1,
        tiles: tile_bytes(121, 50),
    };
    let picture = PictureArt {
        name: "pic".into(),
        tiles: tile_bytes(40, 9),
        cells: (0..40).map(|i| Some(i as u16)).collect(),
    };
    let (tilesets, pictures) = ([tileset], [picture]);
    let host = ldh_lower::HostArt {
        tilesets: &tilesets,
        pictures: &pictures,
        ..Default::default()
    };
    let Some((mut serve, lir)) = run_with("tile-blocks-picture", &src, &host, 9) else {
        eprintln!("skipped tile-blocks-picture: no gbcli or RGBDS");
        return;
    };
    let p = &lir.pictures[0];
    assert_eq!(p.first_tile, 122, "past the tileset's ids 1 to 121");
    assert!(p.first_tile < 128 && p.first_tile + 40 > 128);
    let got = read_background_tiles(&mut serve, p.first_tile, 40).expect("the picture's tiles");
    assert_eq!(got, tile_bytes(40, 9), "the picture, id by id");
}

/// A tile animation steps the tile the background reads: a base below id
/// 128 lies at `$9000` and up, where `$8000 + 16 × id` is an object's tile
/// (animtiles.rs ▸ dest).
#[test]
fn a_tile_animation_steps_the_tile_where_the_background_reads_it() {
    let names: Vec<String> = (0..140).map(|k| format!("k{k}")).collect();
    let src = format!(
        "{GAME}tiles ts ({})\nanimtiles flick (k100, k101) every 2\n\
         map stage cell 8 legend {{ '.': k0, 'a': k100 }} \"\"\"\n.a\n\"\"\"\n\
         scene S {{\n  map stage\n  loop {{ yield }}\n}}\nstart S\n",
        names.join(", ")
    );
    let art = tile_bytes(140, 50);
    let tileset = TilesetArt {
        name: "ts".into(),
        side: 1,
        tiles: art.clone(),
    };
    let tilesets = [tileset];
    let host = ldh_lower::HostArt {
        tilesets: &tilesets,
        ..Default::default()
    };
    // k100 is id 101, k101 id 102, at $9650 and $9660. The base holds
    // frame 0 (k100's art) or frame 1 (k101's) by the tick, so two
    // neighboring ticks read both; a step that landed anywhere but where
    // the background reads id 101 would leave it on frame 0 in both.
    let at = |name: &str, ticks: u32| {
        let (mut serve, lir) = run_with(name, &src, &host, ticks)?;
        let id = u16::from(lir.maps[0].first_tile) + 100;
        Some(read_background_tiles(&mut serve, id, 1).expect("the base"))
    };
    let (Some(a), Some(b)) = (at("tile-blocks-anim-8", 8), at("tile-blocks-anim-9", 9)) else {
        eprintln!("skipped tile-blocks-anim: no gbcli or RGBDS");
        return;
    };
    let tile = |k: usize| art[k * 16..(k + 1) * 16].to_vec();
    assert_ne!(a, b, "the base steps between the two ticks");
    for got in [&a, &b] {
        assert!(*got == tile(100) || *got == tile(101), "{got:?}");
    }
    must_agree("tile-blocks-anim", &src, &ticks(9));
}

/// The tiles a say in a variable font owns, whose ids straddle 127 and
/// 128, are typed where the background reads them (textvar.asm ▸ VtTile).
#[test]
fn a_variable_fonts_owned_tiles_across_ids_127_and_128_are_typed_where_the_background_reads_them() {
    // 119 distinct ideographs in a fixed font take ids 1 to 119, so the
    // box's 40 owned tiles are ids 120 to 159.
    let chars: Vec<char> = (0x4E00u32..0x4E00 + 119)
        .map(|c| char::from_u32(c).unwrap())
        .collect();
    let texts: String = chars
        .chunks(14)
        .enumerate()
        .map(|(r, cs)| {
            format!(
                "  text \"{}\" at (0, {}) on bg font fx\n",
                cs.iter().collect::<String>(),
                r
            )
        })
        .collect();
    let src = format!(
        "{GAME}font fx fixed from \"assets/fonts/fx.yaff\"\nfont vt variable from \"assets/fonts/vt.yaff\"\n\
         scene S {{\n  messages rows 2 at row 16 font vt\n{texts}  await say \"HELLO WORLD AGAIN\"\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let glyph = |key: &str, width: u8| FontArtGlyph {
        key: key.to_owned(),
        width,
        rows: [0xFF; 8],
    };
    let fx = FontArt {
        name: "fx".into(),
        glyphs: chars.iter().map(|c| glyph(&c.to_string(), 8)).collect(),
    };
    let vt = FontArt {
        name: "vt".into(),
        glyphs: "HELOWRDAGIN "
            .chars()
            .map(|c| glyph(&c.to_string(), 6))
            .collect(),
    };
    let fonts = [fx, vt];
    let host = ldh_lower::HostArt {
        fonts: &fonts,
        ..Default::default()
    };
    let Some((mut serve, lir)) = run_with("tile-blocks-owned", &src, &host, 60) else {
        eprintln!("skipped tile-blocks-owned: no gbcli or RGBDS");
        return;
    };
    let owned = lir.owned.expect("a variable font's owned tiles");
    assert_eq!((owned.first, owned.len), (120, 40));
    let tiles = read_background_tiles(&mut serve, owned.first, usize::from(owned.len))
        .expect("the owned tiles");
    let typed = |t: usize| tiles[t * 16..(t + 1) * 16].iter().any(|b| *b != 0);
    // Tiles 1 to 7 are ids 121 to 127 (at $9000 and up), 8 and on ids 128
    // and up (at $8800): the line's first letters reach both.
    assert!((1..8).all(typed), "ids 121 to 127 typed at $97xx");
    assert!((8..14).all(typed), "ids 128 and on typed at $88xx");
    // Nothing landed at the $8000-based addresses of ids below 128, where
    // objects (none here) read.
    let strays = read_memory(&mut serve, 0x8000 + 120 * 16, 8 * 16).expect("the strays");
    assert!(strays.iter().all(|b| *b == 0), "no tile data at $87x0");
}
