//! D-BARE-MEMBER for a bare name, moved from the walk over the CST
//! (implicit.rs ▸ bare_member; question 428 (c); design part 12 ▸ Where
//! the checks no judge owns live): a name that names nothing in scope,
//! where an enum, union or table row is expected and the type has a member
//! of that name, was meant as the member, and the fix writes its dot (open
//! question 37). It stands for the resolver's D-UNKNOWN-NAME there, which
//! is withdrawn, as the walk gave one error. A pattern's bare member is
//! pattern_rules.rs's.

use ldh_diag::Code;
use ldh_ir::ast::{Origin, Type};

use super::super::tree::{Expr, ExprKind};
use super::contextual::target;
use super::{Elab, Reported, Val, Want};
use crate::implicit::Members;

impl<'a> Elab<'a, '_> {
    /// A bare name `e` under `want`: D-BARE-MEMBER where it is a member of
    /// the expected type the resolver found no declaration for, else the
    /// name read as any other.
    #[inline(never)]
    pub(super) fn bare_name(&mut self, e: &Expr<'a>, text: &str, want: &Want) -> Val {
        if let Some(why) = self.bare_look_rule(e.origin, text, want) {
            return Val::unknown(e.origin, why);
        }
        match self.bare_member_rule(e.origin, text, want) {
            Some(why) => Val::unknown(e.origin, why),
            None => self.form(e),
        }
    }

    /// Whether `e` is a name the resolver found no declaration for, which
    /// only its partner's type could make a member (the right side of an
    /// operator, as the walk read it).
    pub(super) fn unresolved_name(&self, e: &Expr<'a>) -> bool {
        matches!(e.kind, ExprKind::Name(_)) && self.unknown_key(e.origin).is_some()
    }

    /// [`Self::unresolved_name`], or a call of one, `Move(by: 1)`, which
    /// its partner's type may make a variant written bare (review rv85 F4).
    pub(super) fn unresolved_name_or_callee(&self, e: &Expr<'a>) -> bool {
        match &e.kind {
            ExprKind::Call(c) => match &c.callee {
                super::super::tree::Callee::Expr(f) => self.unresolved_name(f),
                super::super::tree::Callee::Place(_) => false,
            },
            _ => self.unresolved_name(e),
        }
    }

    /// The resolver's D-UNKNOWN-NAME key for the name at `origin`, where
    /// it recorded no resolution and reported one.
    fn unknown_key(&self, origin: Origin) -> Option<(String, usize)> {
        if self.names.by_origin.contains_key(&origin) {
            return None;
        }
        let file = self.files.get(origin.file.0 as usize)?.span(0, 0).file;
        let key = (file, origin.span.start as usize);
        self.names.unknown.contains(&key).then_some(key)
    }

    /// D-BARE-MEMBER at the name `text` at `origin` under `want`, where
    /// the resolver found no declaration for it and the expected type has
    /// a member of its name: reported, and the resolver's D-UNKNOWN-NAME
    /// withdrawn. None where it is no such name.
    pub(super) fn bare_member_rule(
        &mut self,
        origin: Origin,
        text: &str,
        want: &Want,
    ) -> Option<Reported> {
        let (t, _) = target(want)?;
        let ty = self.decls.old(t);
        let members = Members::of(&ty)?;
        let key = self.unknown_key(origin)?;
        if !self.rules(origin).has_member(members, text) {
            return None;
        }
        self.report_bare_member(origin, text, members);
        if !self.quiet {
            self.out.withdrawn.insert(key);
        }
        Some(Reported::issued())
    }

    /// D-UNKNOWN-FRAME at the name `text` at `origin`, where a frame or an
    /// animation of the actor's own sprite is expected and the resolver
    /// found no declaration for it (rulings ▸ Forty-third round 1), moved
    /// from the walk (looks.rs ▸ unknown_bare_look; question 428 (c)): the
    /// resolver's D-UNKNOWN-NAME is withdrawn. None anywhere else.
    fn bare_look_rule(&mut self, origin: Origin, text: &str, want: &Want) -> Option<Reported> {
        let (id, expected) = match want {
            Want::Exactly(Type::Frame(id), _) => (*id, crate::looks::Expected::Frame),
            Want::Exactly(Type::Anim(id), _) => (*id, crate::looks::Expected::Anim),
            _ => return None,
        };
        let Some(ldh_ir::ast::Owner::Kind(k)) = self.frame.owner else {
            return None;
        };
        let syms = self.decls.syms;
        let sprite = syms.kinds.get(self.decls.kinds.name(k.0))?.sprite?;
        if self.decls.asset(sprite).map(|(a, _)| a) != Some(id) {
            return None;
        }
        let key = self.unknown_key(origin)?;
        let span = self.span(origin.file.0, origin.span);
        let d = crate::looks::unknown_look(syms, span, sprite, expected, text);
        self.report_moved(vec![d]);
        if !self.quiet {
            self.out.withdrawn.insert(key);
        }
        Some(Reported::issued())
    }

    /// D-BARE-MEMBER at a frame or animation of the actor's sprite named
    /// bare at `origin` where `t`, which has a member of its name, is
    /// expected: the expected type's member is meant (rulings ▸ Forty-second
    /// round 4; review rv14 H1).
    pub(super) fn frame_as_member(&mut self, origin: Origin, t: &Type) -> Reported {
        let ty = self.decls.old(t);
        let text = self.text(origin);
        match Members::of(&ty) {
            Some(members) => {
                self.report_bare_member(origin, text, members);
                Reported::issued()
            }
            None => self.defect(origin, "a frame named like a member of no enum".to_owned()),
        }
    }

    /// Reports D-BARE-MEMBER at `origin`, the name `text`, a member of
    /// `members`, with the fix that writes its dot.
    fn report_bare_member(&mut self, origin: Origin, text: &str, members: Members<'_>) {
        let start = origin.span.start as usize;
        let d = self
            .catalog(
                Code::BareMember,
                origin,
                &[
                    ("name", text),
                    ("what", members.what()),
                    ("ty", members.name()),
                ],
            )
            .with_fix(
                self.files[origin.file.0 as usize].span(start, start),
                "",
                ".",
            )
            .expect("D-BARE-MEMBER is fixable");
        self.report_moved(vec![d]);
    }
}
