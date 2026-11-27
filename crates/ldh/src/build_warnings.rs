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
