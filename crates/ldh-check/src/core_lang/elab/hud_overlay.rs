//! A top HUD's overlay, the rows its second window segment shows (rulings
//! ▸ Eighty-ninth round 1, question 570 (c)): D-HUD-OVERLAY at a refused
//! `overlay` clause, and D-TEXT-BELOW-HUD at a text on the fixed layer at a
//! constant row below a top HUD outside every declared row, in the scene's
//! own script and handlers. What the checker cannot see (a text in a proc,
//! task or actor, or at a row known at run time) is the interpreter's
//! debug check `text_below_hud`, as D-TEXT-OUTSIDE-MAP leaves its own.

use ldh_diag::Code;
use ldh_ir::ast::{Edge, Expr as Typed, Layer, Origin, SceneSetting, Span};
use ldh_syntax::ast::{HudDecl, HudOverlay};
use ldh_target::FixedLayer;

use super::super::stmt::Setting;
use super::{Elab, Reported};
use crate::effects::fixed_layer::overlay_rows;
use crate::expr::parse_int;

/// The scene whose script or handlers are being elaborated, as a text's
/// layer and rows depend on it.
pub(crate) struct SceneLayer {
    pub name: String,
    pub layer: FixedLayer,
    /// The layer a text with no `on` draws on there.
    pub default: Layer,
}

/// Why an overlay clause is refused: 08's wordings of D-HUD-OVERLAY.
enum Fault {
    Overlaps(String),
    OnBottom(u8),
    PastScreen,
    NoRow,
    Second(u32),
}

impl<'a> Elab<'a, '_> {
    /// Refuses each bad `overlay` clause of scene `scene`'s `settings`,
    /// typed as `out` (one each, in order), and leaves a refused one out
    /// of its setting.
    pub(super) fn check_overlays(
        &mut self,
        scene: &str,
        settings: &[Setting<'a>],
        out: &mut [SceneSetting],
    ) {
        let mut others = ldh_ir::ast::fixed_layer(out);
        others.overlay = None;
        let mut first: Option<u32> = None;
        for (s, typed) in settings.iter().zip(out.iter_mut()) {
            let Some(hud) = HudDecl::cast(s.node) else {
                continue;
            };
            for (i, o) in hud.overlays().enumerate() {
                let (start, end) = o.syntax().range();
                let origin = Origin {
                    span: Span {
                        start: start as u32,
                        end: end as u32,
                    },
                    ..s.origin
                };
                let line = self.span(origin.file.0, origin.span).line;
                let fault = match first {
                    Some(l) => Some(Fault::Second(l)),
                    None => {
                        first = Some(line);
                        overlay_fault(o, typed, &others)
                    }
                };
                let Some(fault) = fault else { continue };
                if i == 0
                    && let SceneSetting::Hud { overlay, .. } = typed
                {
                    *overlay = None;
                }
                let d = self.overlay_diag(fault, scene, o, origin);
                self.report(d);
            }
        }
    }

    fn overlay_diag(
        &self,
        fault: Fault,
        scene: &str,
        o: HudOverlay<'_>,
        origin: Origin,
    ) -> ldh_diag::Diagnostic {
        let text = o.syntax().text();
        let rows = text.strip_prefix("overlay").unwrap_or(text).trim();
        let code = Code::HudOverlay;
        let alt = |e: &Self, n: usize, args: &[(&str, &str)]| {
            ldh_diag::Diagnostic::from_catalog_alternative(
                code,
                n,
                e.span(origin.file.0, origin.span),
                args,
            )
            .expect("08's wording, filled with its holes")
        };
        match fault {
            Fault::Overlaps(other) => {
                self.catalog(code, origin, &[("rows", rows), ("other", &other)])
            }
            Fault::OnBottom(n) => alt(
                self,
                0,
                &[("rows", rows), ("hud", &format!("hud bottom {n}"))],
            ),
            Fault::PastScreen => {
                let last = (screen_rows() - 1).to_string();
                alt(self, 1, &[("rows", rows), ("last", &last)])
            }
            Fault::NoRow => alt(self, 2, &[("rows", rows)]),
            Fault::Second(line) => alt(self, 3, &[("scene", scene), ("line", &line.to_string())]),
        }
    }

    /// `text … at (x, y)` with layer `layer`, `y` typed: refused when it
    /// draws on the fixed layer at a constant row below the scene's top
    /// HUD outside every row the scene declares.
    pub(super) fn text_below_hud(
        &mut self,
        y: &Typed,
        layer: Option<Layer>,
    ) -> Result<(), Reported> {
        let Some(scene) = &self.scene_layer else {
            return Ok(());
        };
        let hud = scene.layer.hud_top;
        if layer.unwrap_or(scene.default) != Layer::Fixed || hud == 0 {
            return Ok(());
        }
        let Some(row) = self.constant_value(y) else {
            return Ok(());
        };
        let rows = scene
            .layer
            .rows(&crate::check_sources::DEFAULT_TARGET.profile().screen);
        let declared = u16::try_from(row).is_ok_and(|r| rows.contains(&r));
        if row < i64::from(hud) || declared {
            return Ok(());
        }
        let (row, hud) = (row.to_string(), hud.to_string());
        let name = scene.name.clone();
        let d = self.catalog(
            Code::TextBelowHud,
            y.origin,
            &[("row", &row), ("hud", &hud), ("scene", &name)],
        );
        Err(self.report(d))
    }
}

/// Why overlay `o`, the first a scene declares, on HUD setting `hud` is
/// refused, given the scene's `others` fixed rows; None when it is not.
fn overlay_fault(o: HudOverlay<'_>, hud: &SceneSetting, others: &FixedLayer) -> Option<Fault> {
    let SceneSetting::Hud { edge, rows, .. } = *hud else {
        return None;
    };
    if edge == Edge::Bottom {
        return Some(Fault::OnBottom(rows));
    }
    let first = parse_int(o.first()?)?;
    let end = match o.end() {
        Some(e) => parse_int(e)?,
        None => first + 1,
    };
    if end <= first {
        return Some(Fault::NoRow);
    }
    if first < i64::from(rows) {
        return Some(Fault::Overlaps(format!("hud top {rows}")));
    }
    let h = i64::from(screen_rows());
    if end > h || overlay_rows(o).is_none() {
        return Some(Fault::PastScreen);
    }
    let within = |from: i64, n: i64| first < from + n && from < end;
    let bottom = i64::from(others.hud_bottom);
    if bottom > 0 && within(h - bottom, bottom) {
        return Some(Fault::Overlaps(format!("hud bottom {bottom}")));
    }
    if let Some((at, n)) = others.messages
        && within(i64::from(at), i64::from(n))
    {
        return Some(Fault::Overlaps("the message box".to_owned()));
    }
    None
}

/// The screen's rows on the target the checker checks for: 18 on `dmg`.
fn screen_rows() -> u16 {
    crate::check_sources::DEFAULT_TARGET
        .profile()
        .screen
        .height_tiles
}
