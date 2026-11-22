//! A spawn's arguments (04 ▸ 3 ▸ Spawn at the statement: the slot
//! reserved, its fields set by their defaults, then by the arguments,
//! each evaluated then; ldh-interp lifecycle.rs ▸ spawn_in). `Op::Spawn`
//! stores arguments computed before it, after `Spawn_G` wrote the image,
//! which is that order wherever the defaults are numbers. A kind whose
//! defaults are code (field_defaults.rs) runs them inside `Spawn_G`, and
//! that code may write state an argument reads (review rv178 F1:
//! `c: u8 = bump()` with `spawn K(a: n + 5)`), so where an argument does
//! not fold, the spawn is made with no arguments, the new slot's address
//! kept, and only when it found a slot are the arguments evaluated and
//! stored through `wRefAt` (refs.rs), as the interpreter evaluates none
//! for a full pool.

use ldh_ir::ast;
use ldh_ir::lir::{KindIx, Op, Operand, Term};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::Lower;
use crate::refs::Held;

/// Whether a spawn of a kind with computed defaults (`computed`) and
/// arguments `args` evaluates its arguments after the spawn routine: any
/// argument that does not fold to numbers.
pub(crate) fn late(
    p: &ast::Program,
    refs: crate::refs::RefForm,
    computed: bool,
    args: &[ast::SpawnArg],
) -> bool {
    computed
        && args
            .iter()
            .any(|a| crate::composite::fold_leaves_in(p, &a.value, refs).is_none())
}

/// Whether any kind of `p` has a field default that does not fold, whose
/// spawns may then store their arguments through `wRefAt` (statics.rs).
pub(crate) fn any_computed(p: &ast::Program, refs: crate::refs::RefForm) -> bool {
    p.kinds.iter().any(|k| {
        k.fields.iter().any(|f| {
            f.decl.default.as_ref().is_some_and(|e| {
                !crate::composite::leaves(p, &f.decl.ty, refs)
                    .is_some_and(|l| crate::composite::folds_to(p, e, refs, l.len()))
            })
        })
    })
}

impl Lower<'_> {
    /// Each argument of `spawn`, a kind `kind`'s, as the field offset its
    /// leaves go to and their values, evaluated in order.
    pub(crate) fn spawn_args(
        &mut self,
        o: &ast::Origin,
        kind: KindIx,
        spawn: &ast::Spawn,
    ) -> Result<Vec<(u16, Operand)>, LowerError> {
        let mut args = Vec::new();
        for a in &spawn.args {
            let (offset, ty) = self.statics.kind_field(kind, a.field)?;
            match (&a.value.kind, ty) {
                (ast::ExprKind::Vector { x, y }, None) => {
                    let [at_x, at_y] = self.statics.kind_vector(kind, a.field)?;
                    let x = self.expr(x)?;
                    let y = self.expr(y)?;
                    args.push((at_x, x));
                    args.push((at_y, y));
                }
                (_, _) if a.value.ty == ast::Type::Text => {
                    // A text field's slot is its descriptor and its copies:
                    // one leaf only while the program stores no template,
                    // so the arm is keyed on the value's own type. A value
                    // holding a wide text's run cannot fit that slot and is
                    // refused by the width's name at the copy's site
                    // (review rv230 F1); a narrow text spawn argument is
                    // not built either, and is refused by name.
                    let slot = self.statics.kind_slot(kind, a.field)?.clone();
                    let parts = self.parts(&a.value)?;
                    if parts.len() > slot.leaves.len() {
                        return Err(self.unsupported(crate::composite::NARROW_TEXT, o));
                    }
                    return Err(self.unsupported("a text spawn argument", o));
                }
                (_, Some(_)) => {
                    let v = self.expr(&a.value)?;
                    args.push((offset, v));
                }
                // A record, a leaf at a time into its field's leaves.
                (_, None) => {
                    let slot = self.statics.kind_slot(kind, a.field)?.clone();
                    let parts = self.parts(&a.value)?;
                    if parts.len() != slot.leaves.len() {
                        return Err(self.unsupported("this spawn argument", o));
                    }
                    for (l, p) in slot.leaves.iter().zip(parts) {
                        args.push((slot.offset + l.rel, p));
                    }
                }
            }
        }
        Ok(args)
    }

    /// The spawn of a kind with computed defaults whose arguments are
    /// evaluated after them (the module's doc): `Op::Spawn` with none and
    /// the new slot's address in `at` (or a temporary), then, where it is
    /// not 0, each argument evaluated and kept, the address copied into
    /// `wRefAt`, and the stores through it.
    pub(crate) fn spawn_late(
        &mut self,
        o: &ast::Origin,
        spawn: &ast::Spawn,
        (kind, group): (KindIx, usize),
        ok: Option<Operand>,
        at: Option<Operand>,
    ) -> Result<(), LowerError> {
        let addr = match at {
            Some(a) => a,
            None => self.temp_of(Scalar::U16, o)?,
        };
        let live_temps = Some(self.next_temp.min(crate::code::TEMPS));
        self.op(
            o,
            Op::Spawn {
                kind,
                group,
                args: Vec::new(),
                ok,
                at: Some(addr.clone()),
                live_temps,
            },
        );
        let (made, done) = (self.new_block(o), self.new_block(o));
        self.live_branch(Held::Value(addr.clone()), o, made, done)?;
        self.enter(made);
        let mark = self.next_temp;
        // The defaults' code may have killed the spawner already: the
        // arguments' procs run whole, as nested runs begun killed do.
        let region = self.begin_dead_region(o)?;
        let args = self.spawn_args(o, kind, spawn);
        let values = args.and_then(|a| {
            let (offsets, values): (Vec<u16>, Vec<Operand>) = a.into_iter().unzip();
            Ok((offsets, self.kept_leaves(values, o)?))
        });
        self.end_dead_region(region);
        let (offsets, values) = values?;
        let ptr = self.ref_ptr(&addr, o)?;
        for (offset, src) in offsets.into_iter().zip(values) {
            let dst = Operand::Ind {
                ptr,
                offset,
                ty: src.ty(),
            };
            self.op(o, Op::Copy { dst, src });
        }
        self.next_temp = mark;
        self.finish(o, Term::Goto(done));
        self.enter(done);
        // The defaults' code may have killed the spawner: its trail stops
        // at the end of the statement, after the arguments are set (04 ▸ 3).
        self.stop_after_spawn();
        Ok(())
    }
}
