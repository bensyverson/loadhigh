//! One body's own effects, before its callees': the places it writes and
//! reads, its primitive waits, the calls it makes and the kinds it kills.

use std::collections::{HashMap, HashSet};

use ldh_syntax::ast::{Node, Place, StmtKind};
use ldh_syntax::{NodeKind, TokenKind};

use super::body::Body;
use super::calls::{Call, Callee};
use super::facts::{Device, Target, Waits};
use super::names;
use super::site::{CallPos, Event, Site, StmtSite};
use super::walk::{NodeId, id};
use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::symbols::Def;

/// A primitive wait (a wait statement, `yield`, `cut`, `text` in a
/// variable font, or an awaited built-in): where, what it is, and how it
/// counts.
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
    /// Each awaited call's index in `calls`, by its node.
    pub awaited: HashMap<NodeId, usize>,
    pub kills: Vec<(Killed, Node<'a>)>,
    pub complete: bool,
    /// Every statement of the body, for the calls' sites.
    pub stmts: Vec<StmtSite<'a>>,
    /// The nodes of `waits`, so a later pass asks whether a statement is a
    /// primitive wait from the same record.
    wait_nodes: HashSet<NodeId>,
}

impl Local<'_> {
    /// Whether `n` is one of the body's primitive waits.
    pub fn primitive_wait(&self, n: Node<'_>) -> bool {
        self.wait_nodes.contains(&id(n))
    }
}

/// How the walk reaches a node: the position a call there would take, its
/// innermost statement, and whether it runs conditionally within it.
#[derive(Clone, Copy)]
struct Frame {
    pos: CallPos,
    stmt: Option<usize>,
    cond: bool,
}

/// `variable_fonts` names the fonts declared `variable`, whose `text` is a
/// primitive wait (04 §7 ▸ Fonts in text).
pub(crate) fn local<'a>(
    program: &CheckedProgram<'a>,
    body: &Body<'a>,
    variable_fonts: &HashSet<&str>,
) -> Local<'a> {
    let top = Frame {
        pos: CallPos::Whole,
        stmt: None,
        cond: false,
    };
    let mut w = Walker {
        program,
        body,
        variable_fonts,
        out: Local {
            complete: true,
            ..Local::default()
        },
        queued: Vec::new(),
        written: HashSet::new(),
        read: HashSet::new(),
        cur: top,
    };
    // An explicit stack rather than recursion, so an expression as deep as
    // the parser allows costs no call stack. Each visit queues its
    // children in source order; they go on the stack reversed, so the walk
    // stays in source order.
    let mut stack: Vec<(Node<'a>, Frame)> =
        body.stmts.iter().rev().map(|s| (s.syntax(), top)).collect();
    while let Some((n, frame)) = stack.pop() {
        w.enter(n, frame);
        w.visit(n);
        stack.extend(w.queued.drain(..).rev());
    }
    w.out
}

struct Walker<'p, 'a> {
    program: &'p CheckedProgram<'a>,
    body: &'p Body<'a>,
    variable_fonts: &'p HashSet<&'p str>,
    out: Local<'a>,
    /// The children the current visit leaves for the walk, in order.
    queued: Vec<(Node<'a>, Frame)>,
    /// The targets in `out.writes` and `out.reads`, for a linear walk.
    written: HashSet<Target>,
    read: HashSet<Target>,
    /// The frame of the node being visited.
    cur: Frame,
}

impl<'a> Walker<'_, 'a> {
    fn resolution(&self, n: Node<'_>) -> Option<&Resolution> {
        self.program
            .resolutions
            .get(&NodeKey::of(self.body.file, n))
    }

    /// Starts the visit of `n`, reached through `frame`: a statement opens
    /// a site of its own.
    fn enter(&mut self, n: Node<'a>, frame: Frame) {
        self.cur = frame;
        if StmtKind::of(n.kind()).is_some() {
            self.cur.stmt = Some(self.out.stmts.len());
            self.cur.cond = false;
            self.out.stmts.push(StmtSite {
                node: n,
                events: Vec::new(),
            });
        }
    }

    fn event(&mut self, e: Event) {
        if let Some(s) = self.cur.stmt {
            self.out.stmts[s].events.push(e);
        }
    }

    fn incomplete(&mut self) {
        self.out.complete = false;
        self.event(Event::Unknown);
    }

    fn write(&mut self, t: Target, at: Node<'a>) {
        // A statement's own write follows its expressions, so it is not an
        // event before any call in them.
        if self
            .cur
            .stmt
            .is_some_and(|s| id(self.out.stmts[s].node) != id(at))
        {
            self.event(Event::Write(t.clone()));
        }
        if self.written.insert(t.clone()) {
            self.out.writes.push((t, at));
        }
    }

    fn read(&mut self, t: Target) {
        self.event(Event::Read(t.clone()));
        if self.read.insert(t.clone()) {
            self.out.reads.push(t);
        }
    }

    /// Queues child `c` of the node being visited at position `pos`.
    fn queue(&mut self, c: Node<'a>, pos: CallPos, cond: bool) {
        let pos = if c.kind() == NodeKind::Block {
            CallPos::Whole
        } else {
            pos
        };
        let cond = self.cur.cond || cond;
        self.queued.push((
            c,
            Frame {
                pos,
                cond,
                ..self.cur
            },
        ));
    }

    fn children(&mut self, n: Node<'a>, pos: CallPos) {
        use NodeKind as N;
        // A condition evaluated each iteration or tick, and evaluation that
        // depends on a value, run when or as often as the statement does
        // not.
        let cond = match n.kind() {
            N::WhileStmt | N::WaitStmt | N::IfExpr | N::Arm => true,
            N::BinExpr => n.has_token(TokenKind::AmpAmp) || n.has_token(TokenKind::PipePipe),
            _ => false,
        };
        let last = n.children().count().saturating_sub(1);
        let mut past_block = false;
        for (i, c) in n.children().enumerate() {
            let p = match n.kind() {
                N::Block => CallPos::Whole,
                // The arm's expression, after its pattern and guard.
                N::Arm if i == last && i > 0 => CallPos::Arm,
                _ => pos,
            };
            // Past an if statement's first block, a condition is an `else
            // if`'s, evaluated only when the branches before it fail.
            let else_if = n.kind() == N::IfStmt && past_block;
            past_block |= c.kind() == N::Block;
            self.queue(c, p, cond || else_if);
        }
    }

    fn visit(&mut self, n: Node<'a>) {
        use NodeKind as N;
        let pos = self.cur.pos;
        match n.kind() {
            N::CallStmt => {
                if let Some(p) = n.child(N::Place) {
                    self.place_call(n, Place(p), None, CallPos::Whole);
                }
                self.args(n);
            }
            N::CallExpr => {
                let callee = n.children().next();
                match callee {
                    Some(c) if c.kind() == N::NameRef => {
                        let name = c.words().next().map_or("", |w| w.text);
                        let kind = self.callee_of(c, name);
                        self.call(name, kind, n, None, pos);
                    }
                    Some(_) => self.incomplete(),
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
                        self.place_call(w, Place(p), kw, CallPos::Whole);
                    } else if let Some(word) = w.words().next() {
                        self.builtin(word.text, w, true);
                    }
                    self.args(w);
                    for c in w.children().filter(|c| c.kind() != N::Args) {
                        self.queue(c, CallPos::Inner, false);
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
                self.children(n, CallPos::Inner);
            }
            N::YieldStmt => self.wait(n, Waits::Untimed),
            N::CutStmt => {
                // A cut's timeline counts ticks (04 ▸ 7), so its trail has a
                // timer (rulings ▸ Twenty-fifth round 8).
                self.wait(n, Waits::Timed);
                self.children(n, CallPos::Inner);
            }
            N::Assign => {
                if let Some(p) = n.child(N::Place) {
                    if let Some(t) = self.place_target(Place(p)) {
                        self.write(t, n);
                    }
                    self.children(p, CallPos::Inner);
                }
                for c in n.children().filter(|c| c.kind() != N::Place) {
                    self.queue(c, CallPos::Whole, false);
                }
            }
            N::LetStmt | N::VarStmt => self.children(n, CallPos::Whole),
            N::PlayStmt => self.device(Device::Sound, n),
            N::MusicStmt => self.device(Device::Music, n),
            N::TextStmt => {
                // A variable font draws over ticks (04 §7 ▸ Fonts in text);
                // `speed N` counts them, and without it the game's typing
                // speed does.
                if self
                    .text_font(n)
                    .is_some_and(|f| self.variable_fonts.contains(f))
                {
                    self.wait(n, Waits::Timed);
                }
                self.device(Device::Background, n)
            }
            N::SpawnStmt | N::SpawnExpr => self.device(Device::Actors, n),
            N::EmitStmt => self.device(Device::Events, n),
            N::GotoStmt => self.device(Device::Scene, n),
            N::AnimStmt => {
                self.write(Target::OwnField("anim".to_owned()), n);
                self.children(n, CallPos::Inner);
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
                    Some(Resolution::Local | Resolution::Param) => self.event(Event::ReadLocal),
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
                self.children(n, CallPos::Inner);
            }
            _ => self.children(n, CallPos::Inner),
        }
    }

    fn args(&mut self, call: Node<'a>) {
        if let Some(args) = call.child(NodeKind::Args) {
            self.children(args, CallPos::Inner);
        }
    }

    fn device(&mut self, d: Device, n: Node<'a>) {
        self.write(Target::Device(d), n);
        self.children(n, CallPos::Inner);
    }

    fn wait(&mut self, n: Node<'a>, waits: Waits) {
        self.out.wait_nodes.insert(id(n));
        self.out.waits.push(Wait { node: n, waits });
    }

    /// The font a `text` statement names, the word after `font`; None for
    /// the game font, which is fixed.
    fn text_font(&self, n: Node<'a>) -> Option<&'a str> {
        let mut words = n.words().skip_while(|w| w.text != "font");
        words.next()?;
        words.next().map(|w| w.text)
    }

    fn kill(&mut self, n: Node<'a>) {
        if let Some(k) = names::killed(self.program, self.body, n) {
            self.out.kills.push((k, n));
        }
    }

    fn place_target(&self, p: Place<'a>) -> Option<Target> {
        names::place_target(self.program, self.body.file, p)
    }

    fn callee_of(&self, at: Node<'_>, name: &str) -> Callee {
        names::callee_of(self.program, self.body.file, at, name)
    }

    fn place_call(
        &mut self,
        node: Node<'a>,
        p: Place<'a>,
        await_kw: Option<(usize, usize)>,
        pos: CallPos,
    ) {
        let Some(base) = p.base() else { return };
        if !p.segments().is_empty() {
            // `grid.step(…)`: a module member, whose facts are unknown.
            self.call(base.text, Callee::Unknown, node, await_kw, pos);
            return;
        }
        let kind = self.callee_of(p.0, base.text);
        self.call(base.text, kind, node, await_kw, pos);
    }

    fn call(
        &mut self,
        name: &'a str,
        callee: Callee,
        node: Node<'a>,
        await_kw: Option<(usize, usize)>,
        pos: CallPos,
    ) {
        let site = Site {
            stmt: self.cur.stmt,
            cond: self.cur.cond,
            before: self.cur.stmt.map_or(0, |s| self.out.stmts[s].events.len()),
        };
        let index = self.out.calls.len();
        self.event(Event::Call(index));
        match callee {
            Callee::Builtin => self.builtin(name, node, await_kw.is_some()),
            Callee::Unknown => self.out.complete = false,
            Callee::User(_) => {}
        }
        if await_kw.is_some() {
            self.out.awaited.insert(id(node), index);
        }
        self.out.calls.push(Call {
            name,
            callee,
            node,
            await_kw,
            pos,
            site,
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
                self.incomplete()
            }
            _ => {}
        }
    }
}
