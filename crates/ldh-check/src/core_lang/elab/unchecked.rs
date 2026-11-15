//! D-OPTIONAL-UNCHECKED from the elaborator (rulings ▸ Seventy-sixth round
//! 1): only `if let` and `guard let` unwrap an optional, and they bind a
//! plain reference (binders.rs ▸ narrow, or the `let` clause's own
//! binder), so a field read or written, or a kill, through a value whose
//! type is still optional is refused where it stands, with no flow to
//! follow. Worded as today's checker words it (optional_judge.rs ▸
//! reason_and_remedy): the spawn that bound a local, and an early exit on
//! `b == none` in a block around the access (early_exit.rs), pick the
//! reason and the remedy. What a wait does to an unwrapped name is today's
//! flow walk's alone (optional_flow.rs), as D-REF-ACROSS-WAIT is the
//! effects pass's.

use ldh_diag::Code;
use ldh_ir::ast::{Origin, Type};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{BinOp, LitKind};

use super::super::resolve::Res;
use super::super::stmt::{Block, Branch, Clause, StmtKind};
use super::super::tree::{Expr, ExprKind, Spawn};
use super::{Elab, Reported};
use crate::optional_judge::{Does, Through, Why, Wording, reason_and_remedy};
use crate::symbols::Def;

/// What an access through an optional does, as the elaborator meets it.
pub(super) enum Use<'f> {
    /// Reads member `field`.
    Read(&'f str),
    /// Passes or stores the reference where a plain one is expected
    /// (`hurt(c)`), at the byte where it stands.
    Pass(usize),
    /// Writes through the place whose origin this is (`b.hp = 1`), or
    /// lends it.
    Place(Origin),
    Kill,
}

impl<'a> Elab<'a, '_> {
    /// D-OPTIONAL-UNCHECKED at an access through `base`, of type `ref?`.
    #[inline(never)]
    pub(super) fn unchecked(&mut self, base: &Expr<'a>, r: &Type, does: Use<'_>) -> Reported {
        let (through, at) = self.through(base, matches!(does, Use::Kill));
        let res = match &base.kind {
            ExprKind::Name(_) => self.names.by_origin.get(&base.origin).copied(),
            _ => None,
        };
        self.unchecked_at(through, at, res, r, does)
    }

    /// D-OPTIONAL-UNCHECKED at a field of place `p` reached through an
    /// optional of type `ref?`: the field named at byte `field` (`b.hp =
    /// 1`, `x.mate.hp = 1`, `bs[0].hp = 1`), read as optional_judge.rs ▸
    /// of_place reads it: through the base's name where the field is its
    /// first segment, else through the path before the field.
    #[inline(never)]
    pub(super) fn unchecked_place(
        &mut self,
        p: &super::super::tree::Place<'a>,
        first: bool,
        field: u32,
        r: &Type,
    ) -> Reported {
        let src = self.files[p.origin.file.0 as usize].source();
        let start = p.origin.span.start as usize;
        if let (true, super::super::tree::PlaceBase::Name(id)) = (first, p.base) {
            let res = self.names.by_origin.get(&p.origin).copied();
            let at = self.token_origin(id.span);
            let through = match res {
                Some(Res::Local(_) | Res::Param(_)) => Some(Through::Local(id.text)),
                Some(Res::OwnerField | Res::ActorField | Res::Item(Def::Var)) => {
                    Some(Through::Field(id.text))
                }
                _ => None,
            };
            if let Some(t) = through {
                return self.unchecked_at(t, at, res, r, Use::Place(p.origin));
            }
        }
        let path = src[start..field as usize].trim_end();
        let path = path.strip_suffix('.').unwrap_or(path).trim_end();
        let at = Origin {
            span: ldh_ir::ast::Span {
                start: start as u32,
                end: (start + path.len()) as u32,
            },
            ..p.origin
        };
        // A chain write's link optional by its own type (`b?.m.hp = 1`, `m:
        // B?`): chained, as a read's is (chain_links.rs ▸ unchecked_link;
        // review rv89 F4).
        if p.origin.sugar == Some(ldh_ir::ast::Sugar::ChainWrite)
            && path.contains("?.")
            && !path.ends_with(']')
        {
            let rest = &src[field as usize..];
            let member = &rest[..rest
                .find(|c: char| !(c.is_alphanumeric() || c == '_'))
                .unwrap_or(rest.len())];
            let reason = format!("its type is {}?", self.decls.name(r));
            let d = self
                .catalog(
                    Code::OptionalUnchecked,
                    at,
                    &[("name", path), ("reason", &reason)],
                )
                .with_remedy(format!("chain it: {path}?.{member}"));
            return self.report(d);
        }
        let through = if path.ends_with(']') {
            Through::Subscript(path)
        } else {
            Through::Field(path)
        };
        self.unchecked_at(through, at, None, r, Use::Place(p.origin))
    }

    /// D-OPTIONAL-UNCHECKED at `at`, an access through `through` (the local
    /// `res` names, where it is one) of type `ref?`.
    fn unchecked_at(
        &mut self,
        through: Through<'a>,
        at: Origin,
        res: Option<Res>,
        r: &Type,
        does: Use<'_>,
    ) -> Reported {
        // A field or top-level `var` an `if let` around here named is that
        // clause's D-UNWRAP-NOT-LOCAL, the one report (review rv67a F11).
        if let Through::Field(t) = through
            && self.field_unwrapped(crate::optional_judge::field_key(t))
        {
            return Reported::upstream(super::work::Upstream::Resolver);
        }
        let of = self.decls.name(r).to_owned();
        let initial = match r {
            Type::Kind(_) => of
                .chars()
                .next()
                .map_or("a".into(), |c| c.to_lowercase().to_string()),
            _ => "a".to_owned(),
        };
        let file = at.file.0 as usize;
        let does = match does {
            Use::Read(field) => Does::Read {
                field,
                default: crate::optional_judge::read_default(self.decls.syms, &of, field),
            },
            Use::Place(p) => {
                let src = self.files[p.file.0 as usize].source();
                let (start, end) = (p.span.start as usize, p.span.end as usize);
                match crate::optional_judge::assignment(src, start, end) {
                    Some(line) => Does::Write(line),
                    None => Does::Other,
                }
            }
            Use::Kill => Does::Kill,
            Use::Pass(at) => {
                let src = self.files[file].source();
                Does::Pass(crate::optional_judge::passed_line(src, at))
            }
        };
        let why = Why::Unnarrowed {
            spawned: res.and_then(|r| self.spawned_as(r)),
            early: res.and_then(|res| self.early_exit_of(res, (r, at))),
        };
        let w = Wording {
            through,
            ty: format!("{of}?"),
            initial,
            does,
            scope: self
                .taken
                .at(&self.files[file], file, at.span.start as usize),
        };
        let (reason, remedy) = reason_and_remedy(&w, &why);
        let name = crate::optional_judge::shown(through);
        let d = self.catalog(
            Code::OptionalUnchecked,
            at,
            &[("name", name), ("reason", &reason)],
        );
        let d = match remedy {
            Some(r) => d.with_remedy(r),
            None => d,
        };
        self.report(d)
    }

    /// D-OPTIONAL-UNCHECKED at `e`, of type `r?`, passed or stored where a
    /// plain reference is expected (rulings ▸ Seventy-eighth round 2): a
    /// local or parameter by its name, a field or a top-level `var` by its
    /// path, anything else (a pool's subscript, a chain, a call) by its
    /// text, as optional_escapes.rs ▸ optional_reference_escapes and the flow
    /// walk (optional_judge.rs ▸ of_passed) word them.
    #[inline(never)]
    pub(super) fn unchecked_passed(&mut self, e: &ldh_ir::ast::Expr, r: &Type) -> Reported {
        use ldh_ir::ast::{ExprKind as TK, Name};
        // A name or a field's path stands for itself, parentheses or none
        // (`hurt((c))`, `hurt((b.mate))`), as the flow walk words it
        // (review rv67a F9).
        let named =
            matches!(e.kind, TK::Name(_)) || matches!(e.kind, TK::Field { .. } if !chained(e));
        if named {
            self.note_passed(e, true);
        }
        let at = if named {
            e.origin
        } else {
            self.parenthesized_origin(e.origin)
        };
        let text = self.text(at).trim();
        let lead = (self.text(at).len() - self.text(at).trim_start().len()) as u32;
        let at = Origin {
            span: ldh_ir::ast::Span {
                start: at.span.start + lead,
                end: at.span.start + lead + text.len() as u32,
            },
            ..at
        };
        let res = self.names.by_origin.get(&e.origin).copied();
        let through = match &e.kind {
            TK::Name(Name::Local(_) | Name::Param(_)) => Through::Local(text),
            TK::Name(Name::OwnerField(_) | Name::Global(_)) => Through::Field(text),
            TK::Field { .. } if !chained(e) => Through::Field(text),
            _ => Through::Subscript(text),
        };
        let res = match through {
            Through::Local(_) => res,
            _ => None,
        };
        let before = self.out.diags.len();
        let why = self.unchecked_at(through, at, res, r, Use::Pass(at.span.start as usize));
        if !named {
            // No flow walk judges it (it reads only what note_passed
            // records), so this is its one report: kept beside any other
            // error (review rv86a F2).
            let new = self.out.diags[before..].to_vec();
            self.out.kept.extend(new);
        }
        why
    }

    /// What an access through `base` reaches through, and where a report
    /// stands: a local or parameter by its name, a field or a top-level
    /// `var` by its path as written, anything else (a pool's subscript, a
    /// chain, a call) by its text, as optional_judge.rs ▸ of_field_expr and
    /// of_kill read them: a member's base with the parentheses written
    /// around it, a kill's target without (`kill (c)` kills what `c` is).
    fn through(&self, base: &Expr<'a>, kill: bool) -> (Through<'a>, Origin) {
        if let ExprKind::Name(n) = base.kind {
            match self.names.by_origin.get(&base.origin) {
                Some(Res::Local(_) | Res::Param(_)) => return (Through::Local(n), base.origin),
                Some(Res::OwnerField | Res::ActorField | Res::Item(Def::Var)) => {
                    return (Through::Field(n), base.origin);
                }
                _ => {}
            }
        }
        let at = if kill {
            base.origin
        } else {
            self.parenthesized_origin(base.origin)
        };
        let text = self.text(at);
        match base.kind {
            ExprKind::Field(..) if !self.in_chain(base) => (Through::Field(text), at),
            _ => (Through::Subscript(text), at),
        }
    }

    /// `wanted`, or it numbered, whichever the item around `at` does not
    /// name (optional_remedy.rs ▸ Taken), so a remedy's binder, followed,
    /// shadows nothing.
    pub(super) fn fresh_at(&mut self, at: Origin, wanted: &str) -> String {
        let file = at.file.0 as usize;
        self.taken
            .at(&self.files[file], file, at.span.start as usize)
            .fresh(wanted)
    }

    /// Why the local `res` names may be none, where a spawn bound it.
    fn spawned_as(&self, res: Res) -> Option<String> {
        match res {
            Res::Local(s) => self.frame.spawned.get(&s).cloned(),
            _ => None,
        }
    }

    /// The early exit on `== none` a block around here made for `res`, as
    /// a remedy shows its block, unless a wait that ends an unwrapping of a
    /// `r` may come between it and the access at `at` (early_exit.rs ▸
    /// ExitIndex::waits_between), as optional_flow.rs ▸ early_exit reads it.
    fn early_exit_of(&self, res: Res, (r, at): (&Type, Origin)) -> Option<String> {
        let (_, block, end) = self.frame.exits.iter().rev().find(|(x, ..)| *x == res)?;
        let killable = !self.outlives_waits(r);
        let span = (*end as usize, at.span.start as usize);
        let waits = self.with_exit_index(at, |ix| ix.waits_between(span, killable))?;
        (!waits).then(|| block.clone())
    }

    /// `f` of the early-exit index of the item around `at` (early_exit.rs
    /// ▸ ExitIndex), built where the last one asked was another item's;
    /// None where no item is around `at`.
    fn with_exit_index<R>(
        &self,
        at: Origin,
        f: impl FnOnce(&crate::early_exit::ExitIndex<'a>) -> R,
    ) -> Option<R> {
        let (file, start) = (at.file.0 as usize, at.span.start as usize);
        let mut cache = self.exit_index.borrow_mut();
        let hit = matches!(&*cache, Some((f, ix)) if *f == file && ix.covers(start));
        if !hit {
            let item = self.item_node(at)?;
            let waits = &self.wait_nodes;
            let is_wait = |w: ldh_syntax::ast::Node<'_>| {
                waits.contains(&crate::program::NodeKey::of(file, w))
            };
            *cache = Some((file, crate::early_exit::ExitIndex::new(item, &is_wait)));
        }
        cache.as_ref().map(|(_, ix)| f(ix))
    }

    /// The CST node of the top-level item around `at`.
    fn item_node(&self, at: Origin) -> Option<ldh_syntax::ast::Node<'a>> {
        let p = &self.files[at.file.0 as usize];
        let at = at.span.start as usize;
        p.file()
            .items()
            .map(|i| ldh_syntax::ast::Node::new(i.syntax(), i.source_text()))
            .find(|n| n.range().0 <= at && at < n.range().1)
    }

    /// Records that the local `pattern` binds was bound by `spawn`, which
    /// can fail.
    #[inline(never)]
    pub(super) fn note_spawned(&mut self, id: super::super::tree::Ident<'a>, value: &Expr<'a>) {
        let ExprKind::Spawn(s) = &value.kind else {
            return;
        };
        let Spawn { kind, pool, .. } = &**s;
        let kind = kind.map_or("", |k| k.text);
        let reason =
            crate::optional_judge::spawn_reason_of(self.decls.syms, kind, pool.map(|p| p.text));
        if let Some(slot) = self.binder_slot(id) {
            self.frame.spawned.insert(slot, reason);
        }
    }

    /// Notes an `if` that is an early exit on `b == none` (early_exit.rs),
    /// for the remedies of the accesses after it in its block.
    #[inline(never)]
    pub(super) fn note_early_exit(
        &mut self,
        branches: &[Branch<'a>],
        else_block: Option<&Block<'a>>,
    ) {
        let ([b], None) = (branches, else_block) else {
            return;
        };
        let [Clause::Test(e)] = b.clauses.as_slice() else {
            return;
        };
        let ExprKind::Binary(BinOp::Eq, l, r) = &e.kind else {
            return;
        };
        let none = |x: &Expr<'_>| matches!(x.kind, ExprKind::Lit(LitKind::None, _));
        let subject = match (none(l), none(r)) {
            (false, true) => l,
            (true, false) => r,
            _ => return,
        };
        let ExprKind::Name(_) = subject.kind else {
            return;
        };
        let Some(&res) = self.names.by_origin.get(&subject.origin) else {
            return;
        };
        let Some(last) = b.block.stmts.last() else {
            return;
        };
        let leaves = match &last.kind {
            StmtKind::Return(_) | StmtKind::Break | StmtKind::Continue => true,
            StmtKind::Kill(None) => true,
            StmtKind::Kill(Some(e)) => matches!(e.kind, ExprKind::Name("self")),
            StmtKind::Form { node, .. } => node.kind() == NodeKind::GotoStmt,
            _ => false,
        };
        if !leaves {
            return;
        }
        // Offered only where a `guard let` there would unwrap to the end
        // of the block around it (review rv66b F5).
        let Some(name) = self.binding_name(subject) else {
            return;
        };
        let at = e.origin.span.start as usize;
        if self.with_exit_index(e.origin, |ix| ix.guard_holds(at, name)) != Some(true) {
            return;
        }
        let only = (b.block.stmts.len() == 1).then(|| self.text(last.origin));
        let exit = crate::early_exit::exit_block(only);
        self.frame.exits.push((res, exit, b.block.origin.span.end));
    }

    /// The name `e` is, as written.
    fn binding_name(&self, e: &Expr<'a>) -> Option<&'a str> {
        match e.kind {
            ExprKind::Name(n) => Some(n),
            _ => None,
        }
    }

    /// Whether a value of type `t` (optional or not) outlives a wait: a
    /// kind no `kill` names, a protocol no conforming kind of which can be
    /// killed, or any value no `kill` reaches, as optional_waits.rs ▸
    /// outlives_waits reads today's types: the root `Actor`, which every
    /// kind conforms to and none lists, only where nothing can be killed
    /// (review rv67a F6).
    pub(super) fn outlives_waits(&self, t: &Type) -> bool {
        match t {
            Type::Optional(t) => self.outlives_waits(t),
            Type::Kind(_) => !self.killable.contains(&self.decls.name(t)),
            Type::Protocol(_) => {
                let p = self.decls.name(t);
                !self
                    .decls
                    .syms
                    .kinds
                    .iter()
                    .any(|(k, s)| s.conforms_to(&p) && self.killable.contains(*k))
            }
            _ => true,
        }
    }
}

/// Whether typed value `e` stands in a chain: a field after a `?.` link.
fn chained(e: &ldh_ir::ast::Expr) -> bool {
    use ldh_ir::ast::ExprKind as TK;
    let mut cur = e;
    loop {
        cur = match &cur.kind {
            TK::OptField { .. } | TK::OptAlive(_) | TK::ChainCall(_) => return true,
            TK::Field { base, .. } | TK::Index { base, .. } => base,
            _ => return false,
        };
    }
}
