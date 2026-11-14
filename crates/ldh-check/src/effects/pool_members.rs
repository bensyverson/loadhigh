//! Which kills in a callee taking `pool Actor` kill a member of that pool
//! (03 ▸ Pool parameters, Revision 139; review rv68b F1): a `for` binder
//! over the parameter (`for b in xs`, `for (i, b) in xs`), the pool's
//! `first` or an element of it (`xs.first`, `xs[i]`, unwrapped or not), or
//! a `let` of one of those. Such a kill is attributed to the pools passed
//! (pool_kills.rs); a kill of any other `Actor` can kill any kind
//! (refwait.rs ▸ killable).
//!
//! Flow-insensitive, as scope.rs is: a local holds a member only when
//! every binding of its name in the body binds one, so shadowing can only
//! make a member's kill a kill of every kind, never the reverse. A `var`
//! is never one, since it may be assigned anything after.

use std::collections::HashSet;

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Expr, LetClause, Node, PatternShape, Stmt};

use super::body::{Body, BodyKind};
use super::pool_kills::ROOT_PROTOCOL;
use super::walk::{NodeId, id, preorder};
use crate::operand_ifs::unparen;
use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::ty::Ty;

/// What a binding binds its name to.
#[derive(Clone, Copy)]
enum Source<'a> {
    /// A member of a `pool Actor` parameter.
    Member,
    /// Whatever the local named holds.
    Alias(&'a str),
    /// Anything else.
    Other,
}

/// The `pool Actor` parameters of one body and the locals that hold a
/// member of one.
pub(super) struct Members<'p, 'a> {
    program: &'p CheckedProgram<'a>,
    file: usize,
    pools: Vec<&'a str>,
    locals: HashSet<&'a str>,
}

impl<'p, 'a> Members<'p, 'a> {
    /// The members of body `b`: none unless it is a proc or a task with a
    /// `pool Actor` parameter.
    pub(super) fn of(program: &'p CheckedProgram<'a>, b: &Body<'a>) -> Self {
        let pools = match (b.kind, program.symbols.callable(b.name)) {
            (BodyKind::Proc | BodyKind::Task, Some(sig)) => sig
                .params
                .iter()
                .filter(|p| matches!(&p.ty, Ty::Array(e, None) if matches!(&**e, Ty::Protocol(r) if r == ROOT_PROTOCOL)))
                .map(|p| p.name)
                .collect(),
            _ => Vec::new(),
        };
        let mut m = Members {
            program,
            file: b.file,
            pools,
            locals: HashSet::new(),
        };
        if !m.pools.is_empty() {
            m.locals = m.member_locals(b);
        }
        m
    }

    /// Whether `kill` statement `n` kills a member of a `pool Actor`
    /// parameter.
    pub(super) fn killed(&self, n: Node<'a>) -> bool {
        if self.pools.is_empty() {
            return false;
        }
        match n
            .children()
            .next()
            .and_then(Expr::cast)
            .map(|e| self.source(e))
        {
            Some(Source::Member) => true,
            Some(Source::Alias(name)) => self.locals.contains(name),
            _ => false,
        }
    }

    fn resolution(&self, n: Node<'_>) -> Option<&Resolution> {
        self.program.resolutions.get(&NodeKey::of(self.file, n))
    }

    /// Whether `e` names a `pool Actor` parameter.
    fn is_pool(&self, e: Expr<'a>) -> bool {
        match unparen(e) {
            Expr::Name(n) => {
                matches!(self.resolution(n.0), Some(Resolution::Param))
                    && n.name().is_some_and(|w| self.pools.contains(&w.text))
            }
            _ => false,
        }
    }

    /// What value `e` is: a member, a local, or anything else.
    fn source(&self, e: Expr<'a>) -> Source<'a> {
        match unparen(e) {
            Expr::Index(i) if i.base().is_some_and(|b| self.is_pool(b)) => Source::Member,
            Expr::Field(f)
                if f.name().is_some_and(|w| w.text == "first")
                    && f.base().is_some_and(|b| self.is_pool(b)) =>
            {
                Source::Member
            }
            Expr::Name(n) if matches!(self.resolution(n.0), Some(Resolution::Local)) => {
                n.name().map_or(Source::Other, |w| Source::Alias(w.text))
            }
            _ => Source::Other,
        }
    }

    /// The locals every binding of which, in body `b`, binds a member.
    fn member_locals(&self, b: &Body<'a>) -> HashSet<&'a str> {
        let mut binds: Vec<(&'a str, Source<'a>)> = Vec::new();
        let mut read: HashSet<NodeId> = HashSet::new();
        for st in &b.stmts {
            for d in preorder(st.syntax(), |_| true) {
                self.binding(d, &mut binds, &mut read);
            }
        }
        // The least fixed point: a local is a member once every binding of
        // it is a member or a local already found one.
        let mut members = HashSet::new();
        loop {
            let names: HashSet<&str> = binds.iter().map(|(n, _)| *n).collect();
            let found: Vec<&str> = names
                .into_iter()
                .filter(|n| !members.contains(n))
                .filter(|n| {
                    binds.iter().filter(|(m, _)| m == n).all(|(_, s)| match s {
                        Source::Member => true,
                        Source::Alias(a) => members.contains(a),
                        Source::Other => false,
                    })
                })
                .collect();
            if found.is_empty() {
                return members;
            }
            members.extend(found);
        }
    }

    /// The bindings node `d` makes, each pattern it reads marked `read`; a
    /// pattern no rule reads binds each of its words to anything.
    fn binding(
        &self,
        d: Node<'a>,
        binds: &mut Vec<(&'a str, Source<'a>)>,
        read: &mut HashSet<NodeId>,
    ) {
        let (pattern, src, over_pool) = match Stmt::cast(d) {
            Some(Stmt::For(f)) => {
                let pool = f.iterable().is_some_and(|e| self.is_pool(e));
                let src = if pool { Source::Member } else { Source::Other };
                (f.pattern(), src, true)
            }
            Some(Stmt::Let(l)) => (l.pattern(), self.value(l.value()), false),
            Some(Stmt::Var(v)) => {
                if let Some(n) = v.name() {
                    binds.push((n.text, Source::Other));
                }
                return;
            }
            _ => match LetClause::cast(d) {
                Some(c) => (c.pattern(), self.value(c.value()), false),
                None => {
                    if d.kind() == NodeKind::Pattern && !read.contains(&id(d)) {
                        others(d, binds);
                    }
                    return;
                }
            },
        };
        let Some(p) = pattern else { return };
        read.insert(id(p.0));
        match (p.shape(), over_pool) {
            (PatternShape::Path { path, subs: None }, _) if path.len() == 1 => {
                binds.push((path[0].text, src));
            }
            // `for (i, b) in xs`: the index, then the member.
            (PatternShape::Tuple(subs), true) if subs.len() == 2 => {
                for (s, src) in subs.iter().zip([Source::Other, src]) {
                    read.insert(id(s.0));
                    match s.shape() {
                        PatternShape::Path { path, subs: None } if path.len() == 1 => {
                            binds.push((path[0].text, src));
                        }
                        _ => others(s.0, binds),
                    }
                }
            }
            _ => others(p.0, binds),
        }
    }

    fn value(&self, e: Option<Expr<'a>>) -> Source<'a> {
        e.map_or(Source::Other, |e| self.source(e))
    }
}

/// Binds every word under pattern node `p` to anything.
fn others<'a>(p: Node<'a>, binds: &mut Vec<(&'a str, Source<'a>)>) {
    for n in preorder(p, |_| true) {
        for w in n.words() {
            binds.push((w.text, Source::Other));
        }
    }
}
