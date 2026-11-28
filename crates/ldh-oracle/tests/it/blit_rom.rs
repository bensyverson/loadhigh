//! Leaf fhzloS: `blit(picture, col, row)` on the ROM (04 §7; question 520
//! (a); patterns.md Errata 260). The queue's charges and tears compared
//! with the interpreter's, the pictures' art absent (both executors show
//! a picture with no art blank); and the screen pixel for pixel with the
//! picture converted by ldh-assets, its tiles placed past the sprites' and
//! numbered by the lowering, the interpreter drawing the same art.

use ldh_ir::Input;
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

use crate::built_roms::build;
use crate::rv114_probes::{must_agree, ticks};
use crate::support::{gbcli, workdir};

const GAME: &str = "game G { target: dmg, edition: 1 }\n";

/// A 32x16 picture, 4 by 2 tiles: each tile a pattern of its own but the
/// last two of the bottom row, which repeat the first two of the top, so
/// gbcli keeps six tiles and the map repeats two.
fn picture() -> String {
    let shade = |tile: usize, x: usize, y: usize| -> char {
        let t = match tile {
            6 => 0,
            7 => 1,
            t => t,
        };
        match (t, x, y) {
            (0, _, _) if x == y => '3',
            (0, _, _) => '.',
            (1, _, _) if x < 4 => '1',
            (1, _, _) => '2',
            (2, _, _) if (x + y).is_multiple_of(2) => '3',
            (2, _, _) => '1',
            (3, _, _) if !(2..=5).contains(&y) => '2',
            (3, _, _) => '.',
            (4, _, _) if x == 0 || x == 7 || y == 0 || y == 7 => '3',
            (4, _, _) => '2',
            _ if y.is_multiple_of(3) => '1',
            _ => '.',
        }
    };
    let mut rows = String::new();
    for y in 0..16 {
        for x in 0..32 {
            rows.push(shade((y / 8) * 4 + x / 8, x % 8, y % 8));
        }
        rows.push('\n');
    }
    format!(
        "format gbcli-pixels 1\nsize 32 16\ncolor . #ffffff\ncolor 1 #aaaaaa\ncolor 2 #555555\ncolor 3 #000000\nrows 0 0\n{rows}"
    )
}

/// A small solid picture, 16x16, for the table's other row.
fn small() -> String {
    let rows: String = (0..16).map(|_| "1111111111111111\n").collect();
    format!("format gbcli-pixels 1\nsize 16 16\ncolor 1 #aaaaaa\nrows 0 0\n{rows}")
}

/// A solid picture the whole screen's size, 160x144: its 18 entries of 20
/// are more than a drain, so its blit's charge shows beyond the tick.
fn wide() -> String {
    let rows: String = (0..144).map(|_| "3".repeat(160) + "\n").collect();
    format!("format gbcli-pixels 1\nsize 160 144\ncolor 3 #000000\nrows 0 0\n{rows}")
}

fn declared(body: &str, settings: &str) -> String {
    format!(
        "{GAME}picture pic 32x16 from \"pic.pixels\"\nscene S{settings} {{\n{body}  loop {{ yield }}\n}}\nstart S\n"
    )
}

// ---- the queue: charges, tears, the LCD-off first tick ----------------------

#[test]
fn a_blit_in_the_first_tick_agrees() {
    must_agree(
        "blit-first",
        &declared("  blit(pic, 0, 0)\n", ""),
        &ticks(4),
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_blit_in_a_later_tick_agrees() {
    must_agree(
        "blit-later",
        &declared(
            "  wait 2\n  blit(pic, 3, 5)\n  wait 1\n  blit(pic, 28, 30)\n",
            "",
        ),
        &ticks(6),
    );
}

/// A column and a row computed at run time, through a proc's parameters.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_blit_at_a_computed_cell_in_a_routine_agrees() {
    let src = format!(
        "{GAME}picture pic 32x16 from \"pic.pixels\"\nvar k: u8 = 1\nproc put(c: u8, r: u8) {{ blit(pic, c, r) }}\nscene S {{\n  wait 1\n  put(k * 6, k + 2)\n  k += 1\n  wait 1\n  put(k * 6, k + 2)\n  loop {{ yield }}\n}}\nstart S\n"
    );
    must_agree("blit-routine", &src, &ticks(5));
}

/// Six blits in one tick are more than a drain: the group tears, opted
/// in by the scene's `allow tear`, and by a block.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_blits_past_a_drain_tear_as_the_interpreters_do() {
    let six = (0..6)
        .map(|i| format!("    blit(pic, {}, {})\n", i * 4, i * 2))
        .collect::<String>();
    must_agree(
        "blit-tear-scene",
        &declared(&format!("  wait 1\n{six}  wait 1\n"), " allow tear"),
        &ticks(6),
    );
    must_agree(
        "blit-tear-block",
        &declared(
            &format!("  wait 1\n  allow tear {{\n{six}  }}\n  wait 1\n"),
            "",
        ),
        &ticks(6),
    );
}

/// `blit(arts[k].art, …)` with a row `k` computed at run time (03 ▸ Asset
/// handles; leaf 93KHGh): each row's picture is queued, its width's entries
/// and charge the interpreter's.
const TABLE: &str = "game G { target: dmg, edition: 1 }
picture small 16x16 from \"small.pixels\"
picture wide 160x144 from \"wide.pixels\"
record Art { art: picture }
table arts: Art (art) {
  small
  wide
}
var k: u8 = 0
scene S allow tear {
  wait 1
  k = 1
  blit(arts[k].art, 0, 0)
  wait 1
  k = 0
  blit(arts[k].art, 8, 8)
  wait 1
  loop { yield }
}
start S
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_blit_of_a_picture_held_in_a_table_cell_agrees() {
    must_agree("blit-table", TABLE, &ticks(7));
}

/// The same two pictures' art: the row's picture is the one drawn, pixel
/// for pixel as the interpreter draws it.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_art_of_a_picture_held_in_a_table_cell_shows_as_the_interpreters() {
    screens_agree_with(
        "table-screen",
        TABLE,
        &[("small.pixels", small()), ("wide.pixels", wide())],
        2,
        6,
    );
}

// ---- the screen, with the picture's art -------------------------------------

/// `source` after `ticks` ticks on both executors, the pictures converted
/// from `files`: the pixels that differ, at most a few, and how many of
/// the interpreter's are not shade 0; None when the test skips.
fn screen_with(
    name: &str,
    source: &str,
    files: &[(&str, String)],
    count: usize,
    ticks: u32,
) -> Option<(Vec<String>, usize)> {
    let bin = gbcli()?;
    let work = workdir("blit-screen", name);
    for (file, text) in files {
        std::fs::write(work.join(file), text).unwrap();
    }
    let parses = Box::leak(Box::new(vec![ldh_syntax::check(
        &format!("{name}.ldh"),
        source,
    )]));
    let checked = ldh_check::check(parses);
    let typed = checked.runnable().expect("checks");
    let plan = ldh_assets::plan(typed, &work);
    let art = ldh_assets::convert(&bin, &plan, &work.join("art")).expect("art converts");
    let pictures = ldh_assets::pictures(typed, &art);
    assert_eq!(pictures.len(), count, "{name}: the pictures' art");
    let lir = crate::built_roms::optimized(
        ldh_lower::lower_with_pictures(&checked, &[], &[], &pictures).expect("lowers"),
    );
    assert!(
        lir.pictures.iter().any(|p| !p.tiles.is_empty()),
        "{name}: the picture's tiles are placed"
    );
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
fn screens_agree_with(
    name: &str,
    source: &str,
    files: &[(&str, String)],
    count: usize,
    ticks: u32,
) {
    let Some((d, drawn)) = screen_with(name, source, files, count, ticks) else {
        eprintln!("skipped {name}: no gbcli or RGBDS");
        return;
    };
    assert!(
        drawn > 100,
        "{name}: the interpreter draws the picture ({drawn})"
    );
    assert!(
        d.is_empty(),
        "{name} after {ticks} ticks:\n{}",
        d.join("\n")
    );
}

#[track_caller]
fn screens_agree(name: &str, source: &str, ticks: u32) {
    screens_agree_with(name, source, &[("pic.pixels", picture())], 1, ticks);
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_blitted_picture_shows_as_the_interpreters() {
    screens_agree(
        "shown",
        &declared("  blit(pic, 0, 0)\n  wait 1\n  blit(pic, 7, 9)\n", ""),
        4,
    );
}

/// A changing picture, with a few M-cycles of picture-invariant work before
/// it: the shot is the requested tick's, not one picked by the stop's line
/// or by running extra ticks (leaf LNiXGK).
#[test]
fn a_blit_shot_is_the_requested_tick_at_two_tick_costs() {
    for shift in [5, 6] {
        let source = format!(
            "{GAME}picture pic 32x16 from \"pic.pixels\"\n\
             var t: u8 = 0\nvar spin: u16 = 0\n\
             proc burn(n: u16) {{ for i in 0..n {{ spin +%= 1 }} }}\n\
             scene S {{\n  loop {{\n\
               burn({shift})\n    blit(pic, t, 0)\n    t += 1\n    yield\n  }}\n}}\nstart S\n"
        );
        let name = format!("blit-stop-{shift}");
        let Some((d, _)) = screen_with(&name, &source, &[("pic.pixels", picture())], 1, 3) else {
            return;
        };
        assert!(d.is_empty(), "burn({shift}): {d:?}");
    }
}

/// Beside text, whose glyphs take the tiles before the pictures'.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_picture_beside_text_shows_as_the_interpreters() {
    screens_agree(
        "beside-text",
        &declared("  blit(pic, 2, 3)\n  text \"   \" at (0, 0)\n", ""),
        3,
    );
}
