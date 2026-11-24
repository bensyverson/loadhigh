//! The built-in functions' values once their arguments are evaluated (04 ▸
//! 6), out of the frame that evaluates them (call.rs ▸ builtin). Every
//! argument arrives in the type the typed AST gave it, and the result is
//! of the call's type: `min`, `max` and `clamp` (now `min(max(…))`) hold
//! their arguments to one type, and `abs` of a literal is folded already
//! (part 12 ▸ The sugar table).

use ldh_ir::ast::{Builtin, Expr, ExprKind, Name, Type};
use ldh_tables::{Value, ceil, floor, round};

use crate::error::{DebugCheck, Fault, R, Unsupported};
use crate::exec::Exec;
use crate::forms::scalar;
use crate::trail::{Env, ForOver};
use crate::value::{MISTYPED, Val};

impl<'a> Exec<'_, 'a> {
    /// `any(set, pred)` (`any` true) or `all(set, pred)` over an array:
    /// `pred` with `it` each element in index order, as `for x in arr`
    /// binds it, stopping at the first element that settles the answer (03
    /// ▸ A protocol as the set of its live conformers, Revision 115), or
    /// over a pool's or a protocol's live actors, `it` each reference in
    /// walk order (sets.rs).
    pub(crate) fn any_all(
        &mut self,
        any: bool,
        set: &'a Expr,
        pred: &'a Expr,
        env: &mut Env,
        base: usize,
        at: &str,
    ) -> R<Val> {
        // A pool's or a protocol's members killed this tick every walk
        // skips; an array's elements are all visited, a reference to a
        // killed actor included, as `for` visits them (04 §3 ▸ Kill during
        // iteration; exec.rs ▸ for_step).
        let (items, over) = match &set.kind {
            ExprKind::Name(Name::Protocol(p)) => (self.conformers(*p), ForOver::Pool),
            _ => match self.value(set, env, base)? {
                Val::Array(items) => (items, ForOver::Array(None)),
                Val::Pool(g) => (self.group_members(g), ForOver::Pool),
                _ => return Err(Unsupported::new(MISTYPED, at).into()),
            },
        };
        for item in items {
            // A member killed while the walk runs (by a predicate's call) is
            // skipped when reached, as `for` skips it.
            if over == ForOver::Pool
                && let Val::Actor(Some(r)) = &item
                && self.world.resolve(*r)?.is_none_or(|a| a.killed)
            {
                continue;
            }
            self.world.it.push(item);
            let held = self.value(pred, env, base).and_then(|v| v.truth(at));
            self.world.it.pop();
            if held? == any {
                return Ok(Val::Num(Value::bool(any)));
            }
        }
        Ok(Val::Num(Value::bool(!any)))
    }

    /// A built-in's value from its arguments' values; `ty` is the call's.
    pub(crate) fn builtin_apply(
        &mut self,
        b: Builtin,
        vals: Vec<Val>,
        ty: &Type,
        at: &str,
    ) -> R<Val> {
        let result = || scalar(ty).ok_or_else(|| Fault::from(Unsupported::new(MISTYPED, at)));
        match (b, vals.as_slice()) {
            (Builtin::Abs, [Val::Num(v)]) => {
                // `abs` of a signed minimum overflows (04 ▸ 6).
                if v.ty().signed() && v.raw() == v.ty().lo() {
                    return Err(DebugCheck::AbsOverflow(*v).into());
                }
                Ok(Val::Num(Value::new(v.raw().abs(), v.ty())))
            }
            (Builtin::Min | Builtin::Max, [first, rest @ ..]) if !rest.is_empty() => {
                let f = if b == Builtin::Max {
                    ldh_tables::one_type::max
                } else {
                    ldh_tables::one_type::min
                };
                let t = result()?;
                let mut acc = first.num(t, at)?;
                for v in rest {
                    acc = f(acc, v.num(t, at)?).map_err(|e| Fault::arith(e, at))?;
                }
                Ok(Val::Num(acc))
            }
            (Builtin::Sign, [Val::Num(n)]) => Ok(Val::Num(Value::new(n.raw().signum(), result()?))),
            (Builtin::Floor, [Val::Num(v)]) => Ok(Val::Num(floor(*v))),
            (Builtin::Ceil, [Val::Num(v)]) => Ok(Val::Num(ceil(*v))),
            (Builtin::Round, [Val::Num(v)]) => Ok(Val::Num(round(*v))),
            // The byte angle indexes the one `SIN` table both executors
            // read; `cos` is the entry a quarter turn on (ldh-tables ▸ trig).
            (Builtin::Sin | Builtin::Cos, [angle]) => {
                let a = angle.int(at)? as u8;
                let a = if b == Builtin::Cos {
                    a.wrapping_add(64)
                } else {
                    a
                };
                Ok(Val::Num(ldh_tables::SIN.at(a)))
            }
            // The byte-angle built-ins read the same tables the ROM does
            // (ldh-tables trig.rs; 04 ▸ 6 ▸ Byte angles).
            (Builtin::Rotated, [Val::Vec2(x, y), by]) => {
                let (rx, ry) = ldh_tables::rotated(&ldh_tables::SIN, *x, *y, by.int(at)? as u8);
                Ok(Val::Vec2(rx, ry))
            }
            (Builtin::AngleOf, [Val::Vec2(x, y)]) => Ok(Val::Num(Value::new(
                i64::from(ldh_tables::angle_of(*x, *y)),
                result()?,
            ))),
            (Builtin::Aim, [Val::Vec2(fx, fy), Val::Vec2(tx, ty), Val::Num(speed), dirs]) => {
                let (dx, dy) = (
                    ldh_tables::whole_offset(*tx, *fx),
                    ldh_tables::whole_offset(*ty, *fy),
                );
                let dirs = u16::try_from(dirs.int(at)?).unwrap_or(0);
                let aimed =
                    ldh_tables::aim(&ldh_tables::SIN, dx, dy, *speed, dirs).map_err(|_| {
                        Unsupported::new("an `aim` whose `dirs` is not a power of two to 256", at)
                    })?;
                Ok(Val::Vec2(aimed.vx, aimed.vy))
            }
            (Builtin::Rand(stream), [lo, hi]) => {
                let (lo, hi) = (lo.int(at)?, hi.int(at)?);
                // `world.rng` is the default stream, then the program's
                // streams in id order (lib.rs ▸ Interp::new).
                let i = stream.map_or(0, |s| s.index() + 1);
                let s = self
                    .world
                    .rng
                    .get_mut(i)
                    .ok_or_else(|| Unsupported::new("an rng stream with no state", at))?;
                let r = i64::from(s.rand(lo as i16, hi as i16));
                Ok(Val::Num(Value::new(r, result()?)))
            }
            (Builtin::Len, [Val::Array(items)]) => {
                Ok(Val::Num(Value::new(items.len() as i64, result()?)))
            }
            (Builtin::PropsAt | Builtin::TileAt, [m, cx, cy]) => {
                let (cx, cy) = (cx.int(at)?, cy.int(at)?);
                self.observe_cell(m, cx, cy, at);
                if b == Builtin::TileAt {
                    self.tile_at(m, cx, cy, at)
                } else {
                    self.props_at(m, cx, cy, at)
                }
            }
            (Builtin::ScrollXAt | Builtin::ScrollYAt, [line]) => {
                self.scroll_at(b == Builtin::ScrollXAt, line.int(at)?, result()?)
            }
            (Builtin::ShowAt, [line]) => self.show_at(line.int(at)?, result()?),
            (Builtin::Restore, [slot]) => self.restore_slot(slot, at),
            (Builtin::Canvas(op), vals) => self.canvas_op(op, vals, at),
            (Builtin::HasSave, [slot]) => self.has_save(slot, at),
            _ => Err(Unsupported::new("this built-in call", at).into()),
        }
    }
    /// `stream.reseed(n)`: the named stream's state becomes `n`, a `u16`
    /// (04 ▸ 6, `rand` streams, Revision 1554); 0 is the debug check
    /// [`DebugCheck::SeedZero`], the stream left as it was.
    pub(crate) fn reseed(&mut self, stream: ldh_ir::ast::RngId, n: i64, at: &str) -> R<()> {
        // `world.rng` is the default stream, then the program's streams in
        // id order (lib.rs ▸ Interp::new).
        let s = self
            .world
            .rng
            .get_mut(stream.index() + 1)
            .ok_or_else(|| Unsupported::new("an rng stream with no state", at))?;
        *s = ldh_tables::RandStream::new(n as u16).map_err(|_| DebugCheck::SeedZero)?;
        Ok(())
    }

    /// `pool.count` and `pool.first` of `pool`, a declared pool or a pool
    /// parameter's (the pool the caller passed): its live members, those
    /// spawned and not killed (an actor killed this tick reads as not
    /// alive, 04 ▸ 3), and the one in the lowest slot, or `none` (rulings ▸
    /// Seventy-ninth round 2). Out of line, off the call path's frame.
    #[inline(never)]
    pub(crate) fn pool_builtin(
        &mut self,
        b: Builtin,
        pool: &'a Expr,
        ty: &Type,
        (env, base): (&mut Env, usize),
        at: &str,
    ) -> R<Val> {
        let Val::Pool(g) = self.value(pool, env, base)? else {
            return Err(Unsupported::new(MISTYPED, at).into());
        };
        let w = &self.world;
        let mut live = (0..w.groups[g].slots.len()).filter(|&s| self.member(g, s));
        match b {
            Builtin::First => Ok(Val::Actor(live.next().map(|s| w.reference(g, s)))),
            _ => {
                let t = scalar(ty).ok_or_else(|| Fault::from(Unsupported::new(MISTYPED, at)))?;
                Ok(Val::Num(Value::new(live.count() as i64, t)))
            }
        }
    }

    /// Whether slot `s` of walk group `g` holds a member `first`, `count`
    /// and a subscript see: live, not reserved this tick, not killed.
    fn member(&self, g: usize, s: usize) -> bool {
        self.world.groups[g].slots[s]
            .as_ref()
            .is_some_and(|a| a.live && !a.killed)
    }

    /// `xs[i]` of a pool, declared or a pool parameter's (03 ▸ Optional
    /// references: a pool subscript is `Kind?`; 03 ▸ Pool parameters,
    /// Revision 151): the member in slot `i`, or `none` for a slot that
    /// holds none `first` would see. An index past the pool's capacity is a
    /// debug check, as an array's index out of range is (04 ▸ 6; question
    /// 660). Out of line, off the expression recursion's frame.
    #[inline(never)]
    pub(crate) fn pool_slot(&self, g: usize, i: i64) -> R<Val> {
        let len = self.world.groups[g].slots.len();
        let s = usize::try_from(i)
            .ok()
            .filter(|&s| s < len)
            .ok_or(DebugCheck::Bounds { index: i, len })?;
        let r = self.member(g, s).then(|| self.world.reference(g, s));
        Ok(Val::Actor(r))
    }
}
