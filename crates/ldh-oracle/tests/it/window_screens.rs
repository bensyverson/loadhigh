//! Leaf VP90fG: the fixed layer's window segments on the ROM, compared
//! with the interpreter's screen pixel for pixel (04 §7; patterns.md
//! Errata 229): a top HUD's overlay, a bottom HUD, a `messages` box beside
//! a top HUD or above the last row. The program is given a `coded` game font with no art (support::coded_game), so
//! after it runs the test pokes a made-up font's glyphs into its tile
//! data (each glyph's top row spells its character's code, as
//! text_cells.rs's), and draws the interpreter's frame in the same font:
//! a window shown on the wrong lines, or a segment's rows read from the
//! wrong window-map rows, differs in pixels.

use gbcli_protocol::{FontAsset, FontGlyph, GlyphOrigin, Op, WriteArg, WriteArgs, WriteKind};
use ldh_ir::{Input, lir};
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

use crate::built_roms::build;
use crate::rv114_probes::must_agree;
use crate::support::{coded_game, gbcli, workdir};

/// A glyph's eight rows: its code, then a full row, so no written cell
/// reads as blank.
fn glyph_rows(c: char) -> [u8; 8] {
    [(c as u32 & 0xFF) as u8, 0xFF, 0x81, 0, 0, 0, 0, 0]
}

fn coded_font(chars: &[char]) -> FontAsset {
    FontAsset {
        source: "coded".into(),
        label: "Coded".into(),
        fixed: true,
        glyphs: chars
            .iter()
            .map(|&c| FontGlyph {
                key: c.to_string(),
                width: 8,
                rows: glyph_rows(c),
                origin: GlyphOrigin::Drawn,
            })
            .collect(),
    }
}

/// `source` after `ticks` ticks on both executors: the screen pixels
/// that differ, each as "(x, y): ROM s, interpreter t", at most a few;
/// None when the test skips.
pub(crate) fn screen_differences(name: &str, source: &str, ticks: u32) -> Option<Vec<String>> {
    screen_differences_with(name, source, ticks, &[])
}

/// [`screen_differences`] with the BGP byte each declared palette is, as
/// gbcli would answer them (`bg.pal` draws through it on both sides).
pub(crate) fn screen_differences_with(
    name: &str,
    source: &str,
    ticks: u32,
    palettes: &[(&str, u8)],
) -> Option<Vec<String>> {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return None;
    };
    let parses = vec![ldh_syntax::check(
        &format!("{name}.ldh"),
        &coded_game(source),
    )];
    let checked = ldh_check::check(&parses);
    let bytes: Vec<lir::PaletteArt> = palettes
        .iter()
        .map(|&(name, byte)| lir::PaletteArt {
            name: name.into(),
            byte,
        })
        .collect();
    let host = ldh_lower::HostArt {
        palettes: &bytes,
        ..Default::default()
    };
    let lir =
        crate::built_roms::optimized(ldh_lower::lower_with_host(&checked, &host).expect("lowers"));
    let asm = ldh_gb::emit(&lir).expect("emits");
    let work = workdir("window-screens", name);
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
    // The font's glyphs, in the tile data the background and the window
    // read (LCDC bit 4 clear: ids 0 to 127 at $9000, 128 up at $8800), each
    // row in both planes (shade 3).
    let bytes: Vec<u8> = lir
        .font
        .iter()
        .flat_map(|&c| glyph_rows(c).into_iter().flat_map(|b| [b, b]))
        .collect();
    let writes: Vec<WriteArg> = lir::background_runs(u16::from(lir::FIRST_GLYPH), lir.font.len())
        .into_iter()
        .map(|(address, at, n)| WriteArg {
            kind: WriteKind::Poke,
            target: format!("${address:04X}"),
            bytes: bytes[at * 16..(at + n) * 16].to_vec(),
        })
        .collect();
    if !writes.is_empty() {
        serve.call(Op::Write(WriteArgs { writes })).unwrap();
    }
    let tag = format!("after-{ticks}");
    crate::rv168_probes::shot(&mut serve, &work, &tag);
    let got =
        gray_shades(&std::fs::read_to_string(work.join(format!("rom-{tag}.pixels"))).unwrap());

    let mut interp = ldh_interp::Interp::new(&checked).unwrap();
    for _ in 0..ticks {
        interp.tick(&[]).unwrap();
    }
    let mut art = ldh_interp::Art::default();
    art.fonts.insert("coded".into(), coded_font(&lir.font));
    for &(name, byte) in palettes {
        art.palettes.insert(name.into(), byte);
    }
    let want = interp.frame(&art);
    assert_eq!(got.len(), want.shades.len(), "{name}: the screens' sizes");
    let width = usize::from(want.width);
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
    Some(out)
}

/// A gbcli pixel text of grays as shades 0 (white) to 3 (black), by each
/// color's own value: rv121_probes.rs's `shades_of` ranks the colors an
/// image holds, so a screen of two colors reads black as shade 1.
pub(crate) fn gray_shades(text: &str) -> Vec<u8> {
    let mut legend: Vec<(char, u8)> = Vec::new();
    let mut w = 0usize;
    let mut grid: Vec<u8> = Vec::new();
    let (mut ox, mut oy, mut row) = (0usize, 0usize, None::<usize>);
    for line in text.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words.as_slice() {
            ["size", a, b] => {
                w = a.parse().unwrap();
                grid = vec![0; w * b.parse::<usize>().unwrap()];
            }
            ["color", c, v] => {
                let v = u32::from_str_radix(v.trim_start_matches('#'), 16).unwrap();
                let gray = (v & 0xFF) as u8;
                let shade = 3 - ((u16::from(gray) + 42) / 85) as u8;
                legend.push((c.chars().next().unwrap(), shade));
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
                    let shade = legend.iter().find(|&&(k, _)| k == c).unwrap().1;
                    grid[(oy + r) * w + ox + i] = shade;
                }
                row = Some(r + 1);
            }
            _ => {}
        }
    }
    grid
}

fn screens_agree(name: &str, source: &str, ticks: &[u32]) {
    for &t in ticks {
        let Some(d) = screen_differences(&format!("{name}-{t}"), source, t) else {
            return;
        };
        assert!(d.is_empty(), "{name} after {t} ticks:\n{}", d.join("\n"));
    }
}

/// Text on the fixed layer and the background in every kind of row: a
/// fixed row covers the background's text there, every other row shows
/// it.
fn program(settings: &str, fixed_rows: &[u8], bg_rows: &[u8]) -> String {
    let mut body = String::new();
    for &r in fixed_rows {
        body.push_str(&format!("  text \"F{r}AB\" at (1, {r}) on fixed\n"));
    }
    for &r in bg_rows {
        body.push_str(&format!("  text \"B{r}XYZ\" at (6, {r}) on bg\n"));
    }
    format!(
        "game W {{ target: dmg, edition: 1 }}\nscene S {{\n{settings}\n{body}  loop {{ yield }}\n}}\nstart S\n"
    )
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_top_hud_shows_as_the_interpreters() {
    let src = program("  hud top 2", &[0, 1], &[0, 1, 2, 9]);
    screens_agree("top", &src, &[3]);
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_top_huds_overlay_shows_as_the_interpreters() {
    let src = program("  hud top 1 overlay 9..11", &[0, 9, 10], &[0, 5, 9, 11, 12]);
    screens_agree("overlay", &src, &[3]);
    must_agree("overlay-trace", &src, &crate::rv114_probes::ticks(6));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_one_row_overlay_reaching_the_last_row_shows_as_the_interpreters() {
    let src = program("  hud top 1 overlay 17", &[0, 17], &[3, 16, 17]);
    screens_agree("overlay-last", &src, &[3]);
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_bottom_hud_shows_as_the_interpreters() {
    let src = program("  hud bottom 2", &[16, 17], &[3, 15, 16]);
    screens_agree("bottom", &src, &[3]);
    must_agree("bottom-trace", &src, &crate::rv114_probes::ticks(6));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_top_and_a_bottom_hud_show_as_the_interpreters() {
    let src = program("  hud top 1\n  hud bottom 1", &[0, 17], &[0, 8, 17]);
    screens_agree("top-bottom", &src, &[3]);
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_box_beside_a_top_hud_shows_as_the_interpreters() {
    let src = program(
        "  hud top 1\n  messages rows 3 at row 15",
        &[0, 15, 17],
        &[5, 14, 15],
    );
    screens_agree("box-hud", &src, &[3]);
    must_agree("box-hud-trace", &src, &crate::rv114_probes::ticks(6));
}

#[test]
fn a_box_above_the_last_row_shows_as_the_interpreters() {
    let src = program("  messages rows 3 at row 10", &[10, 12], &[9, 10, 13]);
    screens_agree("box-mid", &src, &[3]);
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_box_against_a_top_hud_shows_as_the_interpreters() {
    let src = program(
        "  hud top 2\n  messages rows 16 at row 2",
        &[0, 2, 17],
        &[1, 2, 17],
    );
    screens_agree("box-against", &src, &[3]);
}
