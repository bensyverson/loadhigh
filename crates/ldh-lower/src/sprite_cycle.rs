//! Each scene's `sprites cycle` (04 §7 ▸ Sprites; question 875): the
//! groups it holds of its kept kinds, placed first, and of the kinds that
//! declare a sprite and are not kept, numbered in walk order from 0, the
//! ordinals the rule turns over, as the interpreter numbers them
//! (ldh-interp cycle.rs ▸ ordinals); and the cycle's bytes in WRAM, beside
//! the shadow OAM. A program that draws no sprite has no cycle: the
//! interpreter given no sheets draws nothing either.

use ldh_ir::ast::SceneSetting;
use ldh_ir::lir::{Scene, SpriteCycle, Sprites, Symbol, cycle_step};

use crate::LowerError;
use crate::model::Model;
use crate::statics::Statics;

/// The cycle's WRAM: its state (anchor, cut, flag, distance) and the
/// walk's scratch (ldh-gb sprites.asm ▸ CycleOrder).
pub(crate) const CYCLE: &str = "wCycle";
pub(crate) const CYCLE_BYTES: u16 = 16;

/// The ROM's cycle counts ordinals in a byte.
const MAX_ORDINALS: usize = 255;

/// Sets each scene's [`Scene::cycle`] from its `sprites cycle` line, when
/// the program draws sprites.
pub(crate) fn attach(
    m: &Model<'_>,
    statics: &Statics,
    sprites: Option<&Sprites>,
    scenes: &mut [Scene],
) -> Result<(), LowerError> {
    if sprites.is_none() {
        return Ok(());
    }
    for (s, scene) in scenes.iter_mut().enumerate() {
        let decl = &m.p.scenes[m.scenes[s].index()];
        let Some(keep) = decl.settings.iter().find_map(|x| match x {
            SceneSetting::SpritesCycle { keep } => Some(keep),
            _ => None,
        }) else {
            continue;
        };
        let (mut kept, mut cycled, mut q) = (Vec::new(), Vec::new(), 0usize);
        for &g in &scene.groups {
            let src = &statics.groups[g];
            let kind = m.kinds[src.kind];
            if keep.contains(&kind) {
                kept.push(g);
            } else if m.p.kinds[kind.index()].sprite.is_some() {
                cycled.push((g, q as u16));
                q += usize::from(src.capacity);
            }
        }
        if q > MAX_ORDINALS {
            return Err(LowerError::Unsupported {
                what: format!(
                    "a `sprites cycle` over {q} slots (the cartridge's cycle counts at most {MAX_ORDINALS})"
                ),
                at: m.at(&decl.origin),
            });
        }
        scene.cycle = Some(SpriteCycle {
            kept,
            cycled,
            ordinals: q as u16,
            step: cycle_step(q) as u8,
        });
    }
    Ok(())
}

/// The cycle's bytes, right after the shadow OAM (which takes 160 bytes
/// of its page), when some scene cycles; returns the new end.
pub(crate) fn place(scenes: &[Scene], symbols: &mut Vec<Symbol>, end: u16) -> u16 {
    if scenes.iter().all(|s| s.cycle.is_none()) {
        return end;
    }
    symbols.push(Symbol {
        name: CYCLE.into(),
        address: end,
        bytes: CYCLE_BYTES,
    });
    end + CYCLE_BYTES
}
