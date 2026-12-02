//! The warnings a build makes that the checker cannot (04 §7 ▸ Tile data
//! under `seamless`, Revision 26): W-SEAMLESS-STREAMS, a `goto X seamless`
//! with no `fade` whose change streams tiles, which shows them arriving
//! under the old screen. Whether any tile streams is the shared tile
//! slots' (ldh-ir tile_slots.rs), which needs the whole program.

use ldh_check::Checked;
use ldh_diag::text::{Color, render};
use ldh_diag::{Code, Diagnostic};

use crate::game::Game;

/// The build's warnings for the game, as printed (text, no color), in
/// source order. A program the lowering cannot analyze has none here: the
/// build says why.
pub(crate) fn warnings(g: &Game, checked: &Checked<'_>) -> Vec<String> {
    let Ok(streams) = ldh_lower::seamless_streams(checked) else {
        return Vec::new();
    };
    streams
        .into_iter()
        .filter_map(|s| {
            let parse = g.parses.get(s.origin.file.0 as usize)?;
            let span = parse.span(s.origin.span.start as usize, s.origin.span.end as usize);
            let line = span.line.to_string();
            let d = Diagnostic::from_catalog(
                Code::SeamlessStreams,
                span,
                &[
                    ("scene", &s.scene),
                    ("line", &line),
                    ("tiles", &s.tiles.to_string()),
                    ("ticks", &s.ticks.to_string()),
                ],
            )
            .ok()?;
            Some(render(&d, Color::Never).trim_end().to_owned())
        })
        .collect()
}

/// W-PART-CLIPPED, one for each variant, frame and first-part variant of a
/// part whose shift drops pixels, as printed, in declaration order. A game
/// the checker refused, or art the build did not convert, has none.
pub(crate) fn clip_warnings(g: &Game, checked: &Checked<'_>, art: &ldh_interp::Art) -> Vec<String> {
    let Some(typed) = checked.runnable() else {
        return Vec::new();
    };
    let Ok(clips) = ldh_assets::parts::part_clips(typed, art) else {
        return Vec::new();
    };
    clips
        .into_iter()
        .filter_map(|(sprite, c)| {
            let a = typed.assets.iter().find(|a| a.name == sprite)?;
            let ldh_ir::ast::AssetData::Sprite { size, .. } = &a.data else {
                return None;
            };
            let member = |part: usize, at: usize| {
                let ty = a.parts.get(part)?.ty;
                typed.enums.get(ty.index())?.members.get(at).cloned()
            };
            let part = a.parts.get(c.part)?;
            let variant = member(c.part, c.variant)?;
            let look = format!("{}.{}", a.parts.first()?.name, member(0, c.first)?);
            let frame = a.members.get(c.frame)?;
            let parse = g.parses.get(a.origin.file.0 as usize)?;
            let span = parse.span(a.origin.span.start as usize, a.origin.span.end as usize);
            let d = Diagnostic::from_catalog(
                Code::PartClipped,
                span,
                &[
                    ("part", &part.name),
                    ("sprite", &sprite),
                    ("pixels", &c.pixels.to_string()),
                    ("variant", &variant),
                    ("size", &format!("{}x{}", size.width, size.height)),
                    ("frame", frame),
                    ("look", &look),
                ],
            )
            .ok()?;
            Some(render(&d, Color::Never).trim_end().to_owned())
        })
        .collect()
}
