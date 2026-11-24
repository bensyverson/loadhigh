//! Raster bands (04 §7 ▸ Raster bands; 06 ▸ Interrupts ▸ STAT handler,
//! ▸ Band fill): each scene's schedule, cut at every range boundary of
//! every band it names into stretches by what each axis
//! needs (the camera's scroll, one value, or a value per line), and the
//! routine phase 6 runs to fill the bands' pages (ldh-gb raster.asm).
//!
//! The fill itself is raster_fill.rs; this file places its words and pages
//! and cuts the schedule. A `show` band has a source of its own on each
//! stretch (Camera: every line shown).

use ldh_ir::ast::{self, BuiltinValue, ExprKind, Name, RasterTarget, SceneSetting};
use ldh_ir::lir::{Source, Stretch, Symbol};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::model::Model;

/// The screen's lines (dmg); the checker holds every band within them.
pub(crate) const LINES: u8 = 144;

/// The fill's words, placed with the program's fixed words.
#[derive(Clone, Debug)]
pub(crate) struct Words {
    /// `line` while a band's value is computed.
    pub line: u16,
    /// The scene index + 1 of the last fill; a scene start zeroes it.
    pub filled: u16,
    /// Set by a fill, so the next published frame shows the filled pages.
    pub swap: u16,
    /// Each `var` a band reads that is snapshotted: the var's word, its
    /// snapshot's, and its type.
    pub snaps: Vec<(u16, u16, Scalar)>,
    /// Some band reads what no snapshot covers: refill every tick.
    pub always: bool,
    /// Whether every line of a `show` band's fill so far came out shown;
    /// placed only when some scene names a `show` band.
    pub all_shown: Option<u16>,
}

/// The names of the words ldh-gb's raster.asm reads.
pub(crate) const FILLED: &str = "wBandFilled";
pub(crate) const SWAP: &str = "wBandSwap";

/// The bytes of a scene's staged head (ldh-gb raster_stage.asm's RS_SIZE),
/// and with a `show` band's three more.
const STAGE_BYTES: u16 = 16;
const STAGE_BYTES_SHOW: u16 = 19;

/// raster.asm's own words, placed here: the running stretch's next line
/// and end (two bytes, in that order, which the handlers read through
/// one pointer), the entry after it, the index a scene start stages for
/// the next frame taken, the shown frame's camera scroll, a scene's head
/// staged for the take and kept for lag frames (ldh-gb raster_stage.asm's
/// RS_SIZE bytes each), and the take's drain left for main code to settle
/// (its stop class and budget left).
const HANDLER_WORDS: [(&str, u16); 7] = [
    ("wRasterIdx", 2),
    ("wRasterAfter", 2),
    ("wRasterNext", 1),
    ("wRasterCam", 2),
    ("wRasterStage", STAGE_BYTES),
    ("wRasterKept", STAGE_BYTES),
    ("wTakeDrain", 2),
];

/// The bands scene `s` names, in its settings' order.
pub(crate) fn bands<'p>(m: &Model<'p>, s: usize) -> Vec<(&'p ast::RasterDecl, &'p ast::Band)> {
    let d = &m.p.scenes[m.scenes[s].index()];
    d.settings
        .iter()
        .filter_map(|x| match x {
            SceneSetting::Raster(id) => Some(&m.p.rasters[id.index()]),
            _ => None,
        })
        .flat_map(|r| r.bands.iter().map(move |b| (r, b)))
        .collect()
}

/// Whether some scene names a `show` band.
fn any_show(m: &Model<'_>) -> bool {
    (0..m.scenes.len()).any(|s| {
        bands(m, s)
            .iter()
            .any(|(r, _)| r.target == RasterTarget::Show)
    })
}

/// Every band some scene names, once each scene names it.
pub(crate) fn shown_bands<'p>(m: &Model<'p>) -> Vec<&'p ast::Band> {
    (0..m.scenes.len())
        .flat_map(|s| bands(m, s).into_iter().map(|(_, b)| b))
        .collect()
}

/// Whether any scene names a band.
pub(crate) fn any(m: &Model<'_>) -> bool {
    (0..m.scenes.len()).any(|s| !bands(m, s).is_empty())
}

/// Whether `e` reads `line`.
pub(crate) fn reads_line(e: &ast::Expr) -> bool {
    let mut stack = vec![e];
    while let Some(e) = stack.pop() {
        if matches!(e.kind, ExprKind::Name(Name::Builtin(BuiltinValue::Line))) {
            return true;
        }
        stack.extend(crate::reach::expr_children(e));
    }
    false
}

/// The fill's words, when some scene names a band: `word` places one
/// (name, bytes; the address); `vars` gives a `var`'s word and type.
pub(crate) fn place(
    m: &Model<'_>,
    vars: &dyn Fn(ast::GlobalId) -> Option<(u16, Option<Scalar>)>,
    word: &mut dyn FnMut(String, u16) -> u16,
) -> Option<Words> {
    if !any(m) {
        return None;
    }
    let line = word("wBandLine".into(), 1);
    let filled = word(FILLED.into(), 1);
    let swap = word(SWAP.into(), 1);
    let all_shown = any_show(m).then(|| word("wBandAllShown".into(), 1));
    // ldh-gb raster.asm's words its HBlank handlers can afford to read
    // from WRAM, since HRAM is full in a game the size of the scroller
    // (review rv187 F3).
    for (name, bytes) in HANDLER_WORDS {
        let bytes = match bytes {
            STAGE_BYTES if any_show(m) => STAGE_BYTES_SHOW,
            n => n,
        };
        word(name.into(), bytes);
    }
    let mut snaps: Vec<(u16, u16, Scalar)> = Vec::new();
    let mut always = false;
    let mut seen: Vec<u32> = Vec::new();
    for s in 0..m.scenes.len() {
        for (_, b) in bands(m, s) {
            let mut stack = vec![&b.value];
            while let Some(e) = stack.pop() {
                match &e.kind {
                    ExprKind::Name(Name::Global(g)) => {
                        if seen.contains(&g.0) {
                            continue;
                        }
                        seen.push(g.0);
                        match vars(*g) {
                            // A `let`: a constant.
                            None => {}
                            Some((at, Some(ty))) => {
                                let snap = word(
                                    format!("wBandSnap_{}", m.p.globals[g.index()].name),
                                    ty.bytes() as u16,
                                );
                                snaps.push((at, snap, ty));
                            }
                            Some((_, None)) => always = true,
                        }
                    }
                    ExprKind::Name(Name::Builtin(BuiltinValue::Line)) | ExprKind::Const(_) => {}
                    ExprKind::Name(_) | ExprKind::Call(_) | ExprKind::ChainCall(_) => {
                        always = true;
                    }
                    _ => stack.extend(crate::reach::expr_children(e)),
                }
            }
        }
    }
    Some(Words {
        line,
        filled,
        swap,
        snaps,
        always,
        all_shown,
    })
}

/// Whether a stretch names no band on any axis.
fn quiet(st: &Stretch) -> bool {
    [st.x, st.y, st.show].iter().all(|s| *s == Source::Camera)
}

/// Scene `s`'s schedule: the screen cut at every band's range
/// boundaries, each stretch with each axis's source; neighbors that both
/// keep the camera's scroll and show every line are one stretch, since an
/// entry between them would write nothing new.
pub(crate) fn schedule(m: &Model<'_>, s: usize) -> Result<Vec<Stretch>, LowerError> {
    let bands = bands(m, s);
    if bands.is_empty() {
        return Ok(Vec::new());
    }
    let mut cuts: Vec<u8> = vec![0, LINES];
    for (_, b) in &bands {
        cuts.extend([b.from.min(LINES), b.to.min(LINES)]);
    }
    // A top HUD turns objects on at the line below its rows, which a
    // `show` band's LCDC byte carries: no stretch crosses that line, so a
    // stretch of one value has one byte (ldh-gb hud.rs ▸ shown_lcdc).
    if bands.iter().any(|(r, _)| r.target == RasterTarget::Show) {
        let d = &m.p.scenes[m.scenes[s].index()];
        let hud = ast::fixed_layer(&d.settings).hud_top;
        cuts.push((u16::from(hud) * 8).min(u16::from(LINES)) as u8);
    }
    cuts.sort_unstable();
    cuts.dedup();
    let mut out: Vec<Stretch> = Vec::new();
    for w in cuts.windows(2) {
        let (first, end) = (w[0], w[1]);
        let source = |t: RasterTarget| {
            bands
                .iter()
                .find(|(r, b)| r.target == t && b.from <= first && end <= b.to)
                .map_or(Source::Camera, |(_, b)| {
                    if reads_line(&b.value) && end - first >= 2 {
                        Source::Lines
                    } else {
                        Source::Fixed
                    }
                })
        };
        let st = Stretch {
            first,
            end,
            x: source(RasterTarget::ScrollX),
            y: source(RasterTarget::ScrollY),
            show: source(RasterTarget::Show),
        };
        match out.last_mut() {
            Some(prev) if quiet(prev) && quiet(&st) => prev.end = end,
            _ => out.push(st),
        }
    }
    // A handler that writes LCDC and SCY, with the vector's SCX, leaves the
    // entry that follows its stretch (a HUD's split, another band) so late
    // that the next handler's SCY lands in the line's drawing when the line
    // carries objects (ldh-oracle show_split.rs; 05 Revision 1830, review
    // rv270). Which entries are safe is not cheap to prove, so a `show`
    // band by line beside `scroll.y` by line is refused wherever they meet.
    let by_line = |s: Source| s == Source::Lines;
    if let Some(st) = out.iter().find(|st| by_line(st.y) && by_line(st.show)) {
        let show = bands
            .iter()
            .find(|(r, b)| r.target == RasterTarget::Show && b.from <= st.first && st.end <= b.to);
        return Err(LowerError::Unsupported {
            what: "a `show` band over lines where `scroll.y` also changes every line (the \
                   handler's three writes leave the next entry too little time, and the \
                   picture tears; use `scroll.x` beside a `show` band, or give the two \
                   bands lines that do not overlap)"
                .into(),
            at: show.map_or(String::new(), |(_, b)| m.at(&b.origin)),
        });
    }
    Ok(out)
}

/// The pages each moved axis keeps, two of 256 bytes on a 512-byte
/// boundary (so the shown one is the other's high byte with bit 0
/// flipped), from `end`; returns the new end.
pub(crate) fn place_pages(
    axes: [bool; 3],
    symbols: &mut Vec<Symbol>,
    end: u16,
    wram_end: u16,
    stack: u16,
) -> Result<u16, LowerError> {
    let mut at = u32::from(end);
    for (moved, name) in axes.iter().zip(["wRasterX", "wRasterY", "wRasterS"]) {
        if !moved {
            continue;
        }
        at = at.div_ceil(512) * 512;
        symbols.push(Symbol {
            name: name.into(),
            address: at as u16,
            bytes: 512,
        });
        at += 512;
    }
    if at + u32::from(stack) > u32::from(wram_end) + 1 {
        return Err(LowerError::Unsupported {
            what: "a program whose state and raster pages overrun WRAM".into(),
            at: String::new(),
        });
    }
    Ok(at as u16)
}

/// The axes some scene's bands move, [x, y, show].
pub(crate) fn axes(scenes: &[Vec<Stretch>]) -> [bool; 3] {
    let moved =
        |f: fn(&Stretch) -> Source| scenes.iter().flatten().any(|st| f(st) != Source::Camera);
    [moved(|s| s.x), moved(|s| s.y), moved(|s| s.show)]
}
