//! Leaf RqAfSP: a map's tiles reach video memory. The tiles a tileset
//! converts to are placed past the font's glyphs and a map's cells name
//! them (ldh-lower maps.rs), but the pixels of each tile were never
//! loaded, so a built ROM drew sprites and text on white where the
//! interpreter drew walls and floor, and the oracle, which compares cell
//! bytes, saw nothing. Each case here builds a ROM as `ldh build` does,
//! with the art converted by gbcli, and holds the ROM's screen to the
//! interpreter's framebuffer pixel for pixel.

use ldh_ir::Input;
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

use crate::built_roms::build;
use crate::support::{gbcli, workdir};

const GAME: &str = "game G { target: dmg, edition: 1 }\n";

/// The PNG of a strip of `kinds` tiles of `side` x `side` pixels, each
/// kind drawn differently: a one-pixel frame, a diagonal, bars and a
/// checker, in the four shades, so a tile that is missing or taken for
/// another shows.
fn strip(side: usize, kinds: usize) -> Vec<u8> {
    strip_of(side, &(0..kinds).collect::<Vec<_>>())
}

/// [`strip`] of the drawings `looks` names, by their number from 0 to 3.
fn strip_of(side: usize, looks: &[usize]) -> Vec<u8> {
    let kinds = looks.len();
    let mut shades = Vec::new();
    for y in 0..side {
        for &k in looks {
            for x in 0..side {
                shades.push(match k % 4 {
                    0 if x == 0 || y == 0 || x == side - 1 || y == side - 1 => 3,
                    0 => 1,
                    1 if x == y => 3,
                    1 if x + 1 == y || y + 1 == x => 2,
                    1 => 0,
                    2 if (y / 2) % 2 == 0 => 2,
                    2 => 0,
                    _ if (x + y) % 2 == 0 => 3,
                    _ => 1,
                });
            }
        }
    }
    ldh_assets::png::encode((side * kinds) as u16, side as u16, &shades)
}

/// The screen of `source` after `ticks` ticks on the ROM and on the
/// interpreter, the tilesets converted from `files`: the pixels that
/// differ, at most a few, and how many pixels the interpreter draws that
/// are not shade 0; None when the test skips.
fn screens(
    name: &str,
    source: &str,
    files: &[(&str, Vec<u8>)],
    ticks: u32,
) -> Option<(Vec<String>, usize)> {
    let bin = gbcli()?;
    let work = workdir("tile-art", name);
    for (file, bytes) in files {
        let at = work.join(file);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, bytes).unwrap();
    }
    let parses = Box::leak(Box::new(vec![ldh_syntax::check(
        &format!("{name}.ldh"),
        source,
    )]));
    let checked = ldh_check::check(parses);
    let typed = checked.runnable().expect("checks");
    let plan = ldh_assets::plan(typed, &work);
    let art = ldh_assets::convert(&bin, &plan, &work.join("art")).expect("art converts");
    // The art as `ldh build` hands it to the lowering.
    let tilesets = ldh_assets::tilesets(typed, &art);
    assert!(!tilesets.is_empty(), "{name}: the tilesets' art");
    let host = ldh_lower::HostArt {
        tilesets: &tilesets,
        ..ldh_lower::HostArt::default()
    };
    let lir =
        crate::built_roms::optimized(ldh_lower::lower_with_host(&checked, &host).expect("lowers"));
    let asm = ldh_gb::emit(&lir).expect("emits");
    let rom = build(&bin, &work, name, &asm)?;
    let layout = ldh_lower::layout_map(&lir);
    let sym = std::fs::read_to_string(rom.with_extension("sym")).unwrap();
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).unwrap();
    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).unwrap();
    let input = Input {
        ticks,
        keys: Vec::new(),
        pokes: Vec::new(),
    };
    run_rom(&mut serve, &plan, &input).unwrap();
    let tag = format!("after-{ticks}");
    crate::rv168_probes::shot(&mut serve, &work, &tag);
    let got = crate::window_screens::gray_shades(
        &std::fs::read_to_string(work.join(format!("rom-{tag}.pixels"))).unwrap(),
    );
    let mut interp = ldh_interp::Interp::new(&checked).unwrap();
    for _ in 0..ticks {
        interp.tick(&[]).unwrap();
    }
    let want = interp.frame(&art);
    assert_eq!(got.len(), want.shades.len(), "{name}: the screens' sizes");
    let width = usize::from(want.width);
    let drawn = want.shades.iter().filter(|&&s| s != 0).count();
    let differ: Vec<String> = got
        .iter()
        .zip(&want.shades)
        .enumerate()
        .filter(|(_, (g, w))| g != w)
        .map(|(i, (g, w))| format!("({}, {}): ROM {g}, interpreter {w}", i % width, i / width))
        .collect();
    let n = differ.len();
    let mut out: Vec<String> = differ.into_iter().take(8).collect();
    if n > out.len() {
        out.push(format!("… {n} pixels in all"));
    }
    Some((out, drawn))
}

#[track_caller]
fn agree(name: &str, source: &str, files: &[(&str, Vec<u8>)], ticks: u32) {
    let Some((d, drawn)) = screens(name, source, files, ticks) else {
        eprintln!("skipped {name}: no gbcli or RGBDS");
        return;
    };
    assert!(
        drawn > 300,
        "{name}: the interpreter draws the map's tiles ({drawn} pixels)"
    );
    assert!(
        d.is_empty(),
        "{name} after {ticks} ticks:\n{}",
        d.join("\n")
    );
}

/// A one-screen `cell 8` map of every kind of a four-kind tileset.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_cell_8_maps_tiles_show_as_the_interpreters() {
    let source = format!(
        "{GAME}tiles ts (frame, slope, bars, checker)\n\
         map m cell 8 legend {{ 'f': frame, 's': slope, 'b': bars, 'c': checker }} \"\"\"\n\
         ffssbbcc\nsfbcsfbc\ncbfscbfs\nbbccffss\n\"\"\"\n\
         scene S {{\n  map m\n  loop {{ yield }}\n}}\nstart S\n"
    );
    agree("cell8", &source, &[("assets/tiles/ts.png", strip(8, 4))], 3);
}

/// A `cell 16` map: each kind a 16x16 piece of the strip, its four tiles
/// numbered left to right, then top to bottom.
#[test]
fn a_cell_16_maps_tiles_show_as_the_interpreters() {
    let source = format!(
        "{GAME}tiles ts (frame, slope, bars, checker)\n\
         map m cell 16 legend {{ 'f': frame, 's': slope, 'b': bars, 'c': checker }} \"\"\"\n\
         fsbc\ncbfs\nsfcb\n\"\"\"\n\
         scene S {{\n  map m\n  loop {{ yield }}\n}}\nstart S\n"
    );
    agree(
        "cell16",
        &source,
        &[("assets/tiles/ts.png", strip(16, 4))],
        3,
    );
}

/// A `cell 16` strip of eight kinds, one row of them: the kinds far along
/// it are the ones a wrong reading of the strip's width would misplace.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_wide_cell_16_strip_shows_as_the_interpreters() {
    let source = format!(
        "{GAME}tiles ts (a, b, c, d, e, f, g, h)\n\
         map m cell 16 legend {{ 'a': a, 'b': b, 'c': c, 'd': d, 'e': e, 'f': f, 'g': g, 'h': h }} \"\"\"\n\
         abcdefgh\nhgfedcba\n\"\"\"\n\
         scene S {{\n  map m\n  loop {{ yield }}\n}}\nstart S\n"
    );
    agree(
        "cell16-wide",
        &source,
        &[("assets/tiles/ts.png", strip(16, 8))],
        3,
    );
}

/// Two scenes, each with a tileset of its own, and a `goto` between them:
/// every tileset is resident, so the second scene's tiles show with the
/// first's still in place, and the first scene's are not drawn over.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_scene_change_that_swaps_tilesets_shows_as_the_interpreters() {
    let source = format!(
        "{GAME}tiles one (frame, slope)\ntiles two (bars, checker)\n\
         map m1 cell 8 legend {{ 'f': frame, 's': slope }} \"\"\"\n\
         fsfsfsfs\nsfsfsfsf\n\"\"\"\n\
         map m2 cell 8 legend {{ 'b': bars, 'c': checker }} \"\"\"\n\
         bcbcbcbc\ncbcbcbcb\ncccccccc\n\"\"\"\n\
         scene A {{\n  map m1\n  wait 2\n  goto B\n}}\n\
         scene B {{\n  map m2\n  loop {{ yield }}\n}}\n\
         start A\n"
    );
    let files = [
        ("assets/tiles/one.png", strip_of(8, &[0, 1])),
        ("assets/tiles/two.png", strip_of(8, &[2, 3])),
    ];
    agree("swap", &source, &files, 6);
}

/// A `ram` map after `settile`s: the cells a script changes show the
/// tiles of their new kinds.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_ram_maps_settile_shows_the_new_kinds_tile() {
    let source = format!(
        "{GAME}tiles ts (frame, slope, bars, checker)\n\
         map m cell 8 ram legend {{ 'f': frame }} \"\"\"\n\
         ffffffff\nffffffff\nffffffff\n\"\"\"\n\
         scene S {{\n  map m\n  wait 1\n  settile(m, 2, 1, ts.checker)\n  settile(m, 5, 2, ts.bars)\n  loop {{ yield }}\n}}\nstart S\n"
    );
    agree(
        "ram-settile",
        &source,
        &[("assets/tiles/ts.png", strip(8, 4))],
        5,
    );
}

/// A changing picture, with a few M-cycles of picture-invariant work before
/// it: the shot is the requested tick's, not one picked by the stop's line
/// or by running extra ticks (leaf LNiXGK).
#[test]
fn a_tile_shot_is_the_requested_tick_at_two_tick_costs() {
    for shift in [5, 6] {
        let source = format!(
            "{GAME}tiles ts (frame, slope, bars, checker)\n\
             map m cell 8 ram legend {{ 'f': frame }} \"\"\"\n\
             ffffffff\nffffffff\nffffffff\n\"\"\"\n\
             var t: u8 = 0\nvar spin: u16 = 0\n\
             proc burn(n: u16) {{ for i in 0..n {{ spin +%= 1 }} }}\n\
             scene S {{\n  map m\n  loop {{\n\
               burn({shift})\n\
               if t & 2 == 0 {{\n\
                 if t & 1 == 0 {{ settile(m, 2, 1, ts.frame) }} else {{ settile(m, 2, 1, ts.slope) }}\n\
               }} else {{\n\
                 if t & 1 == 0 {{ settile(m, 2, 1, ts.bars) }} else {{ settile(m, 2, 1, ts.checker) }}\n\
               }}\n\
               t += 1\n    yield\n  }}\n}}\nstart S\n"
        );
        let name = format!("tile-stop-{shift}");
        let Some((d, _)) = screens(&name, &source, &[("assets/tiles/ts.png", strip(8, 4))], 3)
        else {
            return;
        };
        assert!(d.is_empty(), "burn({shift}): {d:?}");
    }
}

/// A map past the screen, streamed by the camera as it moves: the
/// columns that scroll in show their tiles, the camera at rest when the
/// screens are compared.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_streamed_maps_tiles_show_as_the_interpreters() {
    let mut rows = String::new();
    for y in 0..20 {
        for x in 0..40 {
            rows.push(['f', 's', 'b', 'c'][(x / 3 + y / 2) % 4]);
        }
        rows.push('\n');
    }
    let source = format!(
        "{GAME}tiles ts (frame, slope, bars, checker)\n\
         map m cell 8 legend {{ 'f': frame, 's': slope, 'b': bars, 'c': checker }} \"\"\"\n\
         {rows}\"\"\"\n\
         scene S {{\n  map m\n  loop {{\n    if camera.x < 64 {{ camera.x += 2 }}\n    yield\n  }}\n}}\nstart S\n"
    );
    agree(
        "streamed",
        &source,
        &[("assets/tiles/ts.png", strip(8, 4))],
        60,
    );
}
