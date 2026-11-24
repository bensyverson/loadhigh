//! The fixed layer's window segments (patterns.md Errata 21, 112, 229;
//! 06 ▸ Interrupts ▸ Window and sprites at a split): hud.asm's splits, on
//! when any scene shows a fixed layer, each scene's table of splits in
//! ROM0 and pointed at at the scene's start.

use ldh_ir::lir::{Program, Scene};

use crate::EmitError;
use crate::asm::Asm;

/// hud.asm, embedded after the write queue's layer, whose LCDC it reads.
pub(crate) const HUD: &str = include_str!("hud.asm");

/// The screen's rows (dmg).
const SCREEN_ROWS: u8 = 18;

/// Whether the program has a window to show.
pub(crate) fn any(p: &Program) -> bool {
    p.scenes.iter().any(|s| s.window_rows != 0)
}

/// One split: at line `line` (in its HBlank, for the next line), WX
/// becomes `wx` and LCDC gains `obj` (objects on below a top HUD).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Split {
    pub(crate) line: u8,
    pub(crate) wx: &'static str,
    pub(crate) obj: bool,
}

/// Scene `s`'s splits in line order, and the window's first line (WY):
/// each run of shown rows from row A to row B is entered at line 8A − 1
/// (unless it is the first, which WY starts) and left at line 8B − 1
/// (unless it reaches the last row), and a top HUD's N rows turn objects
/// on at line 8N − 1.
pub(crate) fn splits(s: &Scene) -> (u8, Vec<Split>) {
    let shown = |r: u8| s.window_rows & (1 << r) != 0;
    let mut out: Vec<Split> = Vec::new();
    let mut first = None;
    for r in 0..SCREEN_ROWS {
        let above = r > 0 && shown(r - 1);
        if shown(r) && !above {
            match first {
                None => first = Some(r),
                Some(_) => out.push(Split {
                    line: 8 * r - 1,
                    wx: "WX_SHOWN",
                    obj: false,
                }),
            }
        } else if !shown(r) && above {
            out.push(Split {
                line: 8 * r - 1,
                wx: "WX_HIDDEN",
                obj: false,
            });
        }
    }
    let n = s.hud_rows.min(SCREEN_ROWS);
    if n > 0 {
        let line = 8 * n - 1;
        match out.iter_mut().find(|x| x.line == line) {
            Some(x) => x.obj = true,
            None => {
                // Within a segment: WX stays as it is.
                out.push(Split {
                    line,
                    wx: "WX_SHOWN",
                    obj: true,
                });
                out.sort_by_key(|x| x.line);
            }
        }
    }
    (8 * first.unwrap_or(0), out)
}

/// Scene `s`'s WY and LCDC for each frame's line 0: the window off and
/// objects on in a scene with none.
fn frame(s: &Scene) -> (u8, &'static str) {
    if s.window_rows == 0 {
        (0, "LCDC_SHOWN")
    } else if s.hud_rows > 0 {
        (splits(s).0, "(LCDC_SHOWN | LCDC_WINDOW) & ~LCDC_OBJ")
    } else {
        (splits(s).0, "LCDC_SHOWN | LCDC_WINDOW")
    }
}

/// The LCDC scene `s` has on a shown line `line`, as an assembler
/// expression: [`frame`]'s, and objects on from the line below a top HUD's
/// rows (hud.asm turns them on in the HBlank of the line before). A `show`
/// band writes LCDC whole, so it needs the bits a split would otherwise
/// have set (raster_show.rs).
pub(crate) fn shown_lcdc(s: &Scene, line: u8) -> &'static str {
    if s.window_rows == 0 {
        "LCDC_SHOWN"
    } else if s.hud_rows > 0 && u16::from(line) >= 8 * u16::from(s.hud_rows.min(SCREEN_ROWS)) {
        "LCDC_SHOWN | LCDC_WINDOW"
    } else {
        frame(s).1
    }
}

/// `HUD`, which runtime.asm and queue.asm read, when a scene shows a
/// window.
pub(crate) fn constants(a: &mut Asm, p: &Program) -> Result<(), EmitError> {
    if !any(p) {
        return Ok(());
    }
    if p.queue.is_none() {
        return Err(EmitError::Lir("a HUD with no write queue's layer".into()));
    }
    if p.scenes.iter().any(|s| s.window_rows >> SCREEN_ROWS != 0) {
        return Err(EmitError::Lir("a window past the screen's 18 rows".into()));
    }
    a.op("DEF HUD EQU 1");
    Ok(())
}

/// Scene `si`'s table's label.
fn table(si: usize) -> String {
    format!("HudTable{si}")
}

/// Each scene's table of splits (hud.asm), after the HUD routines.
pub(crate) fn data(a: &mut Asm, p: &Program, file: &str) {
    if !any(p) {
        return;
    }
    a.section(file, 1, "hud tables", "ROM0");
    // HudTable doubles the scene's index in a byte.
    a.op(format!(
        "ASSERT {} <= 128, \"a HUD's table index past a byte\"",
        p.scenes.len()
    ));
    a.label("HudTables:");
    for si in 0..p.scenes.len() {
        a.op(format!("dw {}", table(si)));
    }
    for (si, s) in p.scenes.iter().enumerate() {
        // The window map's rows the scene shows, which its display-off
        // start blanks (hud.asm ▸ HudBlank), just before its table.
        a.op(format!("db {}", s.window_rows.count_ones()));
        a.label(format!("{}:", table(si)));
        let (wy, lcdc) = frame(s);
        if s.window_rows == 0 {
            a.op(format!("db {wy}, {lcdc}, $FF"));
            continue;
        }
        let splits = splits(s).1;
        let first = splits.first().map_or("$FF".into(), |x| x.line.to_string());
        a.op(format!("db {wy}, {lcdc}, {first}"));
        for (i, x) in splits.iter().enumerate() {
            let next = splits
                .get(i + 1)
                .map_or("$FF".into(), |n| n.line.to_string());
            let obj = if x.obj { "LCDC_SHOWN & LCDC_OBJ" } else { "0" };
            a.op(format!("db {}, {obj}, {next}", x.wx));
        }
    }
}

/// Scene `si`'s table, shown from the first frame taken after its start
/// (hud.asm ▸ HudTake), as its bands' schedule is (raster.rs ▸
/// scene_start): a VBlank before then, a lag frame after a seamless
/// start, shows the last scene's window over its frame.
pub(crate) fn scene_start(a: &mut Asm, p: &Program, si: usize) {
    if !any(p) {
        return;
    }
    let (wy, lcdc) = frame(&p.scenes[si]);
    a.op(format!("ld a, {si}"));
    a.op("ld [wHudNext], a");
    a.op(format!("ld a, {wy}"));
    a.op("ld [wHudNext + 1], a");
    a.op(format!("ld a, {lcdc}"));
    a.op("ld [wHudNext + 2], a");
    a.op(format!("ld a, LOW({} + 2)", table(si)));
    a.op("ld [wHudNext + 3], a");
    a.op(format!("ld a, HIGH({} + 2)", table(si)));
    a.op("ld [wHudNext + 4], a");
    // Blanked in the display-off gap; a seamless start, which has none,
    // takes it back (seamless.rs ▸ layer).
    a.op("ld a, 1");
    a.op("ld [wHudBlank], a");
}
