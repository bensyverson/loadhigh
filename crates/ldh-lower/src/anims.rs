//! Animations (04 §7 ▸ Animation; 09 ▸ Animations; patterns.md Errata
//! 22): an actor's `anim` holds its animation's first frame + 1 (0 for
//! none), the encoding the interpreter traces (ldh-interp assets.rs ▸
//! traced_anim, S7's), so a sprite's animations must start on distinct
//! frames; a store of another animation than the one playing restarts the
//! cycle (`anim_t` = 0) and of the one playing changes nothing; and phase
//! 6's step (ldh-gb anims.rs) walks each kind's [`lir::Anim`]s.

use ldh_ir::ast::{self, AnimIx, AssetData, AssetId, Origin, RootField};
use ldh_ir::lir::{self, Cond, Op, Operand, Term};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::Lower;

/// The `anim` byte of animation `anim` of `sprite`: its first frame + 1.
pub(crate) fn code(p: &ast::Program, sprite: AssetId, anim: AnimIx) -> Option<u8> {
    let AssetData::Sprite { anims, .. } = &p.assets.get(sprite.index())?.data else {
        return None;
    };
    let first = *anims.get(anim.0 as usize)?.frames.first()?;
    u8::try_from(first + 1).ok()
}

/// Kind `k`'s animations for phase 6's step: each with its `anim` byte
/// and its frame at each count of its cycle, or why the step cannot hold
/// them (a cycle past the one-byte `anim_t`, two starting on one frame).
pub(crate) fn kind_anims(p: &ast::Program, k: &ast::KindDecl) -> Result<Vec<lir::Anim>, String> {
    let Some(s) = k.sprite else {
        return Ok(Vec::new());
    };
    let Some(AssetData::Sprite { anims, .. }) = p.assets.get(s.index()).map(|d| &d.data) else {
        return Ok(Vec::new());
    };
    let mut out: Vec<lir::Anim> = Vec::new();
    for (i, a) in anims.iter().enumerate() {
        let code =
            code(p, s, AnimIx(i as u32)).ok_or("an animation of no frames or past frame 254")?;
        if out.iter().any(|o| o.code == code) {
            return Err(format!(
                "two animations of sprite `{}` starting on one frame (the `anim` byte holds the first frame)",
                p.assets[s.index()].name
            ));
        }
        let cycle = usize::from(a.every) * a.frames.len();
        if cycle == 0 || cycle > 256 {
            return Err(format!(
                "an animation cycle of {cycle} ticks (`anim_t` is one byte)"
            ));
        }
        let ticks = (0..cycle)
            .map(|t| {
                u8::try_from(a.frames[t / usize::from(a.every)]).map_err(|_| "a frame past 255")
            })
            .collect::<Result<Vec<u8>, _>>()?;
        out.push(lir::Anim { code, ticks });
    }
    Ok(out)
}

/// Every kind's animations, in walk order, refusing a kind's by name.
pub(crate) fn all(m: &crate::model::Model<'_>) -> Result<Vec<Vec<lir::Anim>>, LowerError> {
    m.kinds
        .iter()
        .map(|k| {
            let d = &m.p.kinds[k.index()];
            kind_anims(m.p, d).map_err(|what| LowerError::Unsupported {
                what,
                at: m.at(&d.origin),
            })
        })
        .collect()
}

impl Lower<'_> {
    /// `dst` = `value` as an actor's `anim` takes it: when it differs, the
    /// store and `anim_t` (the next byte) = 0; when it is the one playing,
    /// nothing (04 §7 ▸ Animation, ruled).
    pub(crate) fn anim_store(
        &mut self,
        o: &Origin,
        dst: Operand,
        value: Operand,
    ) -> Result<(), LowerError> {
        let t = next_byte(&dst).ok_or_else(|| self.unsupported("an `anim` held here", o))?;
        let (store, join) = (self.new_block(o), self.new_block(o));
        self.finish(
            o,
            Term::If {
                cond: Cond::Compare {
                    op: lir::Compare::Ne,
                    a: dst.clone(),
                    b: value.clone(),
                },
                then: store,
                otherwise: join,
            },
        );
        self.enter(store);
        self.op(o, Op::Copy { dst, src: value });
        self.op(
            o,
            Op::Copy {
                dst: t,
                src: Operand::Imm {
                    value: 0,
                    ty: Scalar::U8,
                },
            },
        );
        self.finish(o, Term::Goto(join));
        self.enter(join);
        Ok(())
    }

    /// An animation value as `anim` holds it: `none` 0, an animation
    /// (wrapped into the optional or not) its byte.
    pub(crate) fn anim_value(&mut self, e: &ast::Expr) -> Result<Operand, LowerError> {
        match &e.kind {
            ast::ExprKind::None => Ok(Operand::Imm {
                value: 0,
                ty: Scalar::U8,
            }),
            ast::ExprKind::Convert {
                conversion: ast::Conversion::Some,
                value,
            } => self.expr(value),
            _ => self.expr(e),
        }
    }

    /// `anim NAME` or `anim none` in an actor's script.
    pub(crate) fn anim_stmt(&mut self, o: &Origin, a: Option<AnimIx>) -> Result<(), LowerError> {
        let lir::ScriptOwner::Kind(k) = self.owner else {
            return Err(self.unsupported("`anim` in a scene", o));
        };
        let decl = &self.m.p.kinds[self.m.kinds[k].index()];
        let field = decl
            .fields
            .iter()
            .position(|f| f.root == Some(RootField::Anim))
            .ok_or_else(|| LowerError::Internal("a kind with no `anim`".into()))?;
        let value = match (a, decl.sprite) {
            (None, _) => 0,
            (Some(a), Some(s)) => {
                code(self.m.p, s, a).ok_or_else(|| self.unsupported("this animation", o))?
            }
            (Some(_), None) => return Err(self.unsupported("`anim` of a kind with no sprite", o)),
        };
        let slot = self
            .statics
            .kind_slot(k, ast::FieldIx(field as u32))?
            .clone();
        let dst = self
            .own_leaves(&slot)
            .pop()
            .ok_or_else(|| LowerError::Internal("an `anim` of no leaf".into()))?;
        let value = Operand::Imm {
            value: i64::from(value),
            ty: Scalar::U8,
        };
        self.anim_store(o, dst, value)
    }
}

/// The operand one byte past `o` (an actor's `anim_t` after its `anim`).
fn next_byte(o: &Operand) -> Option<Operand> {
    let ty = Scalar::U8;
    Some(match *o {
        Operand::Base { offset, .. } => Operand::Base {
            offset: offset + 1,
            ty,
        },
        Operand::Saved { offset, .. } => Operand::Saved {
            offset: offset + 1,
            ty,
        },
        Operand::Abs { address, .. } => Operand::Abs {
            address: address + 1,
            ty,
        },
        Operand::Other { offset, .. } => Operand::Other {
            offset: offset + 1,
            ty,
        },
        Operand::Ind { ptr, offset, .. } => Operand::Ind {
            ptr,
            offset: offset + 1,
            ty,
        },
        Operand::Single { group, offset, .. } => Operand::Single {
            group,
            offset: offset + 1,
            ty,
        },
        Operand::Imm { .. } | Operand::Tmp { .. } => return None,
    })
}
