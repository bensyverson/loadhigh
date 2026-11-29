//! The effectful forms and the statements no sugar row touches (design part
//! 12 ▸ Positions): a spawn (spawns.rs), an `await` of a task call or of
//! `say`, `fade`, `menu` or `dialog`, `emit` (each value `Exactly` its
//! payload type), and the presentation statements and a test's statements,
//! read through their CST node, each operand named by the word before it,
//! or, for a position and a menu's options, by the child node holding it.

use ldh_ir::ast::{
    Axis, Expr as Typed, FadeDirection, Menu, MenuOption, MenuSource, Speed, StmtKind as SK, Type,
    Wait as IrWait,
};

use super::super::tree::{Arg, Expr, ExprKind, Ident, Wait};
use super::stmts::parser;
use super::{Elab, Reported, Site, Val, Want};

impl<'a> Elab<'a, '_> {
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
            // An argument refused (calls.rs ▸ declared_call).
            ldh_ir::ast::ExprKind::Error => Err(Reported::issued()),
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
                let text = self
                    .shown(text, "say")
                    .and_then(|t| self.say_length(t, "say"));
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
                let text = self
                    .shown(text, "dialog")
                    .and_then(|t| self.say_length(t, "dialog"));
                // A list of texts (rulings ▸ Eighty-seventh round 3).
                let choice = self
                    .operand_after(operands, &["choice"])
                    .map(|c| self.dialog_choice(c))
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
        // Each option is a `MenuOpt` node named by its first word; an
        // operand is the option's whose node holds it (review rv68a F7:
        // by the tree, not by the text before it on its line).
        let opts: Vec<_> = node
            .children()
            .filter(|n| n.kind() == ldh_syntax::NodeKind::MenuOpt)
            .collect();
        let opt_word = |e: &Expr<'a>| {
            opts.iter()
                .find(|n| inside(e, Some(**n)))
                .and_then(|n| n.words().next())
                .map_or("", |w| w.text)
        };
        let mut disabled = opts
            .iter()
            .any(|n| n.words().next().is_some_and(|w| w.text == "disabled"))
            .then(Vec::new);
        for e in operands {
            if inside(e, src) {
                if targets {
                    let v = self.synth(e);
                    let list = self.typed(v);
                    if let Ok(list) = &list {
                        self.targets_shape(list, src);
                    }
                    target = Some(list);
                } else {
                    items.push(self.shown(e, "menu"));
                }
                continue;
            }
            match opt_word(e) {
                // A coordinate of `at (x, y)`, read below.
                "at" => {}
                "start" => match self.checked(e, Want::Integer(Site::count("menu start"))) {
                    Ok(v) => options.push(MenuOption::Start(v)),
                    Err(why) => failed = Some(why),
                },
                "disabled" => {
                    let parts: &[Expr<'a>] = match &e.kind {
                        ExprKind::List(items) => items,
                        _ => std::slice::from_ref(e),
                    };
                    for item in parts {
                        let v = self.synth(item);
                        match self.typed(v) {
                            Ok(v) => disabled.get_or_insert_with(Vec::new).push(v),
                            Err(why) => failed = Some(why),
                        }
                    }
                }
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
        if let Some(out) = disabled {
            options.push(MenuOption::Disabled(out));
        }
        let at = at_operands(node, operands);
        let source = if targets {
            Some(MenuSource::Targets(target.ok_or_else(parser)??))
        } else {
            Some(MenuSource::Items(
                items.into_iter().collect::<Result<_, _>>()?,
            ))
        };
        // The options sit in `MenuOpt` nodes of their own, whose words the
        // menu's node does not hold (review rv68a F7).
        if at.is_some() {
            let (x, y) = self.position(node, operands)?;
            options.push(MenuOption::At { x, y });
        }
        let words: Vec<&str> = node
            .children()
            .filter(|n| n.kind() == ldh_syntax::NodeKind::MenuOpt)
            .flat_map(|n| n.words())
            .map(|w| w.text)
            .collect();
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
        let menu = Menu {
            source: source.ok_or_else(parser)?,
            options,
        };
        // A menu in a scene is judged here; a callable's or an actor's is
        // judged by each scene that runs it (callee_rows.rs ▸ callee_draws).
        let _ = self.menu_widths(&menu);
        self.menu_fixed_rows(&menu, self.form_origin(node))?;
        Ok(menu)
    }

    /// A text shown by `say`, `text` or a menu: `Exactly(text)`.
    pub(super) fn shown(&mut self, e: &Expr<'a>, by: &str) -> Result<Typed, Reported> {
        let param = if by == "menu" { "item" } else { "text" };
        self.checked(e, Want::Exactly(Type::Text, Site::argument(param, by)))
    }

    /// `at (x, y)` of form `node`: each a tile coordinate, `Exactly(u8)`
    /// (04 §7 gives a screen position in tiles), two operands of their own
    /// (the parser reads `at ( e , e )`, never a tuple).
    pub(super) fn position(
        &mut self,
        node: ldh_syntax::ast::Node<'a>,
        operands: &[Expr<'a>],
    ) -> Result<(Typed, Typed), Reported> {
        let (x, y) = at_operands(node, operands).ok_or_else(parser)?;
        let (x, y) = (&operands[x], &operands[y]);
        let x = self.checked(x, Want::Exactly(Type::U8, Site::argument("x", "at")));
        let y = self.checked(y, Want::Exactly(Type::U8, Site::argument("y", "at")));
        Ok((x?, y?))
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
        // `speed max` is the `Speed` node's own words, not the statement's.
        let max = node
            .child(ldh_syntax::NodeKind::Speed)
            .is_some_and(|n| n.words().any(|w| w.text == "max"));
        Ok(max.then_some(Speed::Max))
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

    /// The word just before expression `e` in its source, outside any
    /// parentheses written around it: the Core drops them, so `e` starts
    /// inside them (`say ("hi")` is `say`'s operand).
    pub(super) fn word_before(&self, e: &Expr<'a>) -> &'a str {
        let src = self.files[e.origin.file.0 as usize].source();
        let mut o = e.origin;
        loop {
            let out = self.parenthesized_origin(o);
            if out.span == o.span {
                break;
            }
            o = out;
        }
        let before = src[..o.span.start as usize].trim_end();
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
        let id = self.event_id(event.text);
        // An undeclared event may carry no values (rulings ▸ Eighty-first
        // round 4).
        if !self.events.contains_key(event.text) && !args.is_empty() {
            let why = self.undeclared_event(event, at);
            self.emit_values_alone(args);
            return Err(why);
        }
        if let Some(why) = self.emit_count(at, event, args.len()) {
            self.emit_values_alone(args);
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

/// The indices of the operands of form `node`'s `at (x, y)`, found by its
/// tokens and child nodes, not by a line's text: `at (` and its
/// coordinates may sit on lines of their own, and a coordinate in
/// parentheses of its own (`at ((0), 0)`) is the operand inside its node
/// (review rv68a F7). A `text` holds `at` itself, a menu in a `MenuOpt`.
/// None where neither holds one.
pub(super) fn at_operands(
    node: ldh_syntax::ast::Node<'_>,
    operands: &[Expr<'_>],
) -> Option<(usize, usize)> {
    use ldh_syntax::ast::Element;
    use ldh_syntax::{NodeKind, TokenKind};
    let src = node.source;
    let is_at = |e: &Element<'_>| matches!(e, Element::Token(t) if t.kind == TokenKind::Ident && t.text(src) == "at");
    let holder = std::iter::once(node)
        .chain(node.children().filter(|n| n.kind() == NodeKind::MenuOpt))
        .find(|n| n.elements().any(|e| is_at(&e)))?;
    // The operand a child node holds: the parentheses the Core drops leave
    // the operand's start inside the node's range.
    let held = |e: Option<Element<'_>>| {
        let Some(Element::Node(n)) = e else {
            return None;
        };
        let (s, t) = n.range();
        operands
            .iter()
            .position(|e| (s..t).contains(&(e.origin.span.start as usize)))
    };
    let token = |e: Option<Element<'_>>, kind: TokenKind| matches!(e, Some(Element::Token(t)) if t.kind == kind);
    let mut els = holder.elements().skip_while(|e| !is_at(e)).skip(1);
    if !token(els.next(), TokenKind::LParen) {
        return None;
    }
    let x = held(els.next())?;
    if !token(els.next(), TokenKind::Comma) {
        return None;
    }
    Some((x, held(els.next())?))
}
