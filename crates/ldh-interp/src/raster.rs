//! Raster bands (04 §7 ▸ Raster bands; 06 ▸ Band fill): a scene shows a
//! band by naming it (`raster NAME`), and each tick's phase 6 fills every
//! shown band's lines, its value evaluated once per line with `line` the
//! scanline, from the state the tick left. The ROM refills a band's table
//! only when its inputs changed; a band is `fn`-pure, so filling it every
//! tick gives the same values and the same debug faults, at the same
//! tick.
//!
//! What a band moves is only the picture: [`Bands`] keeps each screen
//! line's value for it, which the framebuffer draws with (frame.rs), and
//! the trace records it as `bands` (06 ▸ Trace format; question 529 (b)).
//! Every line a band names is evaluated, those past the screen's last too,
//! and only the screen's are kept. The checker refuses a band line past the
//! screen (rulings ▸ Eighty-eighth round 1, questions 426 and 528), so
//! that drop is unreachable, kept as a guard.

use std::collections::BTreeMap;

use ldh_ir::ast::{RasterTarget, SceneSetting};
use ldh_ir::{BandLine, RawValue};
use ldh_tables::{Scalar, Value};

use crate::companion::LineRead;
use crate::error::{DebugCheck, R, Unsupported};
use crate::exec::{Exec, Running};
use crate::memory::{OwnerId, World};
use crate::model::Model;
use crate::trail::Env;
use crate::value::Val;

/// What the current scene's bands give each screen line, by line: None
/// where no band names the line, which keeps the scene's own scroll, the
/// camera's (04 §7), or shows the background as it is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bands {
    /// `scroll.x`'s value per line.
    pub scroll_x: Vec<Option<u8>>,
    /// `scroll.y`'s value per line.
    pub scroll_y: Vec<Option<u8>>,
    /// `show`'s value per line (question 79's third target).
    pub show: Vec<Option<bool>>,
}

impl Bands {
    /// No band on any of `lines` lines.
    fn blank(lines: usize) -> Bands {
        Bands {
            scroll_x: vec![None; lines],
            scroll_y: vec![None; lines],
            show: vec![None; lines],
        }
    }
}

impl Exec<'_, '_> {
    /// `scroll_x_at(line)` (`x`) or `scroll_y_at(line)` in a test (07 ▸
    /// Test statements): the scroll screen line `line` is drawn with, a
    /// shown band's value on it, else the camera's, the scene's own, as
    /// the framebuffer draws it (frame.rs); a line past the screen's last
    /// is a bounds check, since none is drawn there.
    pub(crate) fn scroll_at(&mut self, x: bool, line: i64, ty: Scalar) -> R<Val> {
        let l = self.screen_line(line)?;
        let bands = &self.world.bands;
        let per_line = if x { &bands.scroll_x } else { &bands.scroll_y };
        let (cx, cy) = crate::oam::camera_px(&self.world.camera);
        let own = if x { cx } else { cy };
        // The register is the camera's low byte: the map wraps at 256.
        let v = per_line
            .get(l)
            .copied()
            .flatten()
            .unwrap_or_else(|| own.rem_euclid(256) as u8);
        let read = if x {
            LineRead::ScrollX
        } else {
            LineRead::ScrollY
        };
        crate::observe::line(self.world, read, l as u8, v);
        Ok(Val::Num(Value::new(i64::from(v), ty)))
    }

    /// `show_at(line)` in a test (07 ▸ Test statements, Revision 1557): the
    /// value of the `show` band naming screen line `line`, true where none
    /// does, as the framebuffer blanks it (frame.rs); a line past the
    /// screen's last is a bounds check, as `scroll_x_at`'s.
    pub(crate) fn show_at(&mut self, line: i64, ty: Scalar) -> R<Val> {
        let l = self.screen_line(line)?;
        let shown = self
            .world
            .bands
            .show
            .get(l)
            .copied()
            .flatten()
            .unwrap_or(true);
        crate::observe::line(self.world, LineRead::Show, l as u8, u8::from(shown));
        Ok(Val::Num(Value::new(i64::from(shown), ty)))
    }

    /// `line` as a screen line, or the bounds check a line past the last.
    fn screen_line(&self, line: i64) -> R<usize> {
        let len = usize::from(self.model.profile().screen.height_px());
        Ok(usize::try_from(line)
            .ok()
            .filter(|&l| l < len)
            .ok_or(DebugCheck::Bounds { index: line, len })?)
    }
}

/// Phase 6's band fill: every band the current scene shows, each line in
/// its range in order, the scene's `raster` settings in order.
pub fn fill<'a>(model: &Model<'a>, world: &mut World<'a>) -> R<()> {
    let typed = model.typed;
    let lines = usize::from(model.profile().screen.height_px());
    let mut bands = Bands::blank(lines);
    let mut exec = Exec {
        model,
        world,
        owner: OwnerId::Scene,
        label: None,
        running: Running::Body,
        tear: crate::trail::Opted::default(),
    };
    let scene = &typed.scenes[exec.world.scene_index];
    for s in &scene.settings {
        let SceneSetting::Raster(id) = s else {
            continue;
        };
        let raster = &typed.rasters[id.index()];
        for band in &raster.bands {
            let at = exec.text(&band.origin);
            for line in band.from..band.to {
                exec.world.band_line = Some(line);
                let v = exec.value(&band.value, &mut Env::default(), 0);
                exec.world.band_line = None;
                let v = v?;
                let l = usize::from(line);
                if l >= lines {
                    continue;
                }
                match raster.target {
                    RasterTarget::ScrollX => bands.scroll_x[l] = Some(byte(&v, at)?),
                    RasterTarget::ScrollY => bands.scroll_y[l] = Some(byte(&v, at)?),
                    RasterTarget::Show => bands.show[l] = Some(v.truth(at)?),
                }
            }
        }
    }
    exec.world.bands = bands;
    Ok(())
}

/// The targets the current scene's bands move, in its `raster` settings'
/// order, into `out`: what the trace's `bands` keys (06 ▸ Trace format).
pub(crate) fn shown_targets(model: &Model<'_>, scene: usize, out: &mut Vec<RasterTarget>) {
    out.clear();
    out.extend(
        model.typed.scenes[scene]
            .settings
            .iter()
            .filter_map(|s| match s {
                SceneSetting::Raster(id) => Some(model.typed.rasters[id.index()].target),
                _ => None,
            }),
    );
}

/// The trace's `bands` (06 ▸ Trace format; question 529 (b)): each of
/// `targets` by its source name, with each screen line a band names and
/// its raw value (a `show` 0 or 1), by line; None when the scene shows no
/// band.
pub(crate) fn traced(
    bands: &Bands,
    targets: &[RasterTarget],
) -> Option<BTreeMap<String, Vec<BandLine>>> {
    if targets.is_empty() {
        return None;
    }
    Some(
        targets
            .iter()
            .map(|t| match t {
                RasterTarget::ScrollX => ("scroll.x".to_owned(), lines(&bands.scroll_x)),
                RasterTarget::ScrollY => ("scroll.y".to_owned(), lines(&bands.scroll_y)),
                RasterTarget::Show => ("show".to_owned(), lines(&bands.show)),
            })
            .collect(),
    )
}

/// The lines of one target's per-line values that a band names.
fn lines<T: Copy + Into<RawValue>>(values: &[Option<T>]) -> Vec<BandLine> {
    values
        .iter()
        .enumerate()
        .filter_map(|(l, v)| {
            Some(BandLine {
                line: u8::try_from(l).ok()?,
                value: (*v)?.into(),
            })
        })
        .collect()
}

/// A scroll band's value, a `u8` in the typed AST (04 §7).
fn byte(v: &Val, at: &str) -> R<u8> {
    let n = v.num(Scalar::U8, at)?;
    u8::try_from(n.raw()).map_err(|_| Unsupported::new(crate::value::MISTYPED, at).into())
}

/// `line`, the scanline a band's value is being evaluated for; outside a
/// band the checker refuses it (04 §7, D-UNKNOWN-NAME).
pub fn line(world: &World<'_>, at: &str) -> R<Val> {
    match world.band_line {
        Some(l) => Ok(Val::Num(Value::new(i64::from(l), Scalar::U8))),
        None => Err(Unsupported::new(crate::value::MISTYPED, at).into()),
    }
}
