//! Raster bands (04 §7 ▸ Raster bands; 06 ▸ Band fill): a scene shows a
//! band by naming it (`raster NAME`), and each tick's phase 6 fills every
//! shown band's lines, its value evaluated once per line with `line` the
//! scanline, from the state the tick left. The ROM refills a band's table
//! only when its inputs changed; a band is `fn`-pure, so filling it every
//! tick gives the same values and the same debug faults, at the same
//! tick.
//!
//! What a band moves is only the picture, and the interpreter has no
//! framebuffer yet (leaf 58DLpY): [`Bands`] keeps each screen line's value
//! for it, and the trace has no field for it (06 ▸ Trace format). Every
//! line a band names is evaluated, those past the screen's last too, and
//! only the screen's are kept (open question 528, provisional).

use ldh_ir::ast::{RasterTarget, SceneSetting};
use ldh_tables::{Scalar, Value};

use crate::error::{R, Unsupported};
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
