//! A parted sprite's look on the ROM (04 §7 ▸ Sprite parts; leaf
//! 1gx7cK). The look belongs to the sprite, not to an actor (04: "two
//! actors showing one parted sprite show one look"), so each parted
//! sprite has one program word, `wLook_<sprite>`, which outlives scenes:
//! a byte a part for its variant, a byte a part for the tiles it has left
//! to stream, and a byte set while its slots wait to be loaded whole with
//! the display off (ldh-gb parts.asm). A part's read is its byte; an
//! assignment is `Op::PartSet`, and `pending` `Op::PartPending`.
//!
//! Which scenes hold a sprite (04: "a scene whose tile set holds the
//! sprite (it declares an actor or a pool that shows it, whether or not
//! one is alive)") is [`holds`], the one table the interpreter's host and
//! the lowering both read (question 803 (a)): the scenes of the slot
//! groups of every kind that shows the sprite, the groups a scene's code,
//! its legend and its actors' code can spawn into (slot_groups.rs).

use std::collections::BTreeSet;

use ldh_ir::ast;
use ldh_ir::lir::{self, Op, Operand, Symbol};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::model::Model;
use crate::statics::GroupSrc;

/// The parted sprites by asset index: `Op::PartSet`'s `sprite` is a
/// position in this list, the order the interpreter streams them in
/// (ldh-interp parts.rs ▸ take: by asset index, then part).
pub(crate) fn parted(p: &ast::Program) -> Vec<usize> {
    (0..p.assets.len())
        .filter(|&a| !p.assets[a].parts.is_empty())
        .collect()
}

/// The word's name for asset `asset`.
pub(crate) fn word_name(p: &ast::Program, asset: usize) -> String {
    format!("wLook_{}", p.assets[asset].name)
}

/// Each parted sprite's look word with its parts' and variants' names,
/// as the layout map places them; a word `memory` does not hold is left
/// out.
pub(crate) fn looks(p: &ast::Program, memory: &lir::Memory) -> Vec<lir::Look> {
    parted(p)
        .into_iter()
        .filter_map(|a| {
            let word = memory.symbol(&word_name(p, a))?.address;
            let parts = p.assets[a]
                .parts
                .iter()
                .map(|part| lir::LookPart {
                    name: part.name.clone(),
                    variants: p.enums[part.ty.index()].members.clone(),
                })
                .collect();
            Some(lir::Look {
                sprite: p.assets[a].name.clone(),
                word,
                parts,
            })
        })
        .collect()
}

/// The runtime's scratch while it streams or loads a sprite's slots
/// (ldh-gb parts.asm's PT_ offsets).
pub(crate) const SCRATCH: (&str, u16) = ("wPartsTmp", 12);

/// Each parted sprite's word placed from `*at`: its parts' variants, their
/// tiles left, and the reload flag; then the runtime's scratch.
pub(crate) fn place(
    m: &Model<'_>,
    at: &mut u16,
    page: crate::statics::Pages,
    words: &mut Vec<Symbol>,
) {
    if !parted(m.p).is_empty() {
        let address = crate::statics::place(at, SCRATCH.1, page);
        words.push(Symbol {
            name: SCRATCH.0.to_owned(),
            address,
            bytes: SCRATCH.1,
        });
    }
    for a in parted(m.p) {
        let bytes = 2 * m.p.assets[a].parts.len() as u16 + 1;
        let address = crate::statics::place(at, bytes, page);
        words.push(Symbol {
            name: word_name(m.p, a),
            address,
            bytes,
        });
    }
}

/// Whether scene `scene` (walk order) holds asset `asset`, from the slot
/// groups `groups`.
pub(crate) fn held(m: &Model<'_>, groups: &[GroupSrc], scene: usize, asset: usize) -> bool {
    groups.iter().any(|g| {
        m.p.kinds[m.kinds[g.kind].index()]
            .sprite
            .is_some_and(|s| s.index() == asset)
            && g.scenes.contains(&scene)
    })
}

/// Every (scene, parted sprite) where the scene's tile set holds the
/// sprite, by name: what the interpreter's `Placement::holds` takes and
/// the ROM's stream reads (question 803 (a)).
pub fn holds(checked: &ldh_check::Checked<'_>) -> Result<BTreeSet<(String, String)>, LowerError> {
    let m = Model::new(checked)?;
    let groups = crate::slot_groups::groups(&m)?;
    let mut out = BTreeSet::new();
    for a in parted(m.p) {
        for (si, s) in m.scenes.iter().enumerate() {
            if held(&m, &groups, si, a) {
                out.insert((
                    m.p.scenes[s.index()].name.clone(),
                    m.p.assets[a].name.clone(),
                ));
            }
        }
    }
    Ok(out)
}

impl crate::code::Lower<'_> {
    /// Asset `sprite`'s word's address and its place among the parted.
    fn look_word(&self, sprite: ast::AssetId) -> (u16, u8) {
        let a = sprite.index();
        let name = word_name(self.m.p, a);
        let address = self
            .statics
            .words
            .iter()
            .find(|w| w.name == name)
            .map_or(0, |w| w.address);
        let ix = parted(self.m.p).iter().position(|&x| x == a).unwrap_or(0);
        (address, ix as u8)
    }

    /// `sprite.part` as an operand: its byte of the look.
    pub(crate) fn part_byte(&self, sprite: ast::AssetId, part: u16) -> Operand {
        Operand::Abs {
            address: self.look_word(sprite).0 + part,
            ty: Scalar::U8,
        }
    }

    /// `sprite.pending`, computed into a temporary.
    pub(crate) fn part_pending(
        &mut self,
        sprite: ast::AssetId,
        o: &ast::Origin,
    ) -> Result<Operand, LowerError> {
        let dst = self.temp(&ast::Type::Scalar(Scalar::Bool), o)?;
        let (_, ix) = self.look_word(sprite);
        self.op(
            o,
            Op::PartPending {
                sprite: ix,
                dst: dst.clone(),
            },
        );
        Ok(dst)
    }

    /// `sprite.part = value`.
    pub(crate) fn part_set(
        &mut self,
        o: &ast::Origin,
        sprite: ast::AssetId,
        part: u16,
        value: &ast::Expr,
    ) -> Result<(), LowerError> {
        let value = self.expr_unpinned(value)?;
        let (word, ix) = self.look_word(sprite);
        self.op(
            o,
            Op::PartSet {
                sprite: ix,
                part: part as u8,
                look: word + part,
                value,
            },
        );
        Ok(())
    }
}
