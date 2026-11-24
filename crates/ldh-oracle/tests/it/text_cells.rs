//! Review rv119 F3 (leaf XaCYck): the glyphs a built ROM writes into the
//! background map, compared cell by cell with what the interpreter's
//! screen shows, through the game font's numbering (09 ▸ Subsetting and
//! numbering: a cell holds its glyph's number). The oracle's trace carries
//! the display's backlog and tears but no cell, so before this a `TextLit`
//! that stored 0 for every glyph agreed everywhere. The interpreter's
//! cells are read from its framebuffer, drawn in a made-up font whose
//! glyph for each character spells the character's code in its top row.

use gbcli_protocol::{FontAsset, FontGlyph, GlyphOrigin, Op, ReadArgs};
use ldh_ir::{Input, lir};
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

use crate::built_roms::build;
use crate::support::{coded_game, gbcli, workdir};

const TEXTS: &str = r#"game TextCells { target: dmg, edition: 1 }
var a: u8 = 7
var b: u8 = 250
var nines: u8 = 99
var zero_tens: u8 = 108
scene Main {
  text "HELLO, PONG" at (1, 1)
  wait 1
  text "A{a} B{b}" at (2, 3)
  center("MIDDLE ROW", 6)
  text "XYZ" at (17, 17)
  text "C{nines} D{zero_tens}" at (1, 5)
  wait 1
  a += 40
  text "A{a}" at (2, 4)
  loop { yield }
}
start Main
"#;

/// A font of `chars` whose glyph for `c` has `c`'s code in its top row
/// and a full second row, so a written cell never reads as empty.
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
                rows: [c as u8, 0xFF, 0, 0, 0, 0, 0, 0],
                origin: GlyphOrigin::Drawn,
            })
            .collect(),
    }
}

/// The character each visible cell of the interpreter's frame shows, read
/// back from the coded font's top row; None for a cell with no glyph.
fn interp_cells(shades: &[u8], width: usize, cols: usize, rows: usize) -> Vec<Option<char>> {
    let mut out = Vec::new();
    for r in 0..rows {
        for c in 0..cols {
            let px = |x: usize, y: usize| shades[(r * 8 + y) * width + c * 8 + x];
            let byte = (0..8).fold(0u8, |acc, x| (acc << 1) | u8::from(px(x, 0) == 3));
            let marked = (0..8).all(|x| px(x, 1) == 3);
            out.push(marked.then_some(byte as char));
        }
    }
    out
}

#[test]
fn the_roms_map_cells_hold_the_glyphs_the_interpreter_shows() {
    let Some(differ) = cell_differences("cells", TEXTS, 6) else {
        return;
    };
    assert!(differ.is_empty(), "{}", differ.join("\n"));
}

/// Each visible map cell where `source`'s built ROM, after `ticks` ticks,
/// holds another glyph than the interpreter shows; None when the test
/// skips (no gbcli or no RGBDS).
pub fn cell_differences(name: &str, source: &str, ticks: u32) -> Option<Vec<String>> {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return None;
    };
    let parses = vec![ldh_syntax::check(
        &format!("{name}.ldh"),
        &coded_game(source),
    )];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    let asm = ldh_gb::emit(&lir).expect("emits");
    let work = workdir("text-cells", name);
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
    let (cols, rows) = (20usize, 18usize);
    let reads = (0..rows)
        .flat_map(|r| (0..cols).map(move |c| format!("u8[${:04X}]", 0x9800 + 32 * r + c)))
        .collect();
    let body = serve
        .call(Op::Read(ReadArgs {
            reads,
            since: None,
            allow_uninit: false,
        }))
        .unwrap();
    let rom_cells: Vec<u8> = body
        .reads
        .unwrap()
        .into_iter()
        .map(|r| r.value.expect("a map byte") as u8)
        .collect();
    let mut interp = ldh_interp::Interp::new(&checked).unwrap();
    for _ in 0..ticks {
        interp.tick(&[]).unwrap();
    }
    let mut art = ldh_interp::Art::default();
    art.fonts.insert("coded".into(), coded_font(&lir.font));
    let frame = interp.frame(&art);
    let shown = interp_cells(&frame.shades, usize::from(frame.width), cols, rows);
    assert!(shown.iter().flatten().count() > 30, "the texts show");
    let mut differ = Vec::new();
    for (i, (&got, want)) in rom_cells.iter().zip(&shown).enumerate() {
        // A cell never written holds the blank tile on the ROM; glyph
        // numbers start past it.
        let want_number = match want {
            // The coded font keeps a character's low byte (coded_font),
            // so ▶ (U+25B6) reads back as U+00B6.
            Some(c) => {
                let low = |c: char| c as u32 as u8;
                lir::FIRST_GLYPH
                    + lir
                        .font
                        .iter()
                        .position(|&f| low(f) == low(*c))
                        .expect("a font glyph") as u8
            }
            None => lir::BLANK_TILE,
        };
        if got != want_number {
            differ.push(format!(
                "cell ({}, {}): ROM glyph {got}, interpreter {want:?} (glyph {want_number})",
                i % cols,
                i / cols
            ));
        }
    }
    Some(differ)
}
