//! A scene's settings into the typed AST (02 ▸ Owner bodies; 04 §7): each
//! read from its node, `map`'s map an expression `Exactly` map (part 12 ▸
//! Positions), so `map LEVELS[n]` indexes an array of maps. The checks no judge owns (D-SCENE-SETTING-IN-ACTOR,
//! D-VOICE-UNKNOWN, D-RASTER-TARGET-TWICE, a name that is no band) stay
//! today's checker's; a setting the typed AST cannot say is a defect.

use ldh_ir::ast::{AssetKind, Edge, KindId, Program, RasterId, SceneSetting, Type, Voice};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{HudDecl, RasterDecl, SpritesDecl, VoicesDecl};

use crate::effects::fixed_layer::overlay_rows;

use super::super::stmt::Setting;
use super::super::tree::Ident;
use super::{Elab, Reported, Site, Want};

impl<'a> Elab<'a, '_> {
    /// The settings of an owner, in order; a scene's (`scene` its name)
    /// with its overlay checked (D-HUD-OVERLAY, hud_overlay.rs).
    pub(super) fn scene_settings(
        &mut self,
        scene: Option<&str>,
        settings: &[Setting<'a>],
        prog: &Program,
    ) -> Result<Vec<SceneSetting>, Reported> {
        let mut out = Vec::new();
        let mut failed = None;
        for s in settings {
            match self.setting(s, prog) {
                Ok(v) => out.push(v),
                Err(why) => failed = Some(why),
            }
        }
        if let Some(why) = failed {
            return Err(why);
        }
        if let Some(scene) = scene {
            self.check_overlays(scene, settings, &mut out);
        }
        Ok(out)
    }

    fn setting(&mut self, s: &Setting<'a>, prog: &Program) -> Result<SceneSetting, Reported> {
        let n = s.node;
        let words: Vec<&str> = n.words().map(|w| w.text).collect();
        let ints: Vec<u8> = n
            .tokens()
            .filter(|t| t.kind == ldh_syntax::TokenKind::Int)
            .filter_map(|t| {
                let (start, _) = n.range();
                let text = &n.text()[t.start - start..t.end() - start];
                crate::expr::parse_int(text).and_then(|v| u8::try_from(v).ok())
            })
            .collect();
        let missing =
            |e: &mut Self, what: &str| e.gap(s.origin, format!("a setting with no {what}"));
        match n.kind() {
            NodeKind::MapDecl => {
                // A map asset or an element of an array of maps: either is
                // an expression of type map (part 12 ▸ Positions).
                let Some(e) = &s.map else {
                    return Err(missing(self, "map"));
                };
                let site = Site::named("setting", "map", s.origin.span);
                let map = self.checked(e, Want::Exactly(Type::Asset(AssetKind::Map), site))?;
                Ok(SceneSetting::Map(map))
            }
            NodeKind::HudDecl => {
                let edge = match words.get(1).copied() {
                    Some("top") => Edge::Top,
                    Some("bottom") => Edge::Bottom,
                    _ => return Err(missing(self, "edge")),
                };
                // The first `overlay`; a second is refused (hud_overlay.rs).
                let overlay = HudDecl::cast(n)
                    .and_then(|d| d.overlays().next())
                    .and_then(overlay_rows);
                match ints.as_slice() {
                    [rows] => Ok(SceneSetting::Hud {
                        edge,
                        rows: *rows,
                        overlay,
                    }),
                    _ => Err(missing(self, "row count")),
                }
            }
            NodeKind::MessagesDecl => {
                let font_word = n
                    .words()
                    .skip_while(|w| w.text != "font")
                    .nth(1)
                    .map(Ident::of);
                let font = match font_word {
                    Some(w) => match self.font_named(w, s.origin.file)? {
                        Some(a) => Some(a),
                        None => return Err(missing(self, "font")),
                    },
                    None if words.contains(&"font") => return Err(missing(self, "font")),
                    None => None,
                };
                match ints.as_slice() {
                    [rows, at_row] => Ok(SceneSetting::Messages {
                        rows: *rows,
                        at_row: *at_row,
                        font,
                    }),
                    _ => Err(missing(self, "rows")),
                }
            }
            NodeKind::SpritesDecl => {
                let kept = SpritesDecl::cast(n).map(|d| d.kept()).unwrap_or_default();
                let mut keep = Vec::new();
                for k in kept {
                    match self.decls.kinds.id(k.text) {
                        Some(id) => keep.push(KindId(id)),
                        None => return Err(missing(self, "kind")),
                    }
                }
                Ok(SceneSetting::SpritesCycle { keep })
            }
            NodeKind::VoicesDecl => {
                let Some(d) = VoicesDecl::cast(n) else {
                    return Err(missing(self, "voices"));
                };
                if d.all() {
                    return Ok(SceneSetting::Voices(None));
                }
                let mut voices = Vec::new();
                for v in d.names() {
                    voices.push(match v.text {
                        "pulse1" => Voice::Pulse1,
                        "pulse2" => Voice::Pulse2,
                        "wave" => Voice::Wave,
                        "noise" => Voice::Noise,
                        _ => return Err(missing(self, "voice")),
                    });
                }
                Ok(SceneSetting::Voices(Some(voices)))
            }
            _ => {
                let band = RasterDecl::cast(n).and_then(|d| d.band());
                let id = band.and_then(|b| prog.rasters.iter().position(|r| r.name == b.text));
                match id {
                    Some(i) => Ok(SceneSetting::Raster(RasterId(i as u32))),
                    None => Err(missing(self, "band")),
                }
            }
        }
    }
}

/// Whether a scene's header opts it in to tearing, `scene X allow tear`.
pub(super) fn allows_tear(header: &str) -> bool {
    let header = header.split('{').next().unwrap_or("");
    let words: Vec<&str> = header.split_whitespace().collect();
    words.windows(2).any(|w| w == ["allow", "tear"])
}
