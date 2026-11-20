//! W-PARTS-SHARED (04 §7 ▸ Sprite parts): the look belongs to the sprite,
//! so two actors showing one parted sprite show one look, and a scene that
//! can hold two is warned.
//!
//! "Can hold" means capacity (rulings ▸ Thirty-eighth round 2, question
//! 106), held.rs's (ldh-ir spawns.rs's walk): the kinds the scene can
//! spawn, each of a kind's pools counting only where the scene can spawn
//! into it (a spawn it reaches names it, or it passes it to a callee that
//! spawns into it), as its capacity up to two, every pool of the kind so
//! counted adding up (review rv136 F2); its single slot counts one where a
//! spawn the scene reaches names no pool, a pooled kind's included
//! (question 632 (a); 03 ▸ Single kinds). Run on the typed AST, after the
//! elaborator (lib.rs ▸ core_typing).

use std::collections::HashMap;

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::ItemKind;

use crate::held::Held;
use crate::program::CheckedProgram;

/// W-PARTS-SHARED for every scene of the program.
pub(crate) fn check(program: &CheckedProgram<'_>, held: &Held<'_>) -> Vec<Diagnostic> {
    let syms = &program.symbols;
    if syms.sprite_parts.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for parse in program.files {
        for scene in parse.file().items().filter(|i| i.kind == ItemKind::Scene) {
            let Some(name) = scene.name() else { continue };
            let mut counts: HashMap<&str, u64> = HashMap::new();
            let hold = held.scene(name.text);
            let (pools, singles) = (&hold.pools, &hold.singles);
            // What every pool of each kind the scene can spawn into holds,
            // each counting up to two (04 Revision 141: "every pool of its
            // kind"; review rv136 F2).
            let mut pooled: HashMap<&str, u64> = HashMap::new();
            for &p in pools {
                if let Some(sig) = syms.pools.get(p) {
                    let size = held.capacity(p).map_or(1, |n| n.min(2));
                    *pooled.entry(sig.kind).or_default() += size;
                }
            }
            for &kind in &hold.kinds {
                let Some(sprite) = held.sprite_of(kind) else {
                    continue;
                };
                if !syms.sprite_parts.contains_key(sprite) {
                    continue;
                }
                // A pooled kind's pool counts where a reached spawn names
                // it, and its single slot where a spawn naming no pool
                // fills it (question 632 (a)).
                let slots = if syms.kinds.get(kind).is_some_and(|k| k.pooled()) {
                    pooled.get(kind).copied().unwrap_or(0) + u64::from(singles.contains(kind))
                } else {
                    1
                };
                *counts.entry(sprite).or_default() += slots;
            }
            let mut shared: Vec<&str> = counts
                .into_iter()
                .filter(|(_, n)| *n >= 2)
                .map(|(s, _)| s)
                .collect();
            shared.sort_unstable();
            for sprite in shared {
                let span = parse.span(name.token.start, name.token.end());
                let d = Diagnostic::from_catalog(
                    Code::PartsShared,
                    span,
                    &[("scene", name.text), ("sprite", sprite)],
                )
                .expect("08's template, filled with its holes")
                .with_item(format!("scene {}", name.text));
                out.push(d);
            }
        }
    }
    out
}
