//! One body's own effects, before its callees': the places it writes and
//! reads, its primitive waits, the calls it makes and the kinds it kills.

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Node, Place};

use super::body::Body;
use super::facts::{Device, Target, Waits};
use crate::builtins;
use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::symbols::Def;
use crate::ty::Ty;

/// What a call's callee is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Callee {
    /// A declared `fn`, `proc` or `task`.
    User(Def),
    /// A callable the language supplies.
    Builtin,
    /// A `std` module member or a name the checker does not type yet.
    Unknown,
}

/// A call in a body.
#[derive(Clone, Copy)]
pub(crate) struct Call<'a> {
    pub name: &'a str,
    pub callee: Callee,
    /// The call: a call statement, a call expression or a wait form.
    pub node: Node<'a>,
    /// The `await` keyword, when the call is awaited.
    pub await_kw: Option<(usize, usize)>,
    /// Inside an expression: not a statement, nor the whole right-hand
    /// side of a `let`, `var` or assignment.
    pub in_expr: bool,
}

/// A primitive wait (a wait statement, `yield`, `cut`, or an awaited
/// built-in): where, what it is, and how it counts.
#[derive(Clone, Copy)]
pub(crate) struct Wait<'a> {
    pub node: Node<'a>,
    pub waits: Waits,
}

/// What a `kill` kills.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Killed {
    Kind(String),
    Protocol(String),
}

#[derive(Default)]
pub(crate) struct Local<'a> {
    pub writes: Vec<(Target, Node<'a>)>,
    pub reads: Vec<Target>,
    pub waits: Vec<Wait<'a>>,
    pub calls: Vec<Call<'a>>,
    pub kills: Vec<(Killed, Node<'a>)>,
    pub complete: bool,
}

/// Where a node sits, for whether a call in it is inside an expression.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pos {
    /// A statement, or the whole value of a `let`, `var` or assignment.
    Whole,
    Inner,
}

pub(crate) fn local<'a>(program: &CheckedProgram<'a>, body: &Body<'a>) -> Local<'a> {
    let mut w = Walker {
        program,
        body,
        out: Local {
            complete: true,
            ..Local::default()
        },
        queued: Vec::new(),
    };
    // An explicit stack rather than recursion, so an expression as deep as
    // the parser allows costs no call stack. Each visit queues its
    // children in source order; they go on the stack reversed, so the walk
    // stays in source order.
    let mut stack: Vec<(Node<'a>, Pos)> = body
        .stmts
        .iter()
        .rev()
        .map(|s| (s.syntax(), Pos::Whole))
        .collect();
    while let Some((n, pos)) = stack.pop() {
        w.visit(n, pos);
        stack.extend(w.queued.drain(..).rev());
    }
    w.out
}

struct Walker<'p, 'a> {
    program: &'p CheckedProgram<'a>,
    body: &'p Body<'a>,
    out: Local<'a>,
    /// The children the current visit leaves for the walk, in order.
    queued: Vec<(Node<'a>, Pos)>,
}

impl<'a> Walker<'_, 'a> {
    fn resolution(&self, n: Node<'_>) -> Option<&Resolution> {
        self.program
            .resolutions
            .get(&NodeKey::of(self.body.file, n))
    }

    fn write(&mut self, t: Target, at: Node<'a>) {
        if !self.out.writes.iter().any(|(w, _)| *w == t) {
            self.out.writes.push((t, at));
        }
    }

    fn read(&mut self, t: Target) {
        if !self.out.reads.contains(&t) {
            self.out.reads.push(t);
        }
    }

    fn children(&mut self, n: Node<'a>, pos: Pos) {
        for c in n.children() {
            let p = if c.kind() == NodeKind::Block || n.kind() == NodeKind::Block {
                Pos::Whole
            } else {
                pos
            };
            self.queued.push((c, p));
        }
    }

    fn visit(&mut self, n: Node<'a>, pos: Pos) {
        use NodeKind as N;
        match n.kind() {
            N::CallStmt => {
                if let Some(p) = n.child(N::Place) {
                    self.place_call(n, Place(p), None, false);
                }
                self.args(n);
            }
            N::CallExpr => {
                let callee = n.children().next();
                match callee {
                    Some(c) if c.kind() == N::NameRef => {
                        let name = c.words().next().map_or("", |w| w.text);
                        let kind = self.callee_of(c, name);
                        self.call(name, kind, n, None, pos == Pos::Inner);
                    }
                    Some(_) => self.out.complete = false,
                    None => {}
                }
                self.args(n);
            }
            N::AwaitStmt | N::AwaitExpr => {
                let kw = n
                    .tokens()
                    .find(|t| t.text(n.source) == "await")
                    .map(|t| (t.start, t.end()));
                if let Some(w) = n.child(N::WaitExpr) {
                    if let Some(p) = w.child(N::Place) {
                        self.place_call(w, Place(p), kw, false);
                    } else if let Some(word) = w.words().next() {
                        self.builtin(word.text, w, true);
                    }
                    self.args(w);
                    for c in w.children().filter(|c| c.kind() != N::Args) {
                        self.queued.push((c, Pos::Inner));
                    }
                }
            }
            N::WaitStmt => {
                let untimed = n
                    .tokens()
                    .any(|t| matches!(t.text(n.source), "until" | "press" | "release"));
                self.wait(
                    n,
                    if untimed {
                        Waits::Untimed
                    } else {
                        Waits::Timed
                    },
                );
                self.children(n, Pos::Inner);
            }
            N::YieldStmt => self.wait(n, Waits::Untimed),
            N::CutStmt => {
                // A cut's timeline counts ticks (04 ▸ 7), so its trail has a
                // timer (rulings ▸ Twenty-fifth round 8).
                self.wait(n, Waits::Timed);
                self.children(n, Pos::Inner);
            }
            N::Assign => {
                if let Some(p) = n.child(N::Place) {
                    if let Some(t) = self.place_target(Place(p)) {
                        self.write(t, n);
                    }
                    self.children(p, Pos::Inner);
                }
                for c in n.children().filter(|c| c.kind() != N::Place) {
                    self.queued.push((c, Pos::Whole));
                }
            }
            N::LetStmt | N::VarStmt => self.children(n, Pos::Whole),
            N::PlayStmt => self.device(Device::Sound, n),
            N::MusicStmt => self.device(Device::Music, n),
            N::TextStmt => self.device(Device::Background, n),
            N::SpawnStmt | N::SpawnExpr => self.device(Device::Actors, n),
            N::EmitStmt => self.device(Device::Events, n),
            N::GotoStmt => self.device(Device::Scene, n),
            N::AnimStmt => {
                self.write(Target::OwnField("anim".to_owned()), n);
                self.children(n, Pos::Inner);
            }
            N::KillStmt => {
                self.kill(n);
                self.device(Device::Actors, n);
            }
            N::NameRef => {
                let name = n.words().next().map_or("", |w| w.text);
                match self.resolution(n) {
                    Some(Resolution::Item(Def::Var)) => self.read(Target::Global(name.to_owned())),
                    Some(Resolution::OwnerField | Resolution::ActorField) => {
                        self.read(Target::OwnField(name.to_owned()))
                    }
                    _ => {}
                }
            }
            N::FieldExpr => {
                if let Some(base) = n.children().next()
                    && base.kind() == N::NameRef
                    && let Some(Resolution::Item(Def::Scene | Def::Kind)) = self.resolution(base)
                    && let (Some(owner), Some(field)) = (base.words().next(), n.words().next())
                {
                    self.read(Target::Field {
                        owner: owner.text.to_owned(),
                        field: field.text.to_owned(),
                    });
                }
                self.children(n, Pos::Inner);
            }
            _ => self.children(n, Pos::Inner),
        }
    }

    fn args(&mut self, call: Node<'a>) {
        if let Some(args) = call.child(NodeKind::Args) {
            self.children(args, Pos::Inner);
        }
    }

    fn device(&mut self, d: Device, n: Node<'a>) {
        self.write(Target::Device(d), n);
        self.children(n, Pos::Inner);
    }

    fn wait(&mut self, n: Node<'a>, waits: Waits) {
        self.out.waits.push(Wait { node: n, waits });
    }

    fn kill(&mut self, n: Node<'a>) {
        let killed = match n.children().next() {
            None => self.body.actor.map(|a| Killed::Kind(a.to_owned())),
            Some(target) => {
                let key = NodeKey::of(self.body.file, target);
                match self.program.expr_types.get(&key) {
                    Some(Ty::Kind(k)) => Some(Killed::Kind(k.clone())),
                    Some(Ty::Optional(inner)) => match &**inner {
                        Ty::Kind(k) => Some(Killed::Kind(k.clone())),
                        Ty::Protocol(p) => Some(Killed::Protocol(p.clone())),
                        _ => None,
                    },
                    Some(Ty::Protocol(p)) => Some(Killed::Protocol(p.clone())),
                    _ => None,
                }
            }
        };
        if let Some(k) = killed {
            self.out.kills.push((k, n));
        }
    }

    /// What a written place names beyond the body's locals.
    fn place_target(&self, p: Place<'a>) -> Option<Target> {
        let base = p.base()?.text;
        let first = p.segments().into_iter().find_map(|s| match s {
            ldh_syntax::ast::PlaceSeg::Field(f) => Some(f.text.to_owned()),
            ldh_syntax::ast::PlaceSeg::Index(_) => None,
        });
        Some(match self.resolution(p.0)? {
            Resolution::Local => return None,
            Resolution::Param => Target::Param(base.to_owned()),
            Resolution::OwnerField | Resolution::ActorField => Target::OwnField(base.to_owned()),
            Resolution::Item(Def::Var) => Target::Global(base.to_owned()),
            Resolution::Item(Def::Scene | Def::Kind) => Target::Field {
                owner: base.to_owned(),
                field: first?,
            },
            Resolution::Builtin if base == "self" => Target::OwnField(first?),
            Resolution::Builtin if base == "camera" => Target::Device(Device::Camera),
            _ => return None,
        })
    }

    fn callee_of(&self, at: Node<'_>, name: &str) -> Callee {
        match self.resolution(at) {
            Some(Resolution::Item(def)) if def.is_callable() => Callee::User(*def),
            Some(Resolution::Local | Resolution::Param | Resolution::OwnerField) => Callee::Unknown,
            _ if builtins::CALLABLES.contains(&name) => Callee::Builtin,
            _ => match self.program.symbols.def(name) {
                // A record constructor or a union variant: no effect.
                Some(Def::Record) => Callee::Builtin,
                Some(def) if def.is_callable() => Callee::User(def),
                _ if !self.program.symbols.payload_variants(name).is_empty() => Callee::Builtin,
                _ => Callee::Unknown,
            },
        }
    }

    fn place_call(
        &mut self,
        node: Node<'a>,
        p: Place<'a>,
        await_kw: Option<(usize, usize)>,
        in_expr: bool,
    ) {
        let Some(base) = p.base() else { return };
        if !p.segments().is_empty() {
            // `grid.step(…)`: a module member.
            self.out.complete = false;
            return;
        }
        let kind = self.callee_of(p.0, base.text);
        self.call(base.text, kind, node, await_kw, in_expr);
    }

    fn call(
        &mut self,
        name: &'a str,
        callee: Callee,
        node: Node<'a>,
        await_kw: Option<(usize, usize)>,
        in_expr: bool,
    ) {
        match callee {
            Callee::Builtin => self.builtin(name, node, await_kw.is_some()),
            Callee::Unknown => self.out.complete = false,
            Callee::User(_) => {}
        }
        self.out.calls.push(Call {
            name,
            callee,
            node,
            await_kw,
            in_expr,
        });
    }

    /// A built-in's effects (05 ▸ the standard library's core).
    fn builtin(&mut self, name: &str, at: Node<'a>, awaited: bool) {
        match name {
            "rand" => self.write(Target::Device(Device::Random), at),
            "settile" | "blit" | "clear" | "center" => {
                self.write(Target::Device(Device::Background), at)
            }
            "save" | "restore" => self.write(Target::Device(Device::Save), at),
            "fade" | "say" | "dialog" | "menu" => {
                self.write(Target::Device(Device::Background), at);
                if awaited {
                    // These draw or fade over counted ticks, so their trail
                    // has a timer (rulings ▸ Twenty-fifth round 8).
                    self.wait(at, Waits::Timed);
                }
            }
            // Provisional names from S4 (open question 19): their effects
            // are not designed.
            "use_raster" | "scx_on_line" | "set_bgp" | "rotate" | "angle_between" => {
                self.out.complete = false
            }
            _ => {}
        }
    }
}
