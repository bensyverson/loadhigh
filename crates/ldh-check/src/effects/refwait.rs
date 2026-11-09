//! D-REF-ACROSS-WAIT (03 ▸ Actor references): a non-optional reference to
//! a kind that can be killed may not be used after a wait it was held
//! across. A kind can be killed when some `kill` names it (or a protocol
//! it conforms to). The other way a kind is killed, a spawn from a
//! streamed map's legend, needs the map's size against the screen, which
//! the asset stage gives; until then it is a missed check.

use std::collections::HashMap;

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Block, Node, PatternShape, Stmt, StmtKind};

use super::body::Body;
use super::callables::{Context, head};
use super::local::{Killed, Local};
use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::ty::Ty;

/// Each killable kind, with the file and offset of a `kill` of it.
pub(crate) type Killable = HashMap<String, (usize, usize)>;

pub(crate) fn killable(
    program: &CheckedProgram<'_>,
    bodies: &[Body<'_>],
    locals: &[Local<'_>],
) -> Killable {
    let mut out = Killable::new();
    for (b, l) in bodies.iter().zip(locals) {
        for (k, n) in &l.kills {
            let kinds: Vec<&str> = match k {
                Killed::Kind(k) => vec![k.as_str()],
                Killed::Protocol(p) => program
                    .symbols
                    .kinds
                    .iter()
                    .filter(|(_, s)| s.conforms.contains(&p.as_str()))
                    .map(|(k, _)| *k)
                    .collect(),
            };
            for k in kinds {
                out.entry(k.to_owned()).or_insert((b.file, n.range().0));
            }
        }
    }
    out
}

pub(crate) fn check(
    program: &CheckedProgram<'_>,
    body: &Body<'_>,
    ctx: &Context<'_, '_>,
    killable: &Killable,
) -> Vec<Diagnostic> {
    let mut w = Held {
        program,
        body,
        ctx,
        killable,
        live: Vec::new(),
        reported: Vec::new(),
        out: Vec::new(),
    };
    if let Some(c) = program
        .symbols
        .callables
        .get(body.name)
        .filter(|_| body.kind == super::body::BodyKind::Task)
    {
        for p in &c.params {
            w.bind(p.name, &p.ty);
        }
    }
    w.stmts(&body.stmts);
    w.out
}

/// A local holding a killable reference: its name, kind, and the wait it
/// was last held across (its text and offset), if any.
struct Ref<'a> {
    name: &'a str,
    kind: String,
    across: Option<(String, usize)>,
}

struct Held<'c, 'a> {
    program: &'c CheckedProgram<'a>,
    body: &'c Body<'a>,
    ctx: &'c Context<'c, 'a>,
    killable: &'c Killable,
    live: Vec<Ref<'a>>,
    reported: Vec<&'a str>,
    out: Vec<Diagnostic>,
}

impl<'a> Held<'_, 'a> {
    fn bind(&mut self, name: &'a str, ty: &Ty) {
        self.live.retain(|r| r.name != name);
        if let Ty::Kind(k) = ty
            && self.killable.contains_key(k)
        {
            self.live.push(Ref {
                name,
                kind: k.clone(),
                across: None,
            });
        }
    }

    fn stmts(&mut self, stmts: &[Stmt<'a>]) {
        let depth = self.live.len();
        for s in stmts {
            self.stmt(*s);
        }
        // Bindings made in the block end with it; the held state of outer
        // ones carries on.
        self.live.truncate(depth.min(self.live.len()));
    }

    fn stmt(&mut self, s: Stmt<'a>) {
        let n = s.syntax();
        let blocks: Vec<Block<'a>> = s.blocks().collect();
        if s.kind() == StmtKind::Wait {
            // `wait until c` evaluates c across the wait.
            self.held_across(n);
            self.uses(n);
        } else if !blocks.is_empty() {
            self.uses(n);
            let looping = matches!(
                s.kind(),
                StmtKind::Loop | StmtKind::While | StmtKind::Repeat | StmtKind::For
            );
            // A loop's body twice, so a use early in it sees a wait late
            // in it.
            for _ in 0..if looping { 2 } else { 1 } {
                for b in &blocks {
                    self.stmts(&b.stmts().collect::<Vec<_>>());
                }
            }
            if let Stmt::Match(m) = s {
                for arm in m.arms() {
                    if let Some(b) = arm.block() {
                        self.stmts(&b.stmts().collect::<Vec<_>>());
                    }
                }
            }
            if s.kind() == StmtKind::Cut {
                self.held_across(n);
            }
        } else if self.waits(n) {
            self.uses(n);
            self.held_across(n);
        } else {
            self.uses(n);
        }
        if let Stmt::Let(l) = s
            && let Some(p) = l.pattern()
            && let PatternShape::Path { path, subs: None } = p.shape()
            && let [name] = path.as_slice()
            && let Some(v) = l.value()
        {
            let ty = self
                .program
                .expr_types
                .get(&NodeKey::of(self.body.file, v.syntax()));
            let ty = match (ty, l.else_block()) {
                (Some(Ty::Optional(inner)), Some(_)) => (**inner).clone(),
                (Some(t), _) => t.clone(),
                (None, _) => Ty::Unknown,
            };
            self.bind(name.text, &ty);
        }
    }

    /// Whether statement `n` waits: a primitive wait or an await of a
    /// callable that can.
    fn waits(&self, n: Node<'a>) -> bool {
        let wait_kind = |k: NodeKind| {
            matches!(
                k,
                NodeKind::WaitStmt | NodeKind::YieldStmt | NodeKind::CutStmt
            )
        };
        if wait_kind(n.kind()) {
            return true;
        }
        n.node.descendants().into_iter().any(|d| {
            wait_kind(d.kind)
                || (d.kind == NodeKind::WaitExpr && {
                    let w = Node::new(d, n.source);
                    match w.child(NodeKind::Place).and_then(|p| p.words().next()) {
                        Some(name) => self
                            .ctx
                            .callable(name.text)
                            .is_none_or(|e| e.waits != super::facts::Waits::Never),
                        None => true,
                    }
                })
        })
    }

    fn held_across(&mut self, n: Node<'a>) {
        let text = head(n.text());
        let at = n.range().0;
        for r in &mut self.live {
            r.across = Some((text.clone(), at));
        }
    }

    /// Reports each use, in statement `n` outside its blocks, of a
    /// reference held across a wait.
    fn uses(&mut self, n: Node<'a>) {
        let mut nodes = Vec::new();
        outside_blocks(n, &mut nodes);
        for d in nodes {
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
            let Some(r) = self.live.iter().find(|r| r.name == name.text) else {
                continue;
            };
            let Some((wait, wait_at)) = &r.across else {
                continue;
            };
            if self.reported.contains(&r.name) {
                continue;
            }
            let (kfile, koff) = self.killable[&r.kind];
            let site = if kfile == self.body.file {
                format!(":{}", self.body.line(koff))
            } else {
                let p = &self.program.files[kfile];
                format!("{}:{}", p.file_name(), p.span(koff, koff).line)
            };
            let wait = format!("{wait} (:{})", self.body.line(*wait_at));
            let (name, kind) = (r.name, r.kind.clone());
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

/// `n`'s descendants outside its blocks, in source order.
fn outside_blocks<'a>(n: Node<'a>, out: &mut Vec<Node<'a>>) {
    for c in n.children() {
        if c.kind() != NodeKind::Block {
            out.push(c);
            outside_blocks(c, out);
        }
    }
}
