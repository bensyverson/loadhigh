//! `goto X seamless [fade N]` (04 §7 ▸ Tile data under `seamless`, and
//! the seamless fade; spikes/patterns.md Errata 136 to 139): the goto's
//! [`Seamless`] goes to the hardware layer on [`Term::GotoScene`]
//! (races.rs ▸ goto_stmt), which runs the change as ldh-interp change.rs
//! does, and `loading` reads the program word [`LOADING`], which the
//! runtime keeps. What the ROM does not build is refused here, once for
//! the program: a target scene's draw the interpreter stops too (a map
//! past the hardware map, which needs the camera streamer; a `double` one
//! is refused for any scene, scene_maps.rs), an `edits` map's draw (the
//! log's patches), a draw past what the queue can hold while it drains
//! (its capacity is leaf f9OhQn's), and a seamless change in a program
//! whose palettes a `cut` or an `await fade` also steps (one palette
//! shadow; the interpreter stops a cut's body during a change).
//!
//! [`Term::GotoScene`]: ldh_ir::lir::Term::GotoScene

use ldh_ir::ast::{self, AssetData, MapCells, Origin, StmtKind};
use ldh_ir::lir::{Operand, Seamless};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::model::Model;
use crate::statics::Statics;

/// The program word `loading` reads: 1 from a seamless start until its
/// draw has landed (ldh-interp change.rs ▸ Change::loading).
pub(crate) const LOADING: (&str, u16) = ("wLoading", 1);

/// The runtime's state of a change in progress (ldh-gb seamless.asm's
/// SEAM_ offsets).
pub(crate) const STATE: (&str, u16) = ("wSeam", 9);

/// The most bytes of queue records a seamless start's draw may take, so
/// the draw and a tick's writes behind it fit the queue's 1,024
/// (glyphs.rs) whatever is left of the old scene's last group: each row
/// an entry of 8 bytes and its tiles, padded to even, behind a header of
/// 4 (crates/ldh-gb queue.asm).
const MAX_DRAW_BYTES: u32 = 640;

/// Each `goto … seamless` the program's trails reach: its target scene
/// (walk order), its fade and where it is.
pub(crate) fn gotos(m: &Model<'_>) -> Vec<(usize, Seamless, Origin)> {
    let mut out = Vec::new();
    for t in m
        .kind_trails
        .iter()
        .chain(&m.scene_trails)
        .flatten()
        .filter(|t| !t.is_branch())
    {
        crate::reach::visit_reach(m.p, t.block, &mut |s| {
            if let StmtKind::Goto {
                scene,
                seamless: Some(x),
            } = &s.kind
            {
                out.push((m.scene_ix(*scene), Seamless { fade: x.fade }, s.origin));
            }
        });
    }
    out
}

/// Whether the program has a `goto … seamless`.
pub(crate) fn any(m: &Model<'_>) -> bool {
    !gotos(m).is_empty()
}

/// `loading` as an operand: the runtime's word, in a program with a
/// seamless goto; false in any other, where no scene is ever loading.
pub(crate) fn loading(statics: &Statics) -> Operand {
    match statics.words.iter().find(|w| w.name == LOADING.0) {
        Some(w) => Operand::Abs {
            address: w.address,
            ty: Scalar::Bool,
        },
        None => Operand::Imm {
            value: 0,
            ty: Scalar::Bool,
        },
    }
}

/// Refuses, by name, the seamless changes the ROM does not build.
pub(crate) fn refuse_unbuilt(m: &Model<'_>) -> Result<(), LowerError> {
    let gotos = gotos(m);
    let Some((_, _, first)) = gotos.first() else {
        return Ok(());
    };
    let refuse = |what: &str, o: &Origin| LowerError::Unsupported {
        what: what.into(),
        at: m.at(o),
    };
    let (mut cut, mut fade) = (false, false);
    for t in m.kind_trails.iter().chain(&m.scene_trails).flatten() {
        crate::reach::visit_reach(m.p, t.block, &mut |s| match s.kind {
            StmtKind::Cut { .. } => cut = true,
            StmtKind::Await(ast::Wait::Fade { .. }) => fade = true,
            _ => {}
        });
    }
    if cut {
        return Err(refuse(
            "a `goto … seamless` in a program with a `cut` (a cut waits for the change, which neither executor builds)",
            first,
        ));
    }
    if fade {
        return Err(refuse(
            "a `goto … seamless` in a program with an `await fade` (one palette shadow steps both)",
            first,
        ));
    }
    let maps = m.profile().maps;
    for (si, _, o) in &gotos {
        let si = *si;
        let Some((options, _)) = crate::scene_maps::options(m, si) else {
            continue;
        };
        for a in options {
            let Some(AssetData::Map(d)) = m.p.assets.get(a.index()).map(|x| &x.data) else {
                continue;
            };
            let tiles = usize::from(d.cell / 8).max(1);
            let cols = d.rows.first().map_or(0, Vec::len) * tiles;
            let rows = d.rows.len() * tiles;
            if cols > usize::from(maps.width_tiles) || rows > usize::from(maps.height_tiles) {
                return Err(refuse(
                    "a seamless start's draw of a map larger than the hardware's (the camera streamer)",
                    o,
                ));
            }
            if matches!(d.storage.cells, MapCells::Edits(_)) {
                return Err(refuse(
                    "a seamless start's draw of an `edits` map (its log's cells)",
                    o,
                ));
            }
            let bytes = 4 + rows as u32 * (8 + (cols as u32).div_ceil(2) * 2);
            if cols > 0 && bytes > MAX_DRAW_BYTES {
                return Err(refuse(
                    &format!(
                        "a seamless start's draw of {bytes} bytes of queue records, past {MAX_DRAW_BYTES} (the queue's capacity, leaf f9OhQn)"
                    ),
                    o,
                ));
            }
        }
    }
    Ok(())
}
