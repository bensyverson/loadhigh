//! Leaf s8iaXZ: the write margin of a `show` line's LCDC write, and of the
//! scroll write it shares a handler with (a `show` band by line beside both
//! scroll bands by line is refused: its margins fit here, but the entry
//! after such a stretch is too late in show_rom.rs's full-drain case; 05
//! Revision 1790) (05 Revision 1790; the shape of
//! raster_rom.rs ▸ both_by_line_second_write_lands_before_the_next_line_is_drawn).
//! With ten objects on the measured lines (the longest mode 3, so the
//! shortest HBlank) and a main loop that never halts, every write of a
//! handler must land before the next line's drawing starts. Prints each
//! register's worst write, in ticks into its line (912 a line; the next
//! line's mode 3 starts at 1072), and the margin in M-cycles (8 ticks).

use gbcli_protocol::{Op, PpuModeView, RunArgs};
use ldh_ir::lir::{ArtObject, SheetArt};
use ldh_oracle::gbcli::Serve;

use crate::built_roms::build;
use crate::support::{gbcli, workdir};

/// The next line's drawing starts this many ticks into it.
const NEXT_DRAWING: u64 = 912 + 160;

fn ball_art() -> Vec<SheetArt> {
    vec![SheetArt {
        name: "ball".into(),
        tiles: vec![0xFF; 2 * 16],
        width: 8,
        height: 16,
        frames: vec![vec![ArtObject {
            dx: 0,
            dy: 0,
            tile: 0,
            flip_x: false,
            flip_y: false,
        }]],
    }]
}

/// A scene with a `show` band by line over lines 8..136 that changes
/// every tick, the scroll bands `extra` names (each over the same
/// lines), ten objects on lines 48 to 63 and a main loop that spins.
fn program(bands: &str, names: &str) -> String {
    format!(
        r#"game Margin {{ target: dmg, edition: 1 }}
sprite ball 8x8 (dot)
let WAVE: u8[32] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1, 0, 255, 254, 253, 252, 251, 250, 249, 248, 249, 250, 251, 252, 253, 254, 255]
var t: u8 = 0
var i: u16 = 0
raster curtain show {{
  lines 8..136: ((line +% t) & 3) != 0
}}
{bands}
actor Ball 8x8 sprite ball {{}}
pool balls: Ball[10]
scene Main {{
  raster curtain
{names}
  for k in 0..10 {{ spawn Ball(pos: ((k as px) * 12 + 8, 48)) in balls }}
  loop {{
    t +%= 1
    i = 0
    while i < 3000 max 4000 {{ i += 1 }}
    yield
  }}
}}
start Main
"#
    )
}

/// One case: its LCDC writes by `RasterLineS*`'s handler, the worst of
/// each register's (ticks into the line), and every write that landed in
/// mode 3. None without gbcli.
fn measure(name: &str, source: &str) -> Option<(u32, u64, u64, Vec<String>)> {
    let bin = gbcli()?;
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), source)];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(
        ldh_lower::lower_with_art(&checked, &ball_art()).expect("lowers"),
    );
    let asm = ldh_gb::emit(&lir).expect("emits");
    let work = workdir("show-margin", name);
    let rom = build(&bin, &work, name, &asm)?;
    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).unwrap();
    let body = serve
        .call(Op::Run(RunArgs {
            frames: Some(120),
            raster: true,
            ..RunArgs::default()
        }))
        .unwrap();
    let made = body.raster.expect("a raster timeline");
    let sym = std::fs::read_to_string(rom.with_extension("sym")).unwrap();
    let addr = |l: &str| u16::from_str_radix(&l[3..7], 16).ok();
    // The handlers of show-by-line pieces: from their label to RasterLast
    // or the next label, a few dozen bytes.
    let handlers: Vec<u16> = sym
        .lines()
        .filter(|l| {
            l.split(' ')
                .nth(1)
                .is_some_and(|n| n.starts_with("RasterLineS"))
        })
        .filter_map(addr)
        .collect();
    assert!(!handlers.is_empty(), "{name}: no show handler in the ROM");
    let in_handler = |pc: u16| handlers.iter().any(|&h| (h..h + 60).contains(&pc));
    let (mut writes, mut lcdc_worst, mut scy_worst, mut late) = (0u32, 0u64, 0u64, Vec::new());
    for r in &made.rows {
        for w in &r.writes {
            let Some(t) = w.ticks_into_line else { continue };
            // A handler runs in its line's HBlank; a write in the first
            // half of a line is the line before's, past its end.
            let (t, line) = if t < 456 {
                (t + 912, r.line.map(|l| l.wrapping_sub(1)))
            } else {
                (t, r.line)
            };
            let in_line = line.is_some_and(|l| (49..=62).contains(&l));
            if !in_handler(w.pc) {
                continue;
            }
            if w.reg == "rLCDC" {
                writes += 1;
                if in_line {
                    lcdc_worst = lcdc_worst.max(t);
                }
            }
            if w.reg == "rSCY" && in_line {
                scy_worst = scy_worst.max(t);
            }
            if w.mode == Some(PpuModeView::Drawing) {
                late.push(format!("{} {:?} at {t}", w.reg, r.line));
            }
        }
    }
    Some((writes, lcdc_worst, scy_worst, late))
}

fn report(name: &str, bands: &str, names: &str) {
    let Some((writes, lcdc, scy, late)) = measure(name, &program(bands, names)) else {
        return;
    };
    let m = |worst: u64| (NEXT_DRAWING as i64 - worst as i64) / 8;
    eprintln!(
        "{name}: {writes} LCDC writes in a handler; worst LCDC at tick {lcdc} (margin {} M), worst SCY at tick {scy} (margin {} M)",
        m(lcdc),
        m(scy)
    );
    assert!(writes > 1000, "{name}: the handler ran: {writes} writes");
    assert!(late.is_empty(), "{name}: written while drawing: {late:?}");
    assert!(lcdc < NEXT_DRAWING, "{name}: LCDC at tick {lcdc}");
}

#[test]
fn show_by_line_writes_lcdc_before_the_next_line_is_drawn() {
    report("margin-s", "", "");
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_show_and_scroll_x_by_line_write_before_the_next_line_is_drawn() {
    report(
        "margin-xs",
        "raster wx scroll.x {\n  lines 8..136: WAVE[(line +% t) & 31]\n}",
        "  raster wx",
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_show_and_scroll_y_by_line_write_before_the_next_line_is_drawn() {
    report(
        "margin-ys",
        "raster wy scroll.y {\n  lines 8..136: WAVE[(line +% 3) & 31]\n}",
        "  raster wy",
    );
}
