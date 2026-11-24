//! Review rv234's probe of commit 62a70bd2: the list `ldh run` and
//! `ldh test` hand a restore (`ldh_ir::sav::save_glyphs`) must hold every
//! glyph the ROM's save table numbers (`sav::game_glyphs`), and a glyph it
//! misses restores as the blank where the ROM draws the glyph (05
//! ▸ Save/SRAM, Revision 1365). The walk reaches a record's, a union's and
//! a table's values and every script, but no kind's or scene's field
//! default — a text the lowering numbers.

use gbcli_protocol::{FontAsset, FontGlyph, GlyphOrigin};
use ldh_interp::{Art, Interp, RunOptions};
use ldh_ir::sav;

use crate::support::coded_game;

const TEXT: &str = r#"game Rv234Field { target: dmg, edition: 1, sram: 8192 }
var t: text = "" saved
scene S {
  label: text = "Q"
  t = label
  save(0)
  t = ""
  restore(0)
  text t at (0, 0)
  wait 1
  loop { yield }
}
start S
"#;

/// A font whose glyph for `c` has `c`'s low byte in its top row and a full
/// second row, so a written cell never reads as empty (as rv226_probes
/// does).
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

/// The cell at (0, 0) after the restore, as the glyph's low byte, None for
/// an empty cell.
fn drawn(glyphs: Option<Vec<ldh_ir::ast::Glyph>>) -> Option<u8> {
    let parses = vec![ldh_syntax::check("rv234.ldh", &coded_game(TEXT))];
    let checked = ldh_check::check(&parses);
    assert!(
        checked.runnable().is_some(),
        "the program does not check: {:?}",
        checked
            .diagnostics
            .iter()
            .map(|d| d.message.clone())
            .collect::<Vec<_>>()
    );
    let lir = ldh_lower::lower(&checked).expect("lowers");
    let options = RunOptions {
        save_glyphs: glyphs,
        ..RunOptions::default()
    };
    let mut interp = Interp::start(&checked, &options).expect("power-on");
    for _ in 0..3 {
        interp.tick(&[]).expect("a tick");
    }
    let mut art = Art::default();
    art.fonts.insert("coded".into(), coded_font(&lir.font));
    let frame = interp.frame(&art);
    let (w, shades) = (usize::from(frame.width), &frame.shades);
    let px = |x: usize, y: usize| shades[(y * w) + x];
    let byte = (0..8).fold(0u8, |acc, x| (acc << 1) | u8::from(px(x, 0) == 3));
    (0..8).all(|x| px(x, 1) == 3).then_some(byte)
}

/// `Q` is the scene's field default, so it is in the save table, and the
/// saved record holds its code. A BMP scalar needs no table to restore —
/// with no glyphs handed, every scalar is the char its code decodes to, so
/// the restore draws `Q` — while the list the hosts hand misses `Q`, so
/// `ldh run` and `ldh test` restore the blank where the ROM's table draws
/// `Q`, a same-build save whose restore this commit made wrong.
#[test]
fn a_scene_field_defaults_glyph_is_the_hosts_or_it_restores_blank() {
    let parses = vec![ldh_syntax::check("rv234.ldh", &coded_game(TEXT))];
    let checked = ldh_check::check(&parses);
    let lir = ldh_lower::lower(&checked).expect("lowers");
    let table = sav::game_glyphs(&lir.font, &lir.fonts);
    assert!(table.contains(&'Q'), "the save table numbers Q: {table:?}");
    // The control: the table's own list draws the restored glyph.
    let table_glyphs: Vec<ldh_ir::ast::Glyph> = table
        .iter()
        .copied()
        .map(ldh_ir::ast::Glyph::Char)
        .collect();
    assert_eq!(drawn(Some(table_glyphs)), Some(b'Q'), "the table's");
    // No glyphs handed kept every scalar, and this scalar is of the BMP,
    // so a run before this commit drew Q too.
    assert_eq!(drawn(None), Some(b'Q'), "no glyphs: the char its code is");
    // The hosts' list, `ldh run`'s and `ldh test`'s, must hold Q too.
    let host = sav::save_glyphs(&checked.typed);
    assert!(
        host.contains(&ldh_ir::ast::Glyph::Char('Q')),
        "the walk misses Q: {host:?}"
    );
    assert_eq!(
        drawn(Some(host)),
        Some(b'Q'),
        "a glyph the table numbers must not restore as the blank"
    );
}
