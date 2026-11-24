//! What a test needs of the ROM it runs on beside the interpreter (07 ▸
//! `ldh test`, `--on rom`): its inputs, its writes as pokes, and its
//! conditions judged on the compared state, which the layout map names,
//! or on what the ROM side observes beside it (observe.rs: `shown`,
//! `played`, a map cell, `screen`, and `lag` or `tear` compared with a
//! value in a plain `expect`). A `fn` a condition calls is read through:
//! its body's reads are the condition's. A test that reads or does
//! anything else is refused by name before it runs, never judged on the
//! interpreter's state alone: a read of what the layout does not place (an
//! untraced var, an element of an array it places none of, below a field
//! or not, a ring), a write of a value the record does not carry (a
//! reference, an array whose elements it does not place), `scroll_x_at` and
//! `scroll_y_at`, a measurement anywhere else (a wait cannot be decided by
//! a value the ROM reads a tick late), a `screen` mask the ROM side does
//! not know, `sav`, a sprite's `pending` or a part the layout does not
//! place, a canvas's `ink_at`, `extent` or `pending` where the layout
//! places no such canvas (it places each in `$canvases`, whose checksum
//! and dirty count the record compares), a call of game code (07: those
//! run on the interpreter only), and a draw from a random stream. `power_cycle` runs on both
//! (Companion::power_cycle).

use ldh_check::Checked;
use ldh_ir::ast::{
    Arg, Builtin, BuiltinValue, Callee, CanvasOp, Clause, Expr, ExprKind, ForSource, Mask,
    Mutability, Name, Place, PlaceBase, PlaceSeg, Program, Stmt, StmtKind, TemplatePart, TestDecl,
    TestStmt, Type,
};
use ldh_ir::{Layout, LayoutItem};

use crate::harness_show::reads_rom_only;

mod chains;
use crate::observe::measure_form;
use crate::test_run::{Located, locate};
use chains::{below, holds_array};

/// The first statement of `test` the ROM side cannot run, and why; None
/// when the whole test runs there.
pub fn rom_refusal(
    checked: &Checked<'_>,
    test: &TestDecl,
    layout: &Layout,
) -> Option<(Located, String)> {
    let p = checked.runnable()?;
    let r = Reads {
        p,
        paths: layout
            .items
            .iter()
            .filter_map(|i| match i {
                LayoutItem::Field { path, .. } => Some(path.as_str()),
                _ => None,
            })
            .collect(),
        canvases: layout
            .items
            .iter()
            .filter_map(|i| match i {
                LayoutItem::Canvases(m) => Some(m.iter().map(|(name, _)| name)),
                _ => None,
            })
            .flatten()
            .collect(),
        entered: std::cell::RefCell::new(Vec::new()),
    };
    test.body
        .block
        .iter()
        .find_map(|s| r.stmt(s).map(|why| (locate(checked, &s.origin), why)))
}

struct Reads<'p> {
    p: &'p Program,
    paths: Vec<&'p str>,
    /// The canvases the layout places (`$canvases`): the record's
    /// `canvases.<name>.sum` and `.dirty` stand for what a condition reads
    /// of one.
    canvases: Vec<&'p str>,
    /// The `fn`s whose bodies were walked (a recursive one is walked once).
    entered: std::cell::RefCell<Vec<ldh_ir::ast::CallableId>>,
}

/// A refusal's reason.
type Why = Option<String>;

impl Reads<'_> {
    /// Whether the layout names `path`, or a field or an element under it.
    fn placed(&self, path: &str) -> bool {
        self.paths
            .iter()
            .any(|p| p.strip_prefix(path).is_some_and(below))
    }

    /// Whether the layout names `suffix` (or a field or an element under
    /// it) of any actor of kind `kind`.
    fn actor_placed(&self, kind: &str, suffix: &str) -> bool {
        self.placed_like(&format!("actors.{kind}[*].{suffix}"))
    }

    /// A `fn` a condition calls: its body's reads are the condition's (a
    /// `fn` writes nothing but its locals).
    fn fn_reads(&self, id: ldh_ir::ast::CallableId) -> Why {
        if self.entered.borrow().contains(&id) {
            return None;
        }
        self.entered.borrow_mut().push(id);
        self.block(&self.p.callables[id.index()].body.block)
    }

    fn block(&self, b: &[Stmt]) -> Why {
        b.iter().find_map(|s| self.stmt(s))
    }

    fn stmt(&self, s: &Stmt) -> Why {
        match &s.kind {
            StmtKind::Test(t) => self.test_stmt(t),
            StmtKind::Let { value, .. } => self.expr(value),
            StmtKind::Destructure { bindings } => bindings.iter().find_map(|(_, v)| self.expr(v)),
            StmtKind::Assign { place, value } => self.place(place).or_else(|| self.expr(value)),
            StmtKind::If {
                clauses,
                then,
                otherwise,
            } => clauses
                .iter()
                .find_map(|c| self.clause(c))
                .or_else(|| self.block(then))
                .or_else(|| otherwise.as_deref().and_then(|b| self.block(b))),
            StmtKind::While { cond, max, body } => self
                .expr(cond)
                .or_else(|| max.as_ref().and_then(|m| self.expr(m)))
                .or_else(|| self.block(body)),
            StmtKind::Repeat { count, body } => self.expr(count).or_else(|| self.block(body)),
            StmtKind::For { source, body } => self.source(source).or_else(|| self.block(body)),
            StmtKind::Break | StmtKind::Continue => None,
            // A `fn`'s body, walked for its reads (▸ fn_reads).
            StmtKind::Return(v) => v.as_ref().and_then(|e| self.expr(e)),
            StmtKind::Call(c) => Some(format!(
                "it calls {}, game code, which runs on the interpreter only",
                self.callee(c.callee)
            )),
            _ => Some("a statement only the interpreter runs".into()),
        }
    }

    fn test_stmt(&self, t: &TestStmt) -> Why {
        match t {
            TestStmt::Set { place, value } => self.place(place).or_else(|| self.expr(value)),
            TestStmt::Press(_) | TestStmt::Release(_) | TestStmt::Seed(_) => None,
            TestStmt::HoldFor { frames, .. } | TestStmt::Tick(frames) => self.expr(frames),
            TestStmt::HoldUntil { cond, within, .. } => self
                .expr(within)
                .or_else(|| in_wait(cond))
                .or_else(|| self.expr(cond)),
            TestStmt::Expect(cond) if reads_rom_only(cond) => match measure_form(cond) {
                Some((_, _, other, _)) => self.expr(other),
                None => Some(
                    "a condition on the ROM's measurements other than a comparison of `lag` or \
                     `tear` with a value, which is all the ROM side judges"
                        .into(),
                ),
            },
            TestStmt::Expect(cond) => self.expr(cond),
            TestStmt::ExpectWithin { frames, cond } => self
                .expr(frames)
                .or_else(|| in_wait(cond))
                .or_else(|| self.expr(cond)),
            TestStmt::Screen { masks, .. } => masks.iter().find_map(|m| match m {
                Mask::Hud => None,
                Mask::Named(n) if n == "sprites" => None,
                Mask::Named(n) => Some(format!(
                    "`screen` masking {n}, which the ROM side does not know"
                )),
            }),
            // The ROM side loads the file into its save RAM
            // (Companion::load_battery) and power-cycles the machine,
            // keeping its battery's RAM (Companion::power_cycle).
            TestStmt::Sav(_) | TestStmt::PowerCycle => None,
        }
    }

    fn clause(&self, c: &Clause) -> Why {
        match c {
            Clause::Test(e) | Clause::Let { value: e, .. } => self.expr(e),
        }
    }

    fn source(&self, s: &ForSource) -> Why {
        match s {
            ForSource::Range { from, to, .. } => self.expr(from).or_else(|| self.expr(to)),
            ForSource::Elements { source, .. } => self.expr(source),
            ForSource::Pool { pool, .. } => self.expr(pool),
            ForSource::Protocol { .. } | ForSource::Table { .. } => None,
        }
    }

    /// A written place outside the test's own locals must be one the
    /// record carries, so the write shows as a change the run can poke (or
    /// refuse, a path the layout leaves out): an element, or a value
    /// holding an array, whose elements the layout does not place (a
    /// ring's never), a value the record has no form for (a reference, a
    /// map, a text) or a register or sprite part is refused,
    /// since the write would reach the ROM as no poke at all. A test calls
    /// no `proc` (▸ stmt) and a `fn` writes only its locals, so every
    /// write a test makes is a place here.
    fn place(&self, pl: &Place) -> Why {
        if let PlaceBase::Name(Name::Register(_) | Name::Part { .. }) = &pl.base {
            let what = self.written(&pl.base).unwrap_or_default();
            return Some(format!("it writes {what}, which the trace does not carry"));
        }
        if let Some(what) = self.written(&pl.base) {
            // An element, or a value holding an array, reaches the ROM as
            // pokes only where the layout places the elements (question
            // 925 (a)).
            let element = pl.segs.iter().any(|s| matches!(s, PlaceSeg::Index { .. }));
            let pattern = self.place_pattern(pl);
            if element && !pattern.as_deref().is_some_and(|p| self.placed_like(p)) {
                return Some(format!(
                    "it writes an element of {what}, which the layout does not place"
                ));
            }
            if holds_array(self.p, &pl.ty)
                && !pattern
                    .as_deref()
                    .is_some_and(|p| self.element_placed_like(p))
            {
                return Some(format!(
                    "it writes {what}, an array the layout does not place"
                ));
            }
            if !carried(self.p, &pl.ty) {
                return Some(format!(
                    "it writes {what}, a value the trace does not carry"
                ));
            }
        }
        if let PlaceBase::ActorField { actor, .. } = &pl.base
            && let Some(why) = self.expr(actor)
        {
            return Some(why);
        }
        pl.segs.iter().find_map(|s| match s {
            PlaceSeg::Index { index, .. } => self.expr(index),
            PlaceSeg::Field { .. } => None,
        })
    }

    /// What a write to `base` writes, as a refusal names it; None for the
    /// test's own locals, which never reach the ROM.
    fn written(&self, base: &PlaceBase) -> Option<String> {
        Some(match base {
            PlaceBase::Name(Name::Local(_) | Name::Param(_)) => return None,
            PlaceBase::Name(Name::Global(g)) => format!("var {}", self.p.globals[g.index()].name),
            PlaceBase::Name(Name::SceneField(s, f)) => {
                let scene = &self.p.scenes[s.index()];
                format!("{}.{}", scene.name, scene.fields[f.index()].name)
            }
            PlaceBase::Name(Name::Builtin(BuiltinValue::Camera)) => "`camera`".into(),
            PlaceBase::Name(Name::Register(_)) => "a hardware register".into(),
            PlaceBase::Name(Name::Part { .. }) => "a sprite's part".into(),
            PlaceBase::Name(_) => "a place".into(),
            PlaceBase::ActorField { actor, field } => {
                let ty = match &actor.ty {
                    Type::Optional(t) => &**t,
                    t => t,
                };
                match ty {
                    Type::Kind(k) => {
                        let kind = &self.p.kinds[k.index()];
                        match kind.fields.get(field.index()) {
                            Some(f) => format!("{}'s {}", kind.name, f.decl.name),
                            None => format!("a field of {}", kind.name),
                        }
                    }
                    _ => "an actor's field".into(),
                }
            }
        })
    }

    fn callee(&self, c: Callee) -> String {
        match c {
            Callee::Fn(id) | Callee::Proc(id) | Callee::Task(id) => {
                format!("`{}`", self.p.callables[id.index()].name)
            }
            Callee::Builtin(b) => format!("`{}`", builtin_word(b)),
            _ => "a built-in".into(),
        }
    }

    fn exprs<'e>(&self, es: impl IntoIterator<Item = &'e Expr>) -> Why {
        es.into_iter().find_map(|e| self.expr(e))
    }

    fn expr(&self, e: &Expr) -> Why {
        match &e.kind {
            ExprKind::Name(n) => self.name(n),
            ExprKind::Field { base, .. } | ExprKind::OptField { base, .. } => {
                self.element_read(e).unwrap_or_else(|| self.field(e, base))
            }
            ExprKind::Index { base, index } => self
                .element_read(e)
                .unwrap_or_else(|| self.index(base).or_else(|| self.expr(index))),
            ExprKind::Call(c) | ExprKind::ChainCall(c) => self.call(c),
            ExprKind::Spawn(_) | ExprKind::Await(_) => {
                Some("a spawn or an `await` in a test".into())
            }
            ExprKind::Unary { operand: x, .. }
            | ExprKind::Convert { value: x, .. }
            | ExprKind::Alive(x)
            | ExprKind::OptAlive(x)
            | ExprKind::Is { value: x, .. } => self.expr(x),
            ExprKind::Binary { lhs, rhs, .. } => self.expr(lhs).or_else(|| self.expr(rhs)),
            ExprKind::Coalesce {
                value: a,
                default: b,
            }
            | ExprKind::Vector { x: a, y: b } => self.expr(a).or_else(|| self.expr(b)),
            ExprKind::If {
                cond,
                then,
                otherwise,
            } => self.exprs([&**cond, &**then, &**otherwise]),
            ExprKind::Record { fields: xs, .. }
            | ExprKind::Variant { payload: xs, .. }
            | ExprKind::Array(xs) => self.exprs(xs),
            ExprKind::ArrayRule {
                from, to, element, ..
            } => self.exprs([&**from, &**to, &**element]),
            ExprKind::Template(parts) => parts.iter().find_map(|p| match p {
                TemplatePart::Hole { value, .. } => self.expr(value),
                TemplatePart::Text(_) => None,
            }),
            _ => None,
        }
    }

    fn name(&self, n: &Name) -> Why {
        match n {
            Name::Global(g) => {
                let d = &self.p.globals[g.index()];
                let path = format!("vars.{}", d.name);
                (d.mutability == Mutability::Var && !self.placed(&path))
                    .then(|| format!("it reads var {}, which the layout does not place", d.name))
            }
            Name::SceneField(s, f) => {
                let name = &self.p.scenes[s.index()].fields[f.index()].name;
                let path = format!("scene_fields.{name}");
                (!self.placed(&path)).then(|| {
                    format!(
                        "it reads {}.{name}, which the layout does not place",
                        self.p.scenes[s.index()].name
                    )
                })
            }
            Name::Builtin(BuiltinValue::Camera) => (!self.placed("camera"))
                .then(|| "it reads `camera`, which the layout does not place".into()),
            Name::Builtin(b @ (BuiltinValue::Lag | BuiltinValue::Tear)) => Some(format!(
                "it reads `{}` outside an `expect`, where the ROM side does not read its \
                 measurements",
                measure_word(*b)
            )),
            Name::Builtin(BuiltinValue::Ticks | BuiltinValue::It | BuiltinValue::Map) => None,
            Name::Builtin(_) => Some("it reads a built-in value the layout does not place".into()),
            Name::Register(_) => {
                Some("it reads a hardware register, which the layout does not place".into())
            }
            Name::Part { sprite, part } => {
                let a = &self.p.assets[sprite.index()];
                let part = &a.parts[usize::from(*part)].name;
                (!self.placed(&part_path(&a.name, part))).then(|| {
                    format!(
                        "it reads {}.{part}, a sprite's part the layout does not place",
                        a.name
                    )
                })
            }
            Name::Pending(sprite) => Some(format!(
                "it reads {}.pending, which the layout does not place",
                self.p.assets[sprite.index()].name
            )),
            _ => None,
        }
    }

    /// A chain of fields read from an actor: the layout must name it for
    /// the actor's kind; any other chain is read through its root.
    fn field(&self, e: &Expr, base: &Expr) -> Why {
        match self.actor_chain(e) {
            Some((kind, suffix, root)) => {
                if !self.actor_placed(kind, &suffix) {
                    return Some(format!(
                        "it reads {kind}'s {suffix}, which the layout does not place"
                    ));
                }
                self.expr(root)
            }
            None => self.expr(base),
        }
    }

    /// `e`, a field chain, as its actor kind's name, the fields' path
    /// below the actor (`pos.x`) and the chain's root expression.
    fn actor_chain<'e>(&self, e: &'e Expr) -> Option<(&str, String, &'e Expr)> {
        let mut names = Vec::new();
        let mut at = e;
        loop {
            let (ExprKind::Field { base, field } | ExprKind::OptField { base, field }) = &at.kind
            else {
                return None;
            };
            let ix = field.index();
            let ty = match &base.ty {
                Type::Optional(t) => &**t,
                t => t,
            };
            match ty {
                Type::Kind(k) => {
                    let kind = &self.p.kinds[k.index()];
                    names.push(kind.fields.get(ix)?.decl.name.as_str());
                    names.reverse();
                    return Some((kind.name.as_str(), names.join("."), base));
                }
                Type::Record(r) => {
                    names.push(self.p.records[r.index()].fields.get(ix)?.name.as_str())
                }
                Type::V2 | Type::Vel2 => names.push(if ix == 0 { "x" } else { "y" }),
                _ => return None,
            }
            at = base;
        }
    }

    /// An element read that is no [`Chain`] (▸ element_read judges a
    /// var's, a scene field's and an actor's): a pool's actor or a
    /// constant's element is compared state or no state.
    fn index(&self, base: &Expr) -> Why {
        match &base.kind {
            ExprKind::Name(Name::Global(g)) => {
                let d = &self.p.globals[g.index()];
                (d.mutability == Mutability::Var).then(|| {
                    format!(
                        "it reads an element of var {}, which the trace does not carry",
                        d.name
                    )
                })
            }
            _ => self.expr(base),
        }
    }

    /// A read of a canvas's pixels or dirty tiles (`ink_at`, `extent`,
    /// `pending`): the record carries a checksum of the buffer and the
    /// count of dirty tiles for each canvas the layout places, so the read
    /// is judged on the ROM where it does; a canvas held in a variable
    /// could be any, so it needs the layout to place one at least.
    fn canvas_read(&self, op: CanvasOp, c: &ldh_ir::ast::Call) -> Why {
        let Some(Arg::Value(handle)) = c.args.first() else {
            return None;
        };
        let (what, placed) = match &handle.kind {
            ExprKind::Name(Name::Asset(id)) => {
                let name = self.p.assets[id.index()].name.as_str();
                (format!("canvas {name}"), self.canvases.contains(&name))
            }
            _ => (
                "a canvas through a handle".to_owned(),
                !self.canvases.is_empty(),
            ),
        };
        (!placed).then(|| {
            format!(
                "it reads `{}` of {what}, which the layout does not place",
                op.word()
            )
        })
    }

    fn call(&self, c: &ldh_ir::ast::Call) -> Why {
        let args = || {
            c.args.iter().find_map(|a| match a {
                Arg::Value(x) => self.expr(x),
                Arg::Inout(p) => self.place(p),
            })
        };
        match c.callee {
            Callee::Builtin(b) => match b {
                Builtin::ScrollXAt | Builtin::ScrollYAt => Some(format!(
                    "it reads `{}`, which the ROM side does not observe yet",
                    builtin_word(b)
                )),
                Builtin::Rand(_)
                | Builtin::Center
                | Builtin::Settile
                | Builtin::ClearEdits
                | Builtin::Repaint
                | Builtin::Blit
                | Builtin::Clear(_)
                | Builtin::Save
                | Builtin::Restore
                | Builtin::HasSave => Some(format!(
                    "it calls `{}`, which runs on the interpreter only",
                    builtin_word(b)
                )),
                Builtin::Canvas(op @ (CanvasOp::InkAt | CanvasOp::Extent | CanvasOp::Pending)) => {
                    self.canvas_read(op, c).or_else(args)
                }
                _ => args(),
            },
            Callee::Fn(id) => self.fn_reads(id).or_else(|| {
                c.args.iter().find_map(|a| match a {
                    Arg::Value(x) => self.expr(x),
                    Arg::Inout(p) => self.place(p),
                })
            }),
            Callee::Ring(_) => Some("it reads a ring, which the trace does not carry".into()),
            other => Some(format!(
                "it calls {}, whose reads ldh does not check against the layout yet",
                self.callee(other)
            )),
        }
    }
}

/// Whether the record carries every part of a value of type `t`, as
/// trace.rs ▸ flatten writes it: a scalar (an enum, a `Dir`, an index, an
/// actor's `anim`), a vector, and a record, union or array of those (an
/// array's elements only where the layout places them, which
/// [`Reads::place`] asks first); never a ring, a reference, an asset or a
/// text.
fn carried(p: &Program, t: &Type) -> bool {
    // A worklist, so a type nested deep costs heap, not stack; a type that
    // holds itself the checker refuses, and `seen` stops it here too.
    let mut todo = vec![t];
    let mut seen = Vec::new();
    while let Some(t) = todo.pop() {
        if crate::forms::scalar(t).is_some() {
            continue;
        }
        match t {
            Type::V2 | Type::Vel2 => {}
            Type::Optional(inner) if matches!(**inner, Type::Anim(_)) => {}
            Type::Array(elem, _) => todo.push(elem),
            Type::Record(r) => {
                if !seen.contains(&t) {
                    seen.push(t);
                    todo.extend(p.records[r.index()].fields.iter().map(|f| &f.ty));
                }
            }
            Type::Union(u) => {
                if !seen.contains(&t) {
                    seen.push(t);
                    let variants = &p.unions[u.index()].variants;
                    todo.extend(variants.iter().flat_map(|v| v.fields.iter().map(|f| &f.ty)));
                }
            }
            _ => return false,
        }
    }
    true
}

/// A sprite part's path in the record: its look's variant (06 ▸ Trace
/// format ▸ Streaming in the trace).
pub(crate) fn part_path(sprite: &str, part: &str) -> String {
    format!("stream.sprites.{sprite}.variants.{part}")
}

/// A measurement's name as a test writes it.
fn measure_word(b: BuiltinValue) -> &'static str {
    if b == BuiltinValue::Lag {
        "lag"
    } else {
        "tear"
    }
}

/// A wait on the ROM's measurements, which it reads a tick late
/// (observe.rs), so cannot decide a wait by: refused, naming the first.
fn in_wait(cond: &Expr) -> Why {
    reads_rom_only(cond).then(|| {
        let which = first_measure(cond).map_or("lag` or `tear", measure_word);
        format!("`{which}` in a wait, which the ROM side reads a tick late")
    })
}

/// The first measurement `e` reads through its operators.
fn first_measure(e: &Expr) -> Option<BuiltinValue> {
    match &e.kind {
        ExprKind::Name(Name::Builtin(b @ (BuiltinValue::Lag | BuiltinValue::Tear))) => Some(*b),
        ExprKind::Binary { lhs, rhs, .. } => first_measure(lhs).or_else(|| first_measure(rhs)),
        ExprKind::Unary { operand, .. } => first_measure(operand),
        _ => None,
    }
}

/// A built-in's name as a test writes it.
fn builtin_word(b: Builtin) -> &'static str {
    match b {
        Builtin::Shown => "shown",
        Builtin::Played => "played",
        Builtin::ScrollXAt => "scroll_x_at",
        Builtin::ScrollYAt => "scroll_y_at",
        Builtin::TileAt => "tile_at",
        Builtin::PropsAt => "props_at",
        Builtin::Rand(_) => "rand",
        Builtin::Center => "center",
        Builtin::Settile => "settile",
        Builtin::ClearEdits => "clear_edits",
        Builtin::Repaint => "repaint",
        Builtin::Blit => "blit",
        Builtin::Clear(_) => "clear",
        Builtin::Save => "save",
        Builtin::Restore => "restore",
        Builtin::HasSave => "has_save",
        _ => "a built-in",
    }
}
