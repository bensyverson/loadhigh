//! The expression forms `value` forwards to, each in its own frame so that
//! `value`'s stays small: a nesting the checker accepts stacks `value` once
//! per level (tests/it/rv22/limits.rs; ldh-check's gotchas on `call`).

use ldh_ir::ast::{
    self, ButtonSet, Cast, Check, Conversion, DefaultOf, ExprKind, IndexOf, Name, Type, UnaryOp,
};
use ldh_tables::{Scalar, Value, bit_not, checked_as, convert, one_type};

use crate::depth::FORM_WEIGHT;
use crate::error::{DebugCheck, Fault, R, Unsupported};
use crate::exec::Exec;
use crate::trail::Env;
use crate::value::{MISTYPED, Val};

/// The scalar a typed AST type is held as, when it is one: a number or
/// `bool`, an enum's or `Dir`'s tag (a `u8`), a typed index's or row's
/// integer.
pub fn scalar(ty: &Type) -> Option<Scalar> {
    Some(match ty {
        Type::Scalar(s) => *s,
        // A frame and a tile kind are their index in their asset's
        // members, and an animation its index + 1 (0 is an actor's `anim`
        // none): a `u8` each, as the S2 prototype and S7's ROM hold them.
        Type::Enum(_) | Type::Dir | Type::Frame(_) | Type::Tile(_) | Type::Anim(_) => Scalar::U8,
        Type::Index(_, w) | Type::Row(_, w) => w.scalar(),
        _ => return None,
    })
}

/// `-n`: a number whose negation its type does not hold (a signed
/// minimum, `fx`'s and `px`'s included) is the overflow debug check
/// (question 400; rulings ▸ Seventy-eighth round 3).
fn negate(n: Value, at: &str) -> R<Value> {
    one_type::neg(n)
        .map_err(|e| crate::arith::overflow_fault(crate::error::OverflowOp::Neg, n, 0, e, at))
}

impl<'a> Exec<'_, 'a> {
    /// `op e`, in `e`'s type, which is the node's (04 §6; a `Dir` is
    /// already its unit `v2` where the tree converted it).
    pub(crate) fn unary(
        &mut self,
        op: UnaryOp,
        operand: &'a ast::Expr,
        env: &mut Env,
        base: usize,
    ) -> R<Val> {
        crate::chain::plain_operands(&operand.ty, None, self.text(&operand.origin))?;
        let v = self.value(operand, env, base)?;
        unary_apply(op, v, self.text(&operand.origin))
    }

    /// Every other form; the ones that nest an expression are weighed once
    /// more, since they stack too.
    pub(crate) fn form(&mut self, e: &'a ast::Expr, env: &mut Env, base: usize) -> R<Val> {
        if let ExprKind::OptField { .. }
        | ExprKind::OptAlive(_)
        | ExprKind::Coalesce { .. }
        | ExprKind::ChainCall(_) = e.kind
        {
            self.deeper(FORM_WEIGHT, self.text(&e.origin))?;
            let out = self.chain_form(e, env, base);
            self.shallower(FORM_WEIGHT);
            return out;
        }
        if let ExprKind::Convert { .. }
        | ExprKind::Index { .. }
        | ExprKind::If { .. }
        | ExprKind::Vector { .. }
        | ExprKind::ArrayRule { .. }
        | ExprKind::Alive(_) = e.kind
        {
            self.deeper(FORM_WEIGHT, self.text(&e.origin))?;
            let out = self.nesting_form(e, env, base);
            self.shallower(FORM_WEIGHT);
            return out;
        }
        self.leaf_form(e, env, base)
    }

    fn nesting_form(&mut self, e: &'a ast::Expr, env: &mut Env, base: usize) -> R<Val> {
        let at = self.text(&e.origin);
        match &e.kind {
            ExprKind::Convert { conversion, value } => {
                let v = self.value(value, env, base)?;
                self.convert(*conversion, v, &value.ty, &e.ty, at)
            }
            // A table's subscript reads its one row (table.rs).
            ExprKind::Index { base: b, index }
                if matches!(b.kind, ExprKind::Name(Name::Table(_))) =>
            {
                let ExprKind::Name(Name::Table(t)) = b.kind else {
                    unreachable!("tested by the guard")
                };
                let i = self.value(index, env, base)?.int(at)?;
                self.table_row(t, i, at)
            }
            ExprKind::Index { base: b, index } => {
                let v = self.value(b, env, base)?;
                if self.chain_absent(b, &v)? {
                    return Ok(crate::chain::none_of(&e.ty));
                }
                let i = self.value(index, env, base)?.int(at)?;
                self.element(v, i, at)
            }
            ExprKind::If {
                cond,
                then,
                otherwise,
            } => {
                let arm = if self.value(cond, env, base)?.truth(at)? {
                    then
                } else {
                    otherwise
                };
                self.value(arm, env, base)
            }
            ExprKind::Vector { x, y } => {
                let x = self.value(x, env, base)?;
                let y = self.value(y, env, base)?;
                match (x, y) {
                    (Val::Num(x), Val::Num(y)) => Ok(Val::Vec2(x, y)),
                    _ => Err(Unsupported::new(MISTYPED, at).into()),
                }
            }
            ExprKind::ArrayRule {
                binder,
                from,
                to,
                element,
            } => self.array_rule((*binder, from, to, element), &e.ty, env, base, at),
            ExprKind::Alive(b) => match b.kind {
                // `K.alive` is false once K's one actor is killed (04 ▸ 3).
                ExprKind::Name(Name::Single(k)) => self.alive(self.single(k.index()).ok()),
                _ => match self.value(b, env, base)? {
                    Val::Actor(r) => self.alive(r),
                    _ => Err(Unsupported::new(MISTYPED, at).into()),
                },
            },
            _ => unreachable!("form sends only nesting forms"),
        }
    }

    /// Item `i` of `v`: an array's element, a pool's slot, or a ring's
    /// item, the oldest its 0 (rulings ▸ Ninety-second round 8); an index
    /// past the items, a ring's `size()` included, is the bounds check.
    pub(crate) fn element(&mut self, v: Val, i: i64, at: &str) -> R<Val> {
        match v {
            Val::Array(items) | Val::Ring(items) => {
                let len = items.len();
                usize::try_from(i)
                    .ok()
                    .and_then(|i| items.into_iter().nth(i))
                    .ok_or_else(|| DebugCheck::Bounds { index: i, len }.into())
            }
            Val::Pool(g) => self.pool_slot(g, i),
            _ => Err(Unsupported::new(MISTYPED, at).into()),
        }
    }

    /// `v`, of type `from`, converted to `to` as conversion `c` says
    /// (design part 12 ▸ The typed AST 2; 04 ▸ 6 for `as` and `as!`).
    pub(crate) fn convert(
        &mut self,
        c: Conversion,
        v: Val,
        from: &Type,
        to: &Type,
        at: &str,
    ) -> R<Val> {
        let target = || scalar(to).ok_or_else(|| Fault::from(Unsupported::new(MISTYPED, at)));
        Ok(match (c, v) {
            // A row where its record is expected: a copy out of ROM.
            (Conversion::RowRecord, v) => self.record_of_row(&v, from, at)?,
            (Conversion::Widen, Val::Num(n)) => Val::Num(convert(n, target()?)),
            (Conversion::IndexInt, Val::Num(n)) => Val::Num(Value::new(n.raw(), target()?)),
            (Conversion::Vel2ToV2, Val::Vec2(x, y)) => {
                Val::Vec2(convert(x, Scalar::Px), convert(y, Scalar::Px))
            }
            (Conversion::DirUnit, Val::Num(tag)) => crate::dir_vec::unit(tag.raw(), at)?,
            (Conversion::Some, v) => v,
            (Conversion::Cast { cast, check }, Val::Num(n)) => {
                Val::Num(self.cast(cast, check, n, from, to, at)?)
            }
            _ => {
                return Err(Unsupported::new("this conversion", at).into());
            }
        })
    }

    /// `n as T` (`check` Checked) or `n as! T` (04 ▸ 6), `T` the scalar
    /// `to` is held as.
    fn cast(
        &self,
        cast: Cast,
        check: Check,
        n: Value,
        _from: &Type,
        to: &Type,
        at: &str,
    ) -> R<Value> {
        let target = scalar(to).ok_or_else(|| Unsupported::new(MISTYPED, at))?;
        let checked = check == Check::Checked;
        match cast {
            Cast::Number | Cast::TagInt | Cast::IntEnum if checked => {
                let out = checked_as(n, target).map_err(DebugCheck::Narrowing)?;
                if let (Cast::IntEnum, Some(members)) = (cast, self.members(to))
                    && (out.raw() < 0 || out.raw() as usize >= members)
                {
                    return Err(DebugCheck::EnumRange {
                        value: n.raw(),
                        members,
                    }
                    .into());
                }
                Ok(out)
            }
            Cast::Number | Cast::TagInt | Cast::IntEnum => Ok(convert(n, target)),
            Cast::BoolInt => Ok(Value::new(n.raw(), target)),
            // 1.0's raw bits: a fixed-point value is its value times 256.
            Cast::BoolFixed => Ok(Value::new(n.raw() << 8, target)),
            // `k as arr.Index` is interpreter-checked (03 ▸ Arrays), as an
            // index into the array is; a table's `Row` likewise.
            Cast::IntIndex | Cast::IntRow if checked => {
                let len = self.index_len(to, at)?;
                if usize::try_from(n.raw()).is_ok_and(|i| i < len) {
                    Ok(Value::new(n.raw(), target))
                } else {
                    Err(DebugCheck::Bounds {
                        index: n.raw(),
                        len,
                    }
                    .into())
                }
            }
            Cast::IntIndex | Cast::IntRow => Ok(convert(n, target)),
            // `k as hero` stops past the sprite's frames as an index into
            // its `frames` does; any integer type reaches the check whole.
            Cast::IntFrame if checked => {
                let len = self.frame_count(to, at)?;
                if usize::try_from(n.raw()).is_ok_and(|i| i < len) {
                    Ok(Value::new(n.raw(), target))
                } else {
                    Err(DebugCheck::Bounds {
                        index: n.raw(),
                        len,
                    }
                    .into())
                }
            }
            Cast::IntFrame => Ok(convert(n, target)),
        }
    }

    /// How many frames the sprite of frame type `ty` names.
    fn frame_count(&self, ty: &Type, at: &str) -> R<usize> {
        match ty {
            Type::Frame(a) => Ok(self.model.typed.assets[a.index()].members.len()),
            _ => Err(Unsupported::new(MISTYPED, at).into()),
        }
    }

    /// How many values a typed index or row type has: its array's length,
    /// its table's rows, or its pool's capacity.
    fn index_len(&self, ty: &Type, at: &str) -> R<usize> {
        let typed = self.model.typed;
        match ty {
            Type::Index(IndexOf::Global(g), _) => match &typed.globals[g.index()].ty {
                Type::Array(_, n) => Ok(*n as usize),
                _ => Err(Unsupported::new(MISTYPED, at).into()),
            },
            Type::Index(IndexOf::Table(t), _) => Ok(typed.tables[t.index()].rows.len()),
            Type::Index(IndexOf::Pool(p), _) => Ok(usize::from(typed.pools[p.index()].capacity)),
            Type::Row(t, _) => Ok(typed.tables[t.index()].rows.len()),
            _ => Err(Unsupported::new(MISTYPED, at).into()),
        }
    }

    /// Each of `items`' values, in order.
    fn values(&mut self, items: &'a [ast::Expr], env: &mut Env, base: usize) -> R<Vec<Val>> {
        let mut out = Vec::with_capacity(items.len());
        for i in items {
            out.push(self.value(i, env, base)?);
        }
        Ok(out)
    }

    /// The forms that do not nest an expression.
    fn leaf_form(&mut self, e: &'a ast::Expr, env: &mut Env, base: usize) -> R<Val> {
        let at = self.text(&e.origin);
        match &e.kind {
            // Never met: a tree holding an Error is refused before it runs
            // (lib.rs ▸ Interp::new).
            ExprKind::Error => Err(Unsupported::new(crate::REFUSED, at).into()),
            ExprKind::Member(m) => Ok(Val::Num(Value::new(i64::from(m.0), Scalar::U8))),
            ExprKind::Frame { frame, .. } => {
                Ok(Val::Num(Value::new(i64::from(*frame), Scalar::U8)))
            }
            ExprKind::TileKind { kind, .. } => {
                Ok(Val::Num(Value::new(i64::from(*kind), Scalar::U8)))
            }
            ExprKind::Anim { anim, .. } => Ok(crate::assets::anim_value(*anim)),
            ExprKind::SceneMap(s) => self.scene_map(Some(*s), at),
            // A reference's `none`, an `Anim?`'s 0, or the `none` a chain's
            // optional value is compared with (chain.rs).
            ExprKind::None => match &e.ty {
                Type::Optional(_) => Ok(crate::chain::none_of(&e.ty)),
                _ => Err(Unsupported::new(MISTYPED, at).into()),
            },
            ExprKind::Button { set, button } => {
                let w = &self.world;
                let v = match set {
                    ButtonSet::Held => w.held.has(*button),
                    ButtonSet::Pressed => w.pressed(*button),
                    ButtonSet::Released => w.released(*button),
                };
                Ok(Val::Num(Value::bool(v)))
            }
            ExprKind::Default(DefaultOf::Param(c, p)) => {
                let d = self.model.typed.callables[c.index()].params[p.index()]
                    .default
                    .as_ref();
                let d = self.need(d, at)?;
                // A default is elaborated in its declaration's scope, with
                // no locals (part 12 ▸ The sugar table).
                self.value(d, &mut Env::default(), 0)
            }
            // `spawn K(…)` as a value: the reference, or `none` when the
            // pool is full (04 ▸ 3).
            ExprKind::Spawn(s) => Ok(Val::Actor(self.spawn(s, env, base, at)?)),
            // `[]` where a ring is expected starts it empty.
            ExprKind::Array(items) if matches!(e.ty, Type::Ring(..)) => {
                Ok(Val::Ring(self.values(items, env, base)?))
            }
            ExprKind::Array(items) => Ok(Val::Array(self.values(items, env, base)?)),
            ExprKind::Record { fields, .. } => Ok(Val::Record(self.values(fields, env, base)?)),
            ExprKind::Default(DefaultOf::Field(r, f)) => {
                let d = self.model.typed.records[r.index()].fields[f.index()]
                    .default
                    .as_ref();
                let d = self.need(d, at)?;
                self.value(d, &mut Env::default(), 0)
            }
            ExprKind::Await(_) => Err(Unsupported::new("an `await` (stage C)", at).into()),
            ExprKind::Variant { variant, payload } => {
                Ok(Val::Variant(variant.0, self.values(payload, env, base)?))
            }
            ExprKind::Is { value, variant } => {
                let is =
                    matches!(self.value(value, env, base)?, Val::Variant(v, _) if v == variant.0);
                Ok(Val::Num(Value::new(i64::from(is), Scalar::Bool)))
            }
            // A row is its index, of the integer its type is held as.
            ExprKind::Row(_, r) => {
                let s = scalar(&e.ty).ok_or_else(|| Unsupported::new(MISTYPED, at))?;
                Ok(Val::Num(Value::new(i64::from(r.0), s)))
            }
            ExprKind::Default(DefaultOf::Payload(u, v, f)) => {
                let d = self.model.typed.unions[u.index()].variants[v.index()].fields[f.index()]
                    .default
                    .as_ref();
                let d = self.need(d, at)?;
                self.value(d, &mut Env::default(), 0)
            }
            ExprKind::Text(g) => Ok(Val::Text(crate::text::Text::literal(g))),
            // Stored: a template shown at once never reaches here
            // (draw.rs ▸ glyphs).
            ExprKind::Template(parts) => self.store_template(parts, env, base, at),
            ExprKind::Frames(_) => Err(Unsupported::new("this expression", at).into()),
            // `value` and `form` send these elsewhere.
            ExprKind::Const(_)
            | ExprKind::Name(_)
            | ExprKind::Field { .. }
            | ExprKind::Alive(_)
            | ExprKind::Index { .. }
            | ExprKind::Unary { .. }
            | ExprKind::Binary { .. }
            | ExprKind::Convert { .. }
            | ExprKind::If { .. }
            | ExprKind::Call(_)
            | ExprKind::Vector { .. }
            | ExprKind::ArrayRule { .. }
            | ExprKind::OptField { .. }
            | ExprKind::OptAlive(_)
            | ExprKind::Coalesce { .. }
            | ExprKind::ChainCall(_) => Err(Unsupported::new(MISTYPED, at).into()),
        }
    }
}

/// `op v` once `v` is known.
fn unary_apply(op: UnaryOp, v: Val, at: &str) -> R<Val> {
    match (op, v) {
        (UnaryOp::Not, v) => Ok(Val::Num(Value::bool(!v.truth(at)?))),
        (UnaryOp::Neg, Val::Num(n)) => negate(n, at).map(Val::Num),
        (UnaryOp::Neg, Val::Vec2(x, y)) => Ok(Val::Vec2(negate(x, at)?, negate(y, at)?)),
        (UnaryOp::BitNot, Val::Num(n)) => bit_not(n)
            .map(Val::Num)
            .map_err(|err| Fault::arith(err, at)),
        _ => Err(Unsupported::new(MISTYPED, at).into()),
    }
}
