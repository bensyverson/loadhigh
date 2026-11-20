//! `saved` vars and `save`, `restore` and `has_save` (05 ▸ Save/SRAM,
//! Revision 690; patterns.md Errata 121): each `saved` var stays in WRAM
//! as any `var`, and the save record is a table of its tag, address and
//! bytes, which ldh-gb's save code walks into and out of a slot of SRAM in
//! ldh-ir's `.sav` format, the one the interpreter's save memory holds.
//! The records follow the typed AST's declaration order, the order the
//! interpreter writes them in (ldh-interp save.rs).

use ldh_ir::ast::{self, Builtin, Origin, Type};
use ldh_ir::lir::{self, Op, Operand};
use ldh_ir::sav::{self, Layout};

use crate::LowerError;
use crate::code::Lower;
use crate::model::Model;
use crate::statics::Statics;

/// What of a `saved` var's type the save record cannot hold yet, by name;
/// None when it can. A text has no layout on the ROM (question 772). A
/// union's record is its layout's bytes, the tag then the largest payload
/// (Revision 751; patterns.md Errata 173), its payload's fields checked as
/// a record's; the built-in `Choice` is no var's type.
fn unsaveable(p: &ast::Program, t: &Type) -> Option<&'static str> {
    match t {
        Type::Text => Some("a `saved` var holding text (05 ▸ Save/SRAM)"),
        Type::Choice => Some("a `saved` var holding a union (05 ▸ Save/SRAM)"),
        Type::Array(e, _) | Type::Optional(e) => unsaveable(p, e),
        Type::Record(r) => (p.records[r.index()].fields.iter()).find_map(|f| unsaveable(p, &f.ty)),
        Type::Union(u) => (p.unions[u.index()].variants.iter())
            .flat_map(|v| &v.fields)
            .find_map(|f| unsaveable(p, &f.ty)),
        _ => None,
    }
}

/// The `saved` vars, in the typed AST's declaration order.
fn saved(p: &ast::Program) -> impl Iterator<Item = (usize, &ast::GlobalDecl)> {
    (p.globals.iter().enumerate()).filter(|(_, g)| g.saved && g.mutability == ast::Mutability::Var)
}

/// Refuses, by name, the first `saved` var in declaration order whose type
/// the save record cannot hold; before the statics, which refuse a type
/// they keep in no slot without saying why.
pub(crate) fn refuse_unsaveable(m: &Model<'_>) -> Result<(), LowerError> {
    for (_, g) in saved(m.p) {
        if let Some(what) = unsaveable(m.p, &g.ty) {
            return Err(LowerError::Unsupported {
                what: what.into(),
                at: m.at(&g.origin),
            });
        }
    }
    Ok(())
}

/// The save record of a program that declares save RAM: each `saved`
/// var's tag and WRAM bytes, and the slots their records make.
pub(crate) fn saves(m: &Model<'_>, statics: &Statics) -> Result<Option<lir::Saves>, LowerError> {
    let Some(sram) = m.p.game.as_ref().and_then(|g| g.sram) else {
        return Ok(None);
    };
    let mut vars = Vec::new();
    for (i, g) in saved(m.p) {
        let slot = statics.vars.get(&(i as u32)).ok_or_else(|| {
            LowerError::Internal(format!("no WRAM place for `saved` var {}", g.name))
        })?;
        let tag = sav::tag(&g.name, &sav::type_form(m.p, &g.ty));
        // A reader finds a tag's first var alone (ldh-gb saves.asm).
        if vars.iter().any(|v: &lir::SavedVar| v.tag == tag) {
            return Err(LowerError::Unsupported {
                what: "two `saved` vars whose tags collide (05 ▸ Save/SRAM); rename one".into(),
                at: m.at(&g.origin),
            });
        }
        vars.push(lir::SavedVar {
            tag,
            address: slot.offset,
            bytes: crate::composite::size(&slot.leaves),
        });
    }
    let lens: Vec<u16> = vars.iter().map(|v| v.bytes).collect();
    let Some(Layout { slots, stride }) = Layout::new(sram, &lens) else {
        let at = saved(m.p).next().map(|(_, g)| m.at(&g.origin));
        return Err(LowerError::Unsupported {
            what: "a save record bigger than the save RAM's first bank (05 ▸ Save/SRAM)".into(),
            at: at.unwrap_or_default(),
        });
    };
    Ok(Some(lir::Saves {
        slots,
        stride,
        vars,
    }))
}

impl Lower<'_> {
    /// `save(slot)`, or `restore(slot)` as a statement, its answer dropped.
    pub(crate) fn save_stmt(&mut self, o: &Origin, c: &ast::Call) -> Result<(), LowerError> {
        let slot = self.slot_arg(c, o)?;
        let op = match c.callee {
            ast::Callee::Builtin(Builtin::Save) => Op::Save { slot },
            _ => Op::Restore { slot, ok: None },
        };
        self.op(o, op);
        Ok(())
    }

    /// `dst = restore(slot)` or `dst = has_save(slot)`.
    pub(crate) fn save_read(
        &mut self,
        c: &ast::Call,
        dst: Operand,
        o: &Origin,
    ) -> Result<(), LowerError> {
        let slot = self.slot_arg(c, o)?;
        let op = match c.callee {
            ast::Callee::Builtin(Builtin::HasSave) => Op::HasSave { slot, dst },
            _ => Op::Restore {
                slot,
                ok: Some(dst),
            },
        };
        self.op(o, op);
        Ok(())
    }

    /// The slot, a `u8` (05 ▸ Save/SRAM).
    fn slot_arg(&mut self, c: &ast::Call, o: &Origin) -> Result<Operand, LowerError> {
        match c.args.as_slice() {
            [ast::Arg::Value(v)] => self.expr(v),
            _ => Err(self.unsupported("a save built-in of other arguments", o)),
        }
    }
}
