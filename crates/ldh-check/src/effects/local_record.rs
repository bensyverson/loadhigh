//! What the walk records: each read and write, by where it lands
//! (storage.rs), as the body's facts and as its statement's events.

use ldh_syntax::ast::{Node, Place};

use super::Walker;
use crate::effects::facts::Target;
use crate::effects::site::{Event, StmtSite};
use crate::effects::storage::Storage;
use crate::effects::walk::id;
use crate::program::{NodeKey, Resolution};
use ldh_syntax::ast::StmtKind;

impl<'a> Walker<'_, 'a> {
    pub(super) fn resolution(&self, n: Node<'_>) -> Option<&Resolution> {
        self.program
            .resolutions
            .get(&NodeKey::of(self.body.file, n))
    }

    /// Starts the visit of `n`, reached through `frame`: a statement opens
    /// a site of its own.
    pub(super) fn enter(&mut self, n: Node<'a>, frame: super::Frame) {
        self.cur = frame;
        self.scope.set_it(frame.it);
        if StmtKind::of(n.kind()).is_some() {
            self.cur.stmt = Some(self.out.stmts.len());
            self.cur.cond = false;
            self.out.stmts.push(StmtSite {
                node: n,
                events: Vec::new(),
            });
        }
    }

    pub(super) fn event(&mut self, e: Event) {
        if let Some(s) = self.cur.stmt {
            self.out.stmts[s].events.push(e);
        }
    }

    pub(super) fn incomplete(&mut self) {
        self.out.complete = false;
        self.event(Event::Unknown);
    }

    /// Whether a write at `at` is an event: a statement's own write follows
    /// its expressions, so it is not an event before any call in them.
    fn writes_mid_statement(&self, at: Node<'a>) -> bool {
        self.cur
            .stmt
            .is_some_and(|s| id(self.out.stmts[s].node) != id(at))
    }

    pub(super) fn write(&mut self, t: Target, at: Node<'a>) {
        if let Target::Param(n) = &t
            && !self.forwarding
            && !self.out.param_writes.contains(n)
        {
            self.out.param_writes.push(n.clone());
        }
        if self.writes_mid_statement(at) {
            self.event(Event::Write(t.clone()));
        }
        if self.written.insert(t.clone()) {
            self.out.writes.push((t, at));
        }
    }

    pub(super) fn read(&mut self, t: Target) {
        self.event(Event::Read(t.clone()));
        if self.read.insert(t.clone()) {
            self.out.reads.push(t);
        }
    }

    pub(super) fn read_storage(&mut self, s: Storage) {
        match s {
            Storage::Target(t) => self.read(t),
            Storage::Local(n) => self.event(Event::ReadLocal(n)),
            Storage::Unknown => self.incomplete(),
        }
    }

    pub(super) fn write_storage(&mut self, s: Storage, at: Node<'a>) {
        match s {
            Storage::Target(t) => self.write(t, at),
            Storage::Local(n) if self.writes_mid_statement(at) => self.event(Event::WriteLocal(n)),
            Storage::Local(_) => {}
            Storage::Unknown => self.incomplete(),
        }
    }

    /// A write at `at` to `place` (its source text) that lands where the
    /// facts cannot name: incomplete, and kept, so a rule that needs the
    /// absence of a write (D-FN-IMPURE) still sees one.
    pub(super) fn unplaced(&mut self, at: Node<'a>, place: &'a str) {
        self.incomplete();
        self.out.unplaced.push((at, place));
    }

    /// Written place `p`, written at `at`: the references it goes through
    /// are read now, before anything after them in the statement, and
    /// where it lands is returned.
    pub(super) fn place_write(&mut self, p: Place<'a>, at: Node<'a>) -> Storage {
        let (to, through) = self.scope.place(p);
        self.land(to.clone(), through, at, p.0.text());
        to
    }

    /// A write at `at` that reads `through` to land at `to`; `text` names
    /// the place written.
    pub(super) fn land(&mut self, to: Storage, through: Vec<Storage>, at: Node<'a>, text: &'a str) {
        for s in through {
            self.read_storage(s);
        }
        match to {
            Storage::Unknown => self.unplaced(at, text),
            to => self.write_storage(to, at),
        }
    }
}
