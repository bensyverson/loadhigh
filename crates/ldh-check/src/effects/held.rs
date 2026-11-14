//! The references D-REF-ACROSS-WAIT tracks through a body: a stack of
//! bindings in scope, and the report at a use of one held across a wait.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::Node;

use super::body::Body;
use super::callables::head;
use super::refwait::Killable;
use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::symbols::Def;
use crate::ty::Ty;

/// A binding in scope. One that holds no killable reference is kept too,
/// so an inner shadow hides the outer binding only while it is in scope.
pub(crate) struct Ref<'a> {
    pub name: &'a str,
    /// The kind or protocol the reference names, and the file and offset
    /// of a `kill` that can kill it; None for any other binding.
    pub killable: Option<(String, (usize, usize))>,
    /// The wait it was last held across (its text and offset), if any.
    pub across: Option<(String, usize)>,
}

/// The held state of every binding in scope, in order, which a branch
/// starts from and the join after the branches merges.
pub(crate) type Held = Vec<Option<(String, usize)>>;

pub(crate) struct Scope<'c, 'a> {
    pub program: &'c CheckedProgram<'a>,
    pub body: &'c Body<'a>,
    pub killable: &'c Killable,
    pub live: Vec<Ref<'a>>,
    reported: Vec<&'a str>,
    pub out: Vec<Diagnostic>,
    /// Every use of a reference held across a wait, reported or not: no
    /// rule may say there that it is known to exist (review rv26 F5).
    pub stale: Vec<NodeKey>,
}

impl<'c, 'a> Scope<'c, 'a> {
    pub fn new(
        program: &'c CheckedProgram<'a>,
        body: &'c Body<'a>,
        killable: &'c Killable,
    ) -> Self {
        Scope {
            program,
            body,
            killable,
            live: Vec::new(),
            reported: Vec::new(),
            out: Vec::new(),
            stale: Vec::new(),
        }
    }

    /// Binds `name` to a value of type `ty`, shadowing any outer binding.
    pub fn bind(&mut self, name: &'a str, ty: &Ty) {
        let killable = match ty {
            Ty::Kind(k) => self.killable.get(k).map(|site| (k.clone(), *site)),
            // A protocol reference can be killed when a kind conforming to
            // it can (any kind, for the root `Actor`).
            Ty::Protocol(p) => self
                .program
                .symbols
                .kinds
                .iter()
                .filter(|(_, s)| s.conforms_to(p))
                .filter_map(|(k, _)| self.killable.get(*k))
                .min()
                .map(|site| (p.clone(), *site)),
            _ => None,
        };
        self.live.push(Ref {
            name,
            killable,
            across: None,
        });
    }

    /// The type of a kind or protocol named `name`.
    pub fn named_ty(&self, name: &str) -> Ty {
        match self.program.symbols.def(name) {
            Some(Def::Kind) => Ty::Kind(name.to_owned()),
            Some(Def::Protocol) => Ty::Protocol(name.to_owned()),
            _ => Ty::Unknown,
        }
    }

    pub fn held(&self) -> Held {
        self.live.iter().map(|r| r.across.clone()).collect()
    }

    pub fn set_held(&mut self, held: &Held) {
        for (r, h) in self.live.iter_mut().zip(held) {
            r.across = h.clone();
        }
    }

    /// Every binding in scope is now held across the wait `n`.
    pub fn held_across(&mut self, n: Node<'a>) {
        let text = head(n.text());
        let at = n.range().0;
        for r in &mut self.live {
            r.across = Some((text.clone(), at));
        }
    }

    /// Reports each use, in `n` (a statement, or a part of one) outside its
    /// blocks, of a reference held across a wait.
    pub fn uses(&mut self, n: Node<'a>) {
        for d in std::iter::once(n).chain(super::walk::outside_blocks(n)) {
            if !matches!(d.kind(), NodeKind::NameRef | NodeKind::Place) {
                continue;
            }
            let Some(name) = d.words().next() else {
                continue;
            };
            let key = NodeKey::of(self.body.file, d);
            if !matches!(
                self.program.resolutions.get(&key),
                Some(Resolution::Local | Resolution::Param)
            ) {
                continue;
            }
            let Some(r) = self.live.iter().rev().find(|r| r.name == name.text) else {
                continue;
            };
            let (Some((kind, (kfile, koff))), Some((wait, wait_at))) = (&r.killable, &r.across)
            else {
                continue;
            };
            self.stale.push(key);
            if self.reported.contains(&r.name) {
                continue;
            }
            let site = if *kfile == self.body.file {
                format!(":{}", self.body.line(*koff))
            } else {
                let p = &self.program.files[*kfile];
                format!("{}:{}", p.file_name(), p.span(*koff, *koff).line)
            };
            let wait = format!("{wait} (:{})", self.body.line(*wait_at));
            let (name, kind) = (r.name, kind.clone());
            self.reported.push(name);
            let diag = self.body.at(
                Code::RefAcrossWait,
                d,
                &[
                    ("name", name),
                    ("kind", &kind),
                    ("wait", &wait),
                    ("site", &site),
                ],
            );
            self.out.push(diag);
        }
    }
}
