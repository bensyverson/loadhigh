//! Review rv121's probes of the sprites on the ROM (ab8d6422): a game whose
//! actors sit on every edge of the screen, at negative and fractional
//! positions, flipped, not `visible`, killed, killed after being drawn,
//! past one line's ten objects and past the table's forty, across two kinds
//! spawned out of declaration order, built as `ldh build` builds it and
//! compared with the interpreter's framebuffer pixel for pixel.
//!
//! Pong's screenshot test (pong_sprites.rs) samples five ticks of a game
//! with no flip, no `visible`, no actor leaving the table and fewer than
//! ten objects: with phase 6's flip ignored, its `visible` test removed
//! and `OamRest` made a bare `ret` (three mutants of sprites.asm at once),
//! it and the whole ldh-oracle gate still passed (rv121). These scenes
//! fail on each of those mutants and pass on ab8d6422.

use gbcli_protocol::{Op, PixelsArgs, RunArgs, ShotArgs, ShotReadArgs};
use ldh_oracle::gbcli::Serve;

use crate::built_roms::build;
use crate::support::{gbcli, workdir};

/// A 16x16 sheet of three declared frames, two drawn: frame 0 an `F`
/// whose right column mirrors its left (but for one dot), frame 1 a box.
const HERO: &str = "format gbcli-pixels 1
size 32 16
color . clear
color 1 #aaaaaa
color 2 #555555
color 3 #000000
rows 0 0
333333....333333................
3..............3................
3..............3..311111111111..
3........2.....3..111111111111..
3..............3..111111111111..
3..............3..113111111111..
3..............3..111111111111..
222222....222222..111111111111..
3..............3..111111111111..
3..............3..111111111111..
3..............3..111111111111..
3..............3..111111111111..
3..............3..111111111111..
3..............3..111111111112..
3.1..........1.3................
31............13................
";

/// An 8x16 sheet of one frame.
const BOX: &str = "format gbcli-pixels 1
size 8 16
color . clear
color 2 #555555
color 1 #aaaaaa
rows 0 0
22222222
2......2
2.1111.2
2.1..1.2
2.1..1.2
2.1111.2
2......2
22222222
........
...22...
...22...
........
........
..2222..
........
........
";

const EDGES: &str = r#"game Edges { target: dmg, edition: 1 }

sprite hero 16x16 from "hero.pixels" (stand, step, ghost)

pool hs: Hero[48]

actor Hero 16x16 sprite hero {
  id: u8 = 0
  life: u8 = 0
  every frame {
    if id == 7 { kill }
    if life == 1 { kill }
    if life > 1 { life -= 1 }
  }
}

scene Main {
  spawn Hero(pos: (-3.5, 20), id: 1) in hs
  spawn Hero(pos: (-15, 40), id: 2) in hs
  spawn Hero(pos: (-16, 60), id: 3) in hs
  spawn Hero(pos: (150.75, 20), id: 4) in hs
  spawn Hero(pos: (159, 40), id: 5) in hs
  spawn Hero(pos: (160, 60), id: 6) in hs
  spawn Hero(pos: (40, 40), id: 7) in hs
  spawn Hero(pos: (40, 80), flip: true, id: 8) in hs
  spawn Hero(pos: (120, 80), visible: false, id: 12) in hs
  spawn Hero(pos: (60, -7.5), id: 13) in hs
  spawn Hero(pos: (80, -16), id: 14) in hs
  spawn Hero(pos: (100, 136.25), id: 15) in hs
  spawn Hero(pos: (120, 144), id: 16) in hs
  spawn Hero(pos: (140, -15), id: 17) in hs
  spawn Hero(pos: (60, 100), life: 5, id: 18) in hs
  text "Z" at (0, 17)
  loop { yield }
}

start Main
"#;

const LIMITS: &str = r#"game Limits { target: dmg, edition: 1 }

sprite hero 16x16 from "hero.pixels" (stand, step, ghost)
sprite box 8x16 from "box.pixels" (b)

actor Box 8x16 sprite box {
  id: u8 = 0
}

actor Hero 16x16 sprite hero {
  id: u8 = 0
}

pool heroes: Hero[30]
pool boxes: Box[4]

scene Main {
  spawn Hero(pos: (20, 8)) in heroes
  spawn Box(pos: (20, 8)) in boxes
  spawn Box(pos: (44, 8)) in boxes
  spawn Hero(pos: (44, 8), flip: true) in heroes
  spawn Hero(pos: (0, 40)) in heroes
  spawn Hero(pos: (18, 40)) in heroes
  spawn Hero(pos: (36, 40)) in heroes
  spawn Hero(pos: (54, 40)) in heroes
  spawn Hero(pos: (72, 40)) in heroes
  spawn Hero(pos: (90, 40)) in heroes
  spawn Hero(pos: (108, 40)) in heroes
  spawn Hero(pos: (0, 64)) in heroes
  spawn Hero(pos: (18, 64)) in heroes
  spawn Hero(pos: (36, 64)) in heroes
  spawn Hero(pos: (54, 64)) in heroes
  spawn Hero(pos: (0, 88)) in heroes
  spawn Hero(pos: (18, 88)) in heroes
  spawn Hero(pos: (36, 88)) in heroes
  spawn Hero(pos: (54, 88)) in heroes
  spawn Hero(pos: (0, 112)) in heroes
  spawn Hero(pos: (18, 112)) in heroes
  spawn Hero(pos: (36, 112)) in heroes
  spawn Hero(pos: (54, 112)) in heroes
  spawn Hero(pos: (72, 112)) in heroes
  spawn Hero(pos: (90, 112)) in heroes
  text "Z" at (0, 17)
  loop { yield }
}

start Main
"#;

/// A gbcli pixel text as shades, its colors ranked lightest first.
pub(crate) fn shades_of(text: &str) -> (u32, u32, Vec<u8>) {
    let mut legend: Vec<(char, u32)> = Vec::new();
    let (mut w, mut h) = (0, 0);
    let mut grid: Vec<char> = Vec::new();
    let (mut ox, mut oy, mut row) = (0u32, 0u32, None::<u32>);
    for line in text.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words.as_slice() {
            ["size", a, b] => {
                w = a.parse().unwrap();
                h = b.parse().unwrap();
                grid = vec!['?'; (w * h) as usize];
            }
            ["color", c, v] => {
                let v = v.trim_start_matches('#');
                legend.push((
                    c.chars().next().unwrap(),
                    u32::from_str_radix(v, 16).unwrap(),
                ));
            }
            ["rows", x, y] => {
                ox = x.parse().unwrap();
                oy = y.parse().unwrap();
                row = Some(0);
            }
            [] => row = None,
            [pixels] if row.is_some() => {
                let r = row.unwrap();
                for (i, c) in pixels.chars().enumerate() {
                    grid[((oy + r) * w + ox + i as u32) as usize] = c;
                }
                row = Some(r + 1);
            }
            _ => {}
        }
    }
    let mut by_light = legend.clone();
    by_light.sort_by_key(|&(_, v)| std::cmp::Reverse(v));
    let shade = |c: char| by_light.iter().position(|&(k, _)| k == c).unwrap() as u8;
    (w, h, grid.into_iter().map(shade).collect())
}

/// The pixels where `name`'s ROM, after `frames` frames, differs from the
/// interpreter after `ticks` ticks, as `(x, y, interpreter, rom)`.
fn differences(
    name: &str,
    source: &str,
    ticks: u32,
    frames: u64,
) -> Option<Vec<(u32, u32, u8, u8)>> {
    let bin = gbcli()?;
    let work = workdir("rv121", name);
    std::fs::write(work.join("hero.pixels"), HERO).unwrap();
    std::fs::write(work.join("box.pixels"), BOX).unwrap();
    let parses = Box::leak(Box::new(vec![ldh_syntax::check(
        &format!("{name}.ldh"),
        source,
    )]));
    let checked = ldh_check::check(parses);
    let plan = ldh_assets::plan(checked.runnable().expect("checks"), &work);
    let art = ldh_assets::convert(&bin, &plan, &work.join("art")).expect("art converts");
    let lir = crate::built_roms::optimized(
        ldh_lower::lower_with_art(
            &checked,
            &ldh_assets::sheets(checked.runnable().unwrap(), &art, &[]),
        )
        .expect("lowers"),
    );
    let asm = ldh_gb::emit(&lir).expect("emits");
    let rom = build(&bin, &work, name, &asm)?;
    let mut interp = ldh_interp::Interp::new(&checked).unwrap();
    for _ in 0..ticks {
        interp.tick(&[]).unwrap();
    }
    let want = interp.frame(&art);
    let mut serve = Serve::start(&bin, &work, Some((&format!("rv121-{name}"), &rom))).unwrap();
    serve
        .call(Op::Run(RunArgs {
            frames: Some(frames),
            ..RunArgs::default()
        }))
        .ok();
    let png = work.join("rom.png");
    let text = work.join("rom.pixels");
    serve
        .call(Op::Shot(ShotReadArgs {
            shot: ShotArgs {
                path: png.display().to_string(),
                scale: Some(1),
                crop: None,
                live: false,
                any_frame: false,
                screen: false,
            },
            since: None,
        }))
        .unwrap();
    serve
        .call(Op::Pixels(PixelsArgs {
            file: png.display().to_string(),
            text: Some(text.display().to_string()),
            ..PixelsArgs::default()
        }))
        .unwrap();
    let (w, h, got) = shades_of(&std::fs::read_to_string(&text).unwrap());
    assert_eq!((w, h), (u32::from(want.width), u32::from(want.height)));
    Some(
        got.iter()
            .zip(&want.shades)
            .enumerate()
            .filter(|(_, (g, i))| g != i)
            .map(|(n, (g, i))| (n as u32 % w, n as u32 / w, *i, *g))
            .collect(),
    )
}

fn assert_agrees(name: &str, source: &str) {
    let Some(d) = differences(name, source, 10, 30) else {
        eprintln!("skipped: no gbcli or no RGBDS");
        return;
    };
    assert!(
        d.is_empty(),
        "{} pixels differ, the first (x, y, interpreter, ROM): {:?}",
        d.len(),
        &d[..d.len().min(8)]
    );
}

#[test]
#[ignore = "pre-release: rv121 probe, builds a ROM and runs it (seconds); green on ab8d6422, red on phase 6 mutants"]
fn prerelease_rv121_sprites_on_every_edge_agree_with_the_interpreter() {
    assert_agrees("edges", EDGES);
}

#[test]
#[ignore = "pre-release: rv121 probe, builds a ROM and runs it (seconds); green on ab8d6422"]
fn prerelease_rv121_sprite_limits_and_kind_order_agree_with_the_interpreter() {
    assert_agrees("limits", LIMITS);
}

/// F1 on the ROM: the same game with no `text`, so no glyphs, puts the
/// sheet's tiles at tile 0, which every cell of the cleared background
/// map shows; the interpreter shows those cells as shade 0.
/// Passes since leaf mMADUX: tile 0 stays blank, the sheets start at 2.
#[test]
fn rv121_sprites_without_text_leave_the_background_blank() {
    let source = EDGES.replace("  text \"Z\" at (0, 17)\n", "");
    assert_ne!(source, EDGES);
    assert_agrees("notext", &source);
}
