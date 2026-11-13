//! The effectful forms and the statements no sugar row touches (design part
//! 12 ▸ Positions): a spawn (each written argument `Exactly` its field's
//! type, the defaults the executor's, 04:36), an `await` of a task call or
//! of `say`, `fade`, `menu` or `dialog`, `emit` (each value `Exactly` its
//! payload type), and the presentation statements and a test's statements,
//! read through their CST node, each operand named by the word before it.

use ldh_ir::ast::{
    Axis, Expr as Typed, FadeDirection, Menu, MenuOption, MenuSource, Spawn as IrSpawn,
    SpawnArg as IrSpawnArg, Speed, StmtKind as SK, Type, Wait as IrWait,
};

use super::super::stmt::Block;
use super::super::tree::{Arg, Expr, ExprKind, Ident, Spawn, Wait};
use super::stmts::parser;
use super::{Elab, Reported, Site, Val, Want};

impl<'a> Elab<'a, '_> {
    /// A spawn read as a value: `K?`, none when the pool is full; `K` in a
    /// `recycle` pool, whose spawn cannot fail (04 §3 ▸ Recycling pools).
    #[inline(never)]
    pub(super) fn spawn_value(&mut self, s: &Spawn<'a>) -> Val {
        match self.spawn_of(s) {
            Ok(sp) => Val::Typed(Typed {
                ty: match sp
                    .pool
                    .and_then(|p| self.decls.syms.pools.get(self.decls.pools.name(p.0)))
                {
                    Some(p) if p.recycle => Type::Kind(sp.kind),
                    _ => Type::Optional(Box::new(Type::Kind(sp.kind))),
                },
                origin: s.origin,
                kind: ldh_ir::ast::ExprKind::Spawn(sp),
            }),
            Err(why) => Val::unknown(s.origin, why),
        }
    }

    /// An `await` read as a value: a task call's result, `Choice` for a
    /// menu; a wait with no value is no right side.
    #[inline(never)]
    pub(super) fn await_value(&mut self, w: &Wait<'a>, origin: ldh_ir::ast::Origin) -> Val {
        let ty = match w {
            Wait::Call(c) => match self.task_result(c) {
                Some(t) => t,
                None => {
                    let why = self.await_wait(w).err().unwrap_or_else(|| {
                        self.defect(origin, "an awaited task with no result".to_owned())
                    });
                    return Val::unknown(origin, why);
                }
            },
            // A `dialog … choice [...]` is answered as a menu is, with the
            // one result type `Choice` (04 §9; 05-kernel-rogue ▸ branching
            // dialog, `match c { .Pick(i) => …, .Back => … }`).
            Wait::Form { node, .. } if node.has_word("menu") || node.has_word("choice") => {
                Type::Choice
            }
            Wait::Form { .. } => Type::Unit,
        };
        match self.await_wait(w) {
            Ok(wait) => Val::Typed(Typed {
                ty,
                origin,
                kind: ldh_ir::ast::ExprKind::Await(Box::new(wait)),
            }),
            Err(why) => Val::unknown(origin, why),
        }
    }

    /// The result type of the task an awaited call names, where it is one.
    fn task_result(&self, c: &super::super::tree::Call<'a>) -> Option<Type> {
        let name = c.name.as_deref()?;
        let sig = self.decls.syms.callables.get(name)?;
        match &sig.ret {
            crate::ty::Ty::Unit => Some(Type::Unit),
            t => self.decls.ty(t),
        }
    }

    pub(super) fn spawn_of(&mut self, s: &Spawn<'a>) -> Result<IrSpawn, Reported> {
        let kind = s.kind.ok_or_else(parser)?;
        let kind_id = self.decls.kinds.id(kind.text).map(ldh_ir::ast::KindId);
        let mut args = Vec::new();
        let mut failed = None;
        for a in &s.args {
            let Some(e) = super::call_args::written_value(&a.value) else {
                failed = Some(parser());
                continue;
            };
            let found = match (kind_id, a.field) {
                (Some(k), Some(f)) => self.decls.field(&Type::Kind(k), f),
                _ => None,
            };
            let r = match found {
                Some(super::fields::Found {
                    ix, ty: Some(ty), ..
                }) => {
                    let site = Site::argument(a.field.unwrap_or(""), kind.text);
                    self.checked(e, Want::Exactly(ty, site))
                        .map(|value| IrSpawnArg { field: ix, value })
                }
                Some(_) => {
                    let _ = self.synth(e);
                    Err(self.defect(
                        e.origin,
                        "a spawn argument of a field with no type".to_owned(),
                    ))
                }
                // No field: its error was reported (the desugarer's
                // D-ARG-COUNT or the resolver's D-UNKNOWN-NAME).
                None => {
                    let _ = self.synth(e);
                    Err(self.elsewhere(e.origin, "a spawn argument binding no field"))
                }
            };
            match r {
                Ok(arg) => args.push(arg),
                Err(why) => failed = Some(why),
            }
        }
        if let Some(why) = failed {
            return Err(why);
        }
        let Some(kind) = kind_id else {
            return Err(self.elsewhere(s.origin, "a spawn of a name that is no kind"));
        };
        let pool = match s.pool {
            Some(p) => match self.decls.pool(p.text) {
                Some((id, _)) => Some(id),
                None => {
                    let at = self.token_origin(p.span);
                    if let Some(why) = self.spawn_into_param(kind, s, p.text) {
                        return Err(why);
                    }
                    return Err(self.elsewhere(at, "a spawn into a name that is no pool"));
                }
            },
            None => None,
        };
        Ok(IrSpawn { kind, pool, args })
    }

    #[inline(never)]
    pub(super) fn spawn_stmt(
        &mut self,
        s: &Spawn<'a>,
        otherwise: Option<&Block<'a>>,
    ) -> Result<SK, Reported> {
        let spawn = self.spawn_of(s);
        let otherwise = self.opt_block(otherwise);
        Ok(SK::Spawn {
            spawn: spawn?,
            otherwise: otherwise?,
        })
    }

    /// What an `await` waits on.
    pub(super) fn await_wait(&mut self, w: &Wait<'a>) -> Result<IrWait, Reported> {
        match w {
            Wait::Call(c) => self.task_call(c).map(IrWait::Task),
            Wait::Form { node, operands } => self.wait_form(*node, operands),
        }
    }

    /// An awaited task call (part 12 ▸ Positions: each argument `Exactly`
    /// its parameter's type).
    fn task_call(
        &mut self,
        c: &super::super::tree::Call<'a>,
    ) -> Result<ldh_ir::ast::Call, Reported> {
        let v = self.awaited_call(c);
        let e = self.typed(v)?;
        match e.kind {
            ldh_ir::ast::ExprKind::Call(call) => Ok(call),
            _ => Err(self.defect(c.origin, "an awaited call that is no call".to_owned())),
        }
    }

    fn wait_form(
        &mut self,
        node: ldh_syntax::ast::Node<'a>,
        operands: &[Expr<'a>],
    ) -> Result<IrWait, Reported> {
        let first = node.words().next().map_or("", |w| w.text);
        let at = self.form_origin(node);
        match first {
            "say" => {
                let text = self.operand_after(operands, &["say"]).ok_or_else(parser)?;
                let text = self.shown(text, "say");
                let speed = self.speed(node, operands);
                Ok(IrWait::Say {
                    text: text?,
                    speed: speed?,
                })
            }
            "fade" => {
                let direction = if node.has_word("out") {
                    FadeDirection::Out
                } else {
                    FadeDirection::In
                };
                let n = operands.first().ok_or_else(parser)?;
                let frames = self.checked(n, Want::Unsigned(Site::count("fade")))?;
                Ok(IrWait::Fade { direction, frames })
            }
            "dialog" => {
                // Part 12 ▸ Positions: text, as for `say` (review rv47 F4).
                let text = operands.first().ok_or_else(parser)?;
                let text = self.shown(text, "dialog");
                let choice = self
                    .operand_after(operands, &["choice"])
                    .map(|c| {
                        let v = self.synth(c);
                        self.typed(v)
                    })
                    .transpose();
                Ok(IrWait::Dialog {
                    text: text?,
                    choice: choice?,
                })
            }
            "menu" => self.menu(node, operands).map(IrWait::Menu),
            _ => Err(self.defect(at, format!("not yet elaborated: await {first}"))),
        }
    }

    /// `menu [ … ]` or `menu targets e`, and its options.
    fn menu(
        &mut self,
        node: ldh_syntax::ast::Node<'a>,
        operands: &[Expr<'a>],
    ) -> Result<Menu, Reported> {
        // The items or targets are the operands inside the `MenuSrc` node.
        let src = node.child(ldh_syntax::NodeKind::MenuSrc);
        let inside = |e: &Expr<'a>, n: Option<ldh_syntax::ast::Node<'a>>| {
            n.is_some_and(|n| {
                let (s, t) = n.range();
                (s..=t).contains(&(e.origin.span.start as usize))
            })
        };
        let targets = src.is_some_and(|n| n.words().next().is_some_and(|w| w.text == "targets"));
        let mut items = Vec::new();
        let mut target = None;
        let mut options = Vec::new();
        let mut failed = None;
        for e in operands {
            if inside(e, src) {
                if targets {
                    let v = self.synth(e);
                    target = Some(self.typed(v));
                } else {
                    items.push(self.shown(e, "menu"));
                }
                continue;
            }
            match self.word_before(e) {
                "start" => match self.checked(e, Want::Integer(Site::count("menu start"))) {
                    Ok(v) => options.push(MenuOption::Start(v)),
                    Err(why) => failed = Some(why),
                },
                "disabled" => {
                    let parts: &[Expr<'a>] = match &e.kind {
                        ExprKind::List(items) => items,
                        _ => std::slice::from_ref(e),
                    };
                    let mut out = Vec::new();
                    for item in parts {
                        let v = self.synth(item);
                        match self.typed(v) {
                            Ok(v) => out.push(v),
                            Err(why) => failed = Some(why),
                        }
                    }
                    options.push(MenuOption::Disabled(out));
                }
                // A coordinate of `at (x, y)`, read below.
                _ if self.text_before(e).contains("at (") || self.word_before(e) == "at" => {}
                w => {
                    return Err(self.defect(
                        e.origin,
                        format!("not yet elaborated: a menu operand after {w}"),
                    ));
                }
            }
        }
        if let Some(why) = failed {
            return Err(why);
        }
        let source = if targets {
            Some(MenuSource::Targets(target.ok_or_else(parser)??))
        } else {
            Some(MenuSource::Items(
                items.into_iter().collect::<Result<_, _>>()?,
            ))
        };
        if node.has_word("at") {
            let (x, y) = self.position(operands)?;
            options.push(MenuOption::At { x, y });
        }
        let words: Vec<&str> = node.words().map(|w| w.text).collect();
        for (i, w) in words.iter().enumerate() {
            match *w {
                "wrap" => options.push(MenuOption::Wrap),
                "axis" => match words.get(i + 1) {
                    Some(&"vertical") => options.push(MenuOption::Axis(Axis::Vertical)),
                    Some(&"horizontal") => options.push(MenuOption::Axis(Axis::Horizontal)),
                    _ => {}
                },
                "cursor" => {
                    let Some((a, _)) = words.get(i + 1).and_then(|n| self.decls.asset(n)) else {
                        return Err(self
                            .elsewhere(self.form_origin(node), "a menu cursor that is no sprite"));
                    };
                    options.push(MenuOption::Cursor(a));
                }
                _ => {}
            }
        }
        Ok(Menu {
            source: source.ok_or_else(parser)?,
            options,
        })
    }

    /// A text shown by `say`, `text` or a menu: `Exactly(text)`.
    pub(super) fn shown(&mut self, e: &Expr<'a>, by: &str) -> Result<Typed, Reported> {
        let param = if by == "menu" { "item" } else { "text" };
        self.checked(e, Want::Exactly(Type::Text, Site::argument(param, by)))
    }

    /// `at (x, y)`: each a tile coordinate, `Exactly(u8)` (04 §7 gives a
    /// screen position in tiles). The pair is a tuple operand, or its two
    /// coordinates as operands of their own.
    pub(super) fn position(&mut self, operands: &[Expr<'a>]) -> Result<(Typed, Typed), Reported> {
        let (x, y) = match operands.iter().position(|e| self.word_before(e) == "at") {
            Some(i) => match &operands[i].kind {
                ExprKind::Tuple(items) if items.len() == 2 => (&items[0], &items[1]),
                _ => return Err(self.elsewhere(operands[i].origin, "a position that is no pair")),
            },
            None => {
                let i = operands
                    .iter()
                    .position(|e| self.text_before(e).ends_with("at ("))
                    .ok_or_else(parser)?;
                (&operands[i], operands.get(i + 1).ok_or_else(parser)?)
            }
        };
        let x = self.checked(x, Want::Exactly(Type::U8, Site::argument("x", "at")));
        let y = self.checked(y, Want::Exactly(Type::U8, Site::argument("y", "at")));
        Ok((x?, y?))
    }

    /// The source before `e` on its line, its spaces squeezed: `at (`.
    pub(super) fn text_before(&self, e: &Expr<'a>) -> String {
        let src = self.files[e.origin.file.0 as usize].source();
        let before = &src[..e.origin.span.start as usize];
        let line = before.rsplit('\n').next().unwrap_or("");
        let squeezed: Vec<&str> = line.split_whitespace().collect();
        squeezed.join(" ").replace("( ", "(")
    }

    /// `speed max` or `speed n` (a count, `Unsigned`), where written.
    pub(super) fn speed(
        &mut self,
        node: ldh_syntax::ast::Node<'a>,
        operands: &[Expr<'a>],
    ) -> Result<Option<Speed>, Reported> {
        if let Some(n) = self.operand_after(operands, &["speed"]) {
            return Ok(Some(Speed::Frames(
                self.checked(n, Want::Unsigned(Site::count("speed")))?,
            )));
        }
        let words: Vec<&str> = node.words().map(|w| w.text).collect();
        Ok(words
            .windows(2)
            .any(|w| w == ["speed", "max"])
            .then_some(Speed::Max))
    }

    /// The operand right after one of `words`.
    pub(super) fn operand_after<'x>(
        &self,
        operands: &'x [Expr<'a>],
        words: &[&str],
    ) -> Option<&'x Expr<'a>> {
        operands
            .iter()
            .find(|e| words.contains(&self.word_before(e)))
    }

    /// The word just before expression `e` in its source.
    pub(super) fn word_before(&self, e: &Expr<'a>) -> &'a str {
        let src = self.files[e.origin.file.0 as usize].source();
        let before = src[..e.origin.span.start as usize].trim_end();
        let start = before
            .rfind(|c: char| !(c.is_alphanumeric() || c == '_'))
            .map_or(0, |i| i + 1);
        &before[start..]
    }

    pub(super) fn form_origin(&self, node: ldh_syntax::ast::Node<'a>) -> ldh_ir::ast::Origin {
        let (start, end) = node.range();
        self.token_origin(ldh_ir::ast::Span {
            start: start as u32,
            end: end as u32,
        })
    }

    #[inline(never)]
    pub(super) fn emit_stmt(
        &mut self,
        at: ldh_ir::ast::Origin,
        event: Option<Ident<'a>>,
        args: &[Arg<'a>],
    ) -> Result<SK, Reported> {
        let event = event.ok_or_else(parser)?;
        if self.capture_emit(at, event.text, args) {
            return Err(Reported::issued());
        }
        let id = self.event_id(event.text);
        if let Some(why) = self.emit_count(at, event, args.len()) {
            // The values are still judged for their own errors, as today's
            // checker types them before it compares the count (review
            // rv49 F3).
            for e in args.iter().filter_map(super::call_args::written_value) {
                self.judged_alone(e);
            }
            return Err(why);
        }
        let values = self.emit_values(at, event.text, args)?;
        let Some(event) = id else {
            return Err(self.defect(at, format!("no event {}", event.text)));
        };
        Ok(SK::Emit {
            event,
            args: values,
        })
    }

    /// Event `name`'s id: events in name order.
    pub(super) fn event_id(&self, name: &str) -> Option<ldh_ir::ast::EventId> {
        self.event_ids.get(name).copied().map(ldh_ir::ast::EventId)
    }

    /// An awaited call: a task's, typed as a declared call with the task
    /// as its callee.
    fn awaited_call(&mut self, c: &super::super::tree::Call<'a>) -> Val {
        use super::super::resolve::Res;
        use super::super::tree::{Callee, PlaceBase};
        use crate::symbols::Def;
        let named = match &c.callee {
            Callee::Place(p) if p.segs.is_empty() => match p.base {
                PlaceBase::Name(id) => Some((id.text, p.origin)),
                _ => None,
            },
            _ => None,
        };
        if let Some((n, at)) = named
            && let Some(&res @ Res::Item(Def::Task)) = self.names.by_origin.get(&at)
        {
            self.resolved(at, res);
            return self.declared_call(c, n, Def::Task);
        }
        // `await m.t(…)`, a std module's task (sokoban's `grid.slide`): the
        // resolver recorded the member at the place (calls.rs ▸ place_call).
        if let Callee::Place(p) = &c.callee
            && let (PlaceBase::Name(id), [super::super::tree::Seg::Field(m)]) =
                (p.base, p.segs.as_slice())
            && let Some(&Res::Item(Def::Task)) = self.names.by_origin.get(&p.origin)
            && let Some((q, Def::Task)) = self.decls.syms.std_member(id.text, m.text)
        {
            return self.declared_call(c, q, Def::Task);
        }
        self.call(c, &Want::Nothing)
    }
}
