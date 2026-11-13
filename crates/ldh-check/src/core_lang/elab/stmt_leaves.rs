//! The statements that nest no expression's context: the waits, `kill`,
//! `suspend`, a button by its name, and what tells a literal-only value
//! (design part 12 ▸ Positions: `wait n` `Unsigned`, `wait until c`
//! `Bool`, `kill e` `Nothing` and an actor reference).

use ldh_ir::ast::{KillTarget, StmtKind as SK, Suspended, Type, WaitFor as IrWait};

use super::super::stmt::{Block, WaitFor};
use super::super::tree::{Expr, Ident};
use super::stmts::parser;
use super::{Elab, Reported, Site, Want};

impl<'a> Elab<'a, '_> {
    #[inline(never)]
    pub(super) fn wait_stmt(&mut self, w: &WaitFor<'a>) -> Result<SK, Reported> {
        let w = match w {
            WaitFor::Frames(e) => {
                let e = e.as_ref().ok_or_else(parser)?;
                let stmt = format!("wait {}", self.text(e.origin));
                IrWait::Frames(self.checked(e, Want::Unsigned(Site::wait(&stmt)))?)
            }
            WaitFor::Until(e) => {
                IrWait::Until(self.condition(e.as_ref().ok_or_else(parser)?, "wait until")?)
            }
            WaitFor::Press(b) => IrWait::Press(self.button_named(b.ok_or_else(parser)?)?),
            WaitFor::Release(b) => IrWait::Release(self.button_named(b.ok_or_else(parser)?)?),
        };
        Ok(SK::Wait(w))
    }
    /// A button by its name.
    pub(super) fn button_named(&mut self, b: Ident<'a>) -> Result<ldh_ir::Button, Reported> {
        use ldh_ir::Button as B;
        Ok(match b.text {
            "a" => B::A,
            "b" => B::B,
            "select" => B::Select,
            "start" => B::Start,
            "right" => B::Right,
            "left" => B::Left,
            "up" => B::Up,
            "down" => B::Down,
            _ => {
                let at = self.token_origin(b.span);
                return Err(self.elsewhere(at, "a button name"));
            }
        })
    }
    #[inline(never)]
    pub(super) fn kill_stmt(&mut self, e: Option<&Expr<'a>>) -> Result<SK, Reported> {
        let Some(e) = e else {
            return Ok(SK::Kill(KillTarget::SelfActor));
        };
        let v = self.synth(e);
        let v = self.typed(v)?;
        match v.ty {
            Type::Kind(_) | Type::Protocol(_) => Ok(SK::Kill(KillTarget::Actor(v))),
            _ => Err(self.elsewhere(e.origin, "kill of a value that is no actor")),
        }
    }
    #[inline(never)]
    pub(super) fn suspend_stmt(
        &mut self,
        names: &[Ident<'a>],
        body: &Block<'a>,
    ) -> Result<SK, Reported> {
        let which = if names.is_empty() {
            Suspended::Others
        } else {
            let mut kinds = Vec::new();
            for n in names {
                match self.decls.kinds.id(n.text) {
                    Some(k) => kinds.push(ldh_ir::ast::KindId(k)),
                    None => {
                        let at = self.token_origin(n.span);
                        return Err(self.elsewhere(at, "suspend of a name that is no kind"));
                    }
                }
            }
            Suspended::Kinds(kinds)
        };
        Ok(SK::Suspend {
            which,
            body: self.block(body)?,
        })
    }
}

/// Whether `e` is made of literals alone, as a literal-only local's value
/// is (03:94).
pub(super) fn literal_only(e: &Expr<'_>) -> bool {
    use super::super::tree::ExprKind as K;
    let mut stack = vec![e];
    while let Some(e) = stack.pop() {
        match &e.kind {
            K::Lit(..) | K::Folded(_) => {}
            K::Unary(_, x) => stack.push(x),
            K::Binary(_, l, r) => {
                stack.push(l);
                stack.push(r);
            }
            K::If(_, a, b) => {
                stack.push(a);
                stack.push(b);
            }
            // `rand(a, b)` of literals takes its type from its context
            // (04:90), as a literal does.
            K::Call(c) if is_rand(c) => {
                for a in &c.args {
                    match super::call_args::written_value(a) {
                        Some(x) => stack.push(x),
                        None => return false,
                    }
                }
            }
            _ => return false,
        }
    }
    true
}
/// Whether call `c` is the built-in `rand`.
pub(super) fn is_rand(c: &super::super::tree::Call<'_>) -> bool {
    use super::super::tree::{Callee, ExprKind as K, PlaceBase};
    match &c.callee {
        Callee::Expr(e) => matches!(e.kind, K::Name("rand") | K::Builtin("rand")),
        Callee::Place(p) => {
            p.segs.is_empty() && matches!(p.base, PlaceBase::Name(id) if id.text == "rand")
        }
    }
}
