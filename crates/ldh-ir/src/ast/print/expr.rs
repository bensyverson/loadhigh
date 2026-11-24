//! Printing expressions, places, calls, waits and patterns.

use ldh_tables::Value;

use super::Printer;
use super::words::{button, conversion_word};
use crate::ast::place::{Place, PlaceBase, PlaceSeg};
use crate::ast::stmt::{Pattern, PatternKind};
use crate::ast::ty::Type;
use crate::ast::{
    Arg, Axis, ButtonSet, Call, Callee, DefaultOf, Expr, ExprKind, FadeDirection, MenuOption,
    MenuSource, Name, Operands, Spawn, SpawnTarget, Spawned, Speed, TemplatePart, UnaryOp, Vector,
    Wait,
};

/// A constant: `3u8`, `-1i8`, `true`, `1.5fx`. Fixed point prints its
/// exact decimal, which eight digits always hold (1/256 = 0.00390625).
fn constant(v: Value) -> String {
    let ty = v.ty();
    if ty == ldh_tables::Scalar::Bool {
        return (v.raw() != 0).to_string();
    }
    if !ty.fixed() {
        return format!("{}{ty}", v.raw());
    }
    let sign = if v.raw() < 0 { "-" } else { "" };
    let abs = v.raw().unsigned_abs();
    let frac = (abs % 256) * 390_625;
    let digits = format!("{frac:08}");
    let digits = digits.trim_end_matches('0');
    let digits = if digits.is_empty() { "0" } else { digits };
    format!("{sign}{}.{digits}{ty}", abs / 256)
}

fn list(items: impl IntoIterator<Item = String>) -> String {
    items.into_iter().collect::<Vec<_>>().join(", ")
}

impl Printer<'_> {
    /// `hero.idle`: member `i` of asset `a`, a frame or tile kind, or an
    /// animation when `anim`. Out of line: `write_expr` recurses once per
    /// nesting level, so its arms stay small.
    #[inline(never)]
    fn asset_member(&self, a: crate::ast::AssetId, i: usize, anim: bool) -> String {
        let names = self
            .program
            .assets
            .get(a.index())
            .map(|d| if anim { &d.anims } else { &d.members });
        let member = names.map_or_else(|| format!("?{i}"), |n| super::nth(n, i, |m| m));
        format!("{}.{member}", self.asset(a.index()))
    }

    /// `r.alive` or `r?.alive`. Out of line, as `asset_member` is.
    #[inline(never)]
    fn alive(&self, e: &Expr) -> String {
        match &e.kind {
            ExprKind::Alive(r) => format!("{}.alive", self.write_expr(r)),
            ExprKind::OptAlive(r) => format!("{}?.alive", self.write_expr(r)),
            _ => String::new(),
        }
    }

    pub(super) fn write_expr(&self, e: &Expr) -> String {
        match &e.kind {
            ExprKind::Const(v) => constant(*v),
            ExprKind::Text(s) => format!("\"{s}\""),
            ExprKind::Template(parts) => {
                let body: String = parts
                    .iter()
                    .map(|part| match part {
                        TemplatePart::Text(s) => s.to_string(),
                        TemplatePart::Hole {
                            value,
                            format: None,
                        } => format!("{{{}}}", self.write_expr(value)),
                        TemplatePart::Hole {
                            value,
                            format: Some(f),
                        } => format!("{{{}:{f}}}", self.write_expr(value)),
                    })
                    .collect();
                format!("f\"{body}\"")
            }
            ExprKind::Error => "<error>".into(),
            ExprKind::None => "none".into(),
            ExprKind::Name(n) => self.name(n),
            ExprKind::Member(m) => format!("{}.{}", self.ty(&e.ty), self.member(&e.ty, *m)),
            ExprKind::Row(t, r) => {
                let table = self.program.tables.get(t.index());
                let row = table
                    .and_then(|d| d.rows.get(r.index()))
                    .and_then(|row| row.name.clone())
                    .unwrap_or_else(|| format!("?{}", r.0));
                format!("{}.{row}", self.name(&crate::ast::Name::Table(*t)))
            }
            ExprKind::Frame {
                sprite: a,
                frame: i,
            }
            | ExprKind::TileKind { set: a, kind: i } => {
                self.asset_member(*a, usize::from(*i), false)
            }
            ExprKind::Anim { sprite, anim } => self.asset_member(*sprite, anim.index(), true),
            ExprKind::Frames(a) => format!("{}.frames", self.asset(a.index())),
            ExprKind::Field { base, field } => {
                format!("{}.{}", self.write_expr(base), self.field(&base.ty, *field))
            }
            ExprKind::OptField { base, field } => {
                format!(
                    "{}?.{}",
                    self.write_expr(base),
                    self.field(&base.ty, *field)
                )
            }
            ExprKind::Alive(_) | ExprKind::OptAlive(_) => self.alive(e),
            ExprKind::Index { base, index } => {
                format!("{}[{}]", self.write_expr(base), self.write_expr(index))
            }
            ExprKind::Coalesce { value, default } => {
                format!(
                    "({} ?? {})",
                    self.write_expr(value),
                    self.write_expr(default)
                )
            }
            ExprKind::Button { set, button: b } => {
                let set = match set {
                    ButtonSet::Held => "held",
                    ButtonSet::Pressed => "pressed",
                    ButtonSet::Released => "released",
                };
                format!("{set}.{}", button(*b))
            }
            ExprKind::SceneMap(s) => {
                let scene = super::nth(&self.program.scenes, s.index(), |d| &d.name);
                format!("{scene}.map")
            }
            ExprKind::Unary { op, operand } => {
                let inner = self.write_expr(operand);
                match op {
                    UnaryOp::Neg => format!("(-{inner} : {})", self.ty(&e.ty)),
                    UnaryOp::BitNot => format!("(~{inner} : {})", self.ty(&e.ty)),
                    UnaryOp::Not => format!("(!{inner})"),
                }
            }
            ExprKind::Binary { .. } => self.binary(e),
            ExprKind::Convert { conversion, value } => format!(
                "{}<{}>({})",
                conversion_word(*conversion),
                self.ty(&e.ty),
                self.write_expr(value)
            ),
            ExprKind::If {
                cond,
                then,
                otherwise,
            } => format!(
                "(if {} then {} else {})",
                self.write_expr(cond),
                self.write_expr(then),
                self.write_expr(otherwise)
            ),
            ExprKind::Call(call) => self.call(call),
            ExprKind::ChainCall(call) => format!("chain {}", self.call(call)),
            ExprKind::Record { record, fields } => {
                let ty = crate::ast::Type::Record(*record);
                let parts = fields.iter().enumerate().map(|(i, f)| {
                    let name = self.field(&ty, crate::ast::FieldIx(i as u32));
                    format!("{name}: {}", self.write_expr(f))
                });
                format!("{} {{ {} }}", self.ty(&ty), list(parts))
            }
            ExprKind::Variant { variant, payload } => {
                let (name, fields) = self.variant(&e.ty, *variant);
                let head = format!("{}.{name}", self.ty(&e.ty));
                if payload.is_empty() {
                    return head;
                }
                let parts = payload.iter().enumerate().map(|(i, v)| {
                    let field = fields.get(i).cloned().unwrap_or_else(|| format!("?{i}"));
                    format!("{field}: {}", self.write_expr(v))
                });
                format!("{head}({})", list(parts))
            }
            ExprKind::Vector { x, y } => {
                format!(
                    "{}({}, {})",
                    self.ty(&e.ty),
                    self.write_expr(x),
                    self.write_expr(y)
                )
            }
            ExprKind::Array(items) => {
                format!("[{}]", list(items.iter().map(|i| self.write_expr(i))))
            }
            ExprKind::ArrayRule {
                binder,
                from,
                to,
                element,
            } => format!(
                "[for {} in {}..{}: {}]",
                self.local(*binder),
                self.write_expr(from),
                self.write_expr(to),
                self.write_expr(element)
            ),
            ExprKind::Is { value, variant } => {
                let (name, _) = self.variant(&value.ty, *variant);
                format!("({} is .{name})", self.write_expr(value))
            }
            ExprKind::Spawn(spawn) => self.spawn(spawn),
            ExprKind::Await(wait) => format!("await {}", self.wait(wait)),
            ExprKind::Default(of) => format!("default({})", self.default_of(*of)),
        }
    }

    /// A binary node, `(lhs op rhs : operands)`. Its left chain (`x + x +
    /// …`, as deep as the parser accepts: review rv50 S2) is walked in a
    /// loop, not by recursion, so only right operands recurse.
    #[inline(never)]
    fn binary(&self, e: &Expr) -> String {
        let mut chain = Vec::new();
        let mut node = e;
        while let ExprKind::Binary { lhs, .. } = &node.kind {
            chain.push(node);
            node = lhs;
        }
        let mut out = self.write_expr(node);
        for n in chain.into_iter().rev() {
            if let ExprKind::Binary {
                op, operands, rhs, ..
            } = &n.kind
            {
                out = format!(
                    "({out} {} {} : {})",
                    op.symbol(),
                    self.write_expr(rhs),
                    self.operands(operands)
                );
            }
        }
        out
    }

    fn operands(&self, o: &Operands) -> String {
        let vector = |v: &Vector| match v {
            Vector::V2 => "v2",
            Vector::Vel2 => "vel2",
        };
        match o {
            Operands::Scalar(s) => s.name().into(),
            Operands::Vector(v) => vector(v).into(),
            Operands::VectorScalar(v, s) => format!("{} by {s}", vector(v)),
            Operands::Shift { value, count } => format!("{value} by {count}"),
            Operands::Compare { lhs, rhs } => format!("{lhs} with {rhs}"),
            Operands::Equality(t) => self.ty(t),
        }
    }

    pub(super) fn call(&self, call: &Call) -> String {
        let p = self.program;
        let callable =
            |c: &crate::ast::CallableId| super::nth(&p.callables, c.index(), |d| &d.name);
        let head = match &call.callee {
            Callee::Fn(c) => format!("fn {}", callable(c)),
            Callee::Proc(c) => format!("proc {}", callable(c)),
            Callee::Task(c) => format!("task {}", callable(c)),
            Callee::Builtin(crate::ast::Builtin::Rand(Some(r))) => self.stream_method(*r, "rand"),
            Callee::Builtin(crate::ast::Builtin::Reseed(r)) => self.stream_method(*r, "reseed"),
            Callee::Builtin(b) => b.word().into(),
            Callee::Ring(op) => format!("ring.{}", op.word()),
        };
        // `clear`'s layer, its operand, prints as its first argument.
        let layer = match call.callee {
            Callee::Builtin(crate::ast::Builtin::Clear(l)) => {
                Some(super::words::layer(l).to_owned())
            }
            _ => None,
        };
        let args = call.args.iter().map(|a| match a {
            Arg::Value(e) => self.write_expr(e),
            Arg::Inout(place) => format!("&{}", self.write_place(place)),
        });
        format!("{head}({})", list(layer.into_iter().chain(args)))
    }

    /// `bag.rand` or `bag.reseed`, a named stream's method `m`. Out of
    /// line: `call` is on the printer's recursion (project/gotchas.md,
    /// 2026-11-12).
    #[inline(never)]
    fn stream_method(&self, r: crate::ast::RngId, m: &str) -> String {
        format!(
            "{}.{m}",
            super::nth(&self.program.rngs, r.index(), |d| &d.name)
        )
    }

    pub(super) fn spawn(&self, spawn: &Spawn) -> String {
        let kind = match spawn.kind {
            Spawned::Kind(k) => Type::Kind(k),
            Spawned::Protocol(p) => Type::Protocol(p),
        };
        let mut out = format!("spawn {}", self.ty(&kind));
        if !spawn.args.is_empty() {
            let args = spawn.args.iter().map(|a| {
                format!(
                    "{}: {}",
                    self.field(&kind, a.field),
                    self.write_expr(&a.value)
                )
            });
            out.push_str(&format!("({})", list(args)));
        }
        match spawn.into {
            SpawnTarget::Single => {}
            SpawnTarget::Pool(pool) => {
                let name = super::nth(&self.program.pools, pool.index(), |d| &d.name);
                out.push_str(&format!(" in {name}"));
            }
            SpawnTarget::Param(ix) => {
                out.push_str(&format!(" in {}", self.name(&Name::Param(ix))));
            }
        }
        out
    }

    pub(super) fn speed(&self, speed: &Speed) -> String {
        match speed {
            Speed::Max => "speed max".into(),
            Speed::Frames(e) => format!("speed {}", self.write_expr(e)),
        }
    }

    pub(super) fn wait(&self, wait: &Wait) -> String {
        match wait {
            Wait::Task(call) => self.call(call),
            Wait::Say { text, speed } => {
                let mut out = format!("say {}", self.write_expr(text));
                if let Some(s) = speed {
                    out.push_str(&format!(" {}", self.speed(s)));
                }
                out
            }
            Wait::Fade { direction, frames } => {
                let dir = match direction {
                    FadeDirection::In => "in",
                    FadeDirection::Out => "out",
                };
                format!("fade {dir} {}", self.write_expr(frames))
            }
            Wait::Menu(menu) => {
                let mut out = match &menu.source {
                    MenuSource::Items(items) => {
                        format!("menu [{}]", list(items.iter().map(|i| self.write_expr(i))))
                    }
                    MenuSource::Targets(e) => format!("menu targets {}", self.write_expr(e)),
                };
                for option in &menu.options {
                    out.push(' ');
                    out.push_str(&self.menu_option(option));
                }
                out
            }
            Wait::Dialog { text, choice } => {
                let mut out = format!("dialog {}", self.write_expr(text));
                if let Some(c) = choice {
                    out.push_str(&format!(" choice {}", self.write_expr(c)));
                }
                out
            }
        }
    }

    fn menu_option(&self, option: &MenuOption) -> String {
        match option {
            MenuOption::At { x, y } => {
                format!("at ({}, {})", self.write_expr(x), self.write_expr(y))
            }
            MenuOption::Wrap => "wrap".into(),
            MenuOption::Axis(Axis::Horizontal) => "axis horizontal".into(),
            MenuOption::Axis(Axis::Vertical) => "axis vertical".into(),
            MenuOption::Disabled(items) => {
                format!(
                    "disabled [{}]",
                    list(items.iter().map(|i| self.write_expr(i)))
                )
            }
            MenuOption::Cursor(a) => format!("cursor {}", self.asset(a.index())),
            MenuOption::Start(e) => format!("start {}", self.write_expr(e)),
        }
    }

    fn default_of(&self, of: DefaultOf) -> String {
        let p = self.program;
        match of {
            DefaultOf::Param(c, ix) => match p.callables.get(c.index()) {
                Some(d) => format!(
                    "{}.{}",
                    d.name,
                    super::nth(&d.params, ix.index(), |q| &q.name)
                ),
                None => format!("?{}.?{}", c.0, ix.0),
            },
            DefaultOf::Field(r, ix) => {
                let ty = Type::Record(r);
                format!("{}.{}", self.ty(&ty), self.field(&ty, ix))
            }
            DefaultOf::Payload(u, v, ix) => {
                let ty = Type::Union(u);
                let (variant, fields) = self.variant(&ty, v);
                let field = fields
                    .get(ix.index())
                    .cloned()
                    .unwrap_or_else(|| format!("?{}", ix.0));
                format!("{}.{variant}.{field}", self.ty(&ty))
            }
        }
    }

    pub(super) fn write_place(&self, place: &Place) -> String {
        let mut out = match &place.base {
            PlaceBase::Name(n) => self.name(n),
            PlaceBase::ActorField { actor, field } => {
                format!(
                    "{}.{}",
                    self.write_expr(actor),
                    self.field(&actor.ty, *field)
                )
            }
        };
        for s in &place.segs {
            match s {
                PlaceSeg::Field { base_ty, field } => {
                    out.push('.');
                    out.push_str(&self.field(base_ty, *field));
                }
                PlaceSeg::Index { index, .. } => {
                    out.push('[');
                    out.push_str(&self.write_expr(index));
                    out.push(']');
                }
            }
        }
        out
    }

    pub(super) fn write_pattern(&self, pattern: &Pattern) -> String {
        match &pattern.kind {
            PatternKind::Wild => "_".into(),
            PatternKind::Bind(b) => self.local(b.slot),
            PatternKind::Const(v) => constant(*v),
            PatternKind::Text(s) => format!("\"{s}\""),
            PatternKind::Member(m) => format!(".{}", self.member(&pattern.ty, *m)),
            PatternKind::Row(t, r) => {
                let row = self
                    .program
                    .tables
                    .get(t.index())
                    .and_then(|d| d.rows.get(r.index()))
                    .and_then(|row| row.name.clone())
                    .unwrap_or_else(|| format!("?{}", r.0));
                format!(".{row}")
            }
            PatternKind::Variant { variant, fields } => {
                let (name, _) = self.variant(&pattern.ty, *variant);
                if fields.is_empty() {
                    format!(".{name}")
                } else {
                    let subs = fields.iter().map(|f| self.write_pattern(f));
                    format!(".{name}({})", list(subs))
                }
            }
            PatternKind::None => "none".into(),
            PatternKind::Tuple(items) => {
                format!("({})", list(items.iter().map(|i| self.write_pattern(i))))
            }
        }
    }
}
