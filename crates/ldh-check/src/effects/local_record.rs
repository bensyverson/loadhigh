//! What the walk records: each read and write, by where it lands
//! (storage.rs), as the body's facts and as its statement's events.

use ldh_syntax::ast::{Node, Place};

use super::{Through, Walker};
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
        self.write_via(t, at, None);
    }

    /// A write of `t` at `at`, made through actor or pool parameter `via`
    /// if it names one, else in the second fact set (local.rs ▸ Through).
    pub(super) fn write_via(&mut self, t: Target, at: Node<'a>, via: Option<&'a str>) {
        if let Target::Param(n) = &t
            && !self.forwarding
            && !self.out.param_writes.contains(n)
        {
            self.out.param_writes.push(n.clone());
        }
        if self.writes_mid_statement(at) {
            self.event(Event::Write(t.clone()));
        }
        match via {
            None if self.foreign_written.insert(t.clone()) => {
                self.out.foreign_writes.push((t.clone(), at));
            }
            Some(p) if self.through_seen.insert((p, t.clone(), true)) => {
                self.through(p).writes.push((t.clone(), at));
            }
            _ => {}
        }
        if self.written.insert(t.clone()) {
            self.out.writes.push((t, at));
        }
    }

    pub(super) fn read(&mut self, t: Target) {
        self.read_via(t, None);
    }

    /// A read of `t`, through actor or pool parameter `via` if it names
    /// one.
    pub(super) fn read_via(&mut self, t: Target, via: Option<&'a str>) {
        self.event(Event::Read(t.clone()));
        match via {
            None if self.foreign_read.insert(t.clone()) => {
                self.out.foreign_reads.push(t.clone());
            }
            Some(p) if self.through_seen.insert((p, t.clone(), false)) => {
                self.through(p).reads.push(t.clone());
            }
            _ => {}
        }
        if self.read.insert(t.clone()) {
            self.out.reads.push(t);
        }
    }

    /// The accesses through parameter `p`, opened at its first.
    fn through(&mut self, p: &'a str) -> &mut Through<'a> {
        let i = match self.out.through.iter().position(|t| t.param == p) {
            Some(i) => i,
            None => {
                self.out.through.push(Through {
                    param: p,
                    writes: Vec::new(),
                    reads: Vec::new(),
                });
                self.out.through.len() - 1
            }
        };
        &mut self.out.through[i]
    }

    pub(super) fn read_storage(&mut self, s: Storage) {
        self.read_storage_via(s, None);
    }

    pub(super) fn read_storage_via(&mut self, s: Storage, via: Option<&'a str>) {
        match s {
            Storage::Target(t) => self.read_via(t, via),
            Storage::Local(n) => self.event(Event::ReadLocal(n)),
            Storage::Unknown => self.incomplete(),
        }
    }

    fn write_storage_via(&mut self, s: Storage, at: Node<'a>, via: Option<&'a str>) {
        match s {
            Storage::Target(t) => self.write_via(t, at, via),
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
    /// where it lands is returned, with the actor or pool parameter the
    /// write is made through, if any.
    pub(super) fn place_write(&mut self, p: Place<'a>, at: Node<'a>) -> (Storage, Option<&'a str>) {
        let (to, through) = self.scope.place(p);
        let base = p.base().map_or("", |b| b.text);
        let at_use = p.base().map_or(0, |b| b.token.start);
        let via = Via::of(
            &self.scope,
            self.resolution(p.0),
            base,
            at_use,
            &through,
            &to,
        );
        self.land_via(to.clone(), through, at, p.0.text(), via);
        let to_via = via.and_then(|v| (v.at == usize::MAX).then_some(v.param));
        (to, to_via)
    }

    /// A write at `at` that reads `through` to land at `to`, the storage
    /// `via` names reached through its parameter; `text` names the place
    /// written.
    pub(super) fn land_via(
        &mut self,
        to: Storage,
        through: Vec<Storage>,
        at: Node<'a>,
        text: &'a str,
        via: Option<Via<'a>>,
    ) {
        for (k, s) in through.into_iter().enumerate() {
            self.read_storage_via(s, Via::at(via, k));
        }
        match to {
            Storage::Unknown => self.unplaced(at, text),
            to => self.write_storage_via(to, at, Via::at(via, usize::MAX)),
        }
    }
}

/// Which storage of a path is reached through an actor or pool parameter:
/// the first actor field the path dereferences, when its base names one of
/// the parameter's actors (scope.rs ▸ name_origin). `at` indexes the
/// path's storages before where it lands; `usize::MAX` is where it lands.
#[derive(Clone, Copy)]
pub(super) struct Via<'a> {
    pub param: &'a str,
    pub at: usize,
}

impl<'a> Via<'a> {
    /// For a path from `base` (resolved as `res`, standing at byte
    /// `at_use`) that reads `through` and lands at `to`.
    pub(super) fn of(
        scope: &crate::effects::scope::Scope<'_, 'a>,
        res: Option<&Resolution>,
        base: &str,
        at_use: usize,
        through: &[Storage],
        to: &Storage,
    ) -> Option<Self> {
        let param = scope.name_origin(res, base, at_use)?;
        let target = |s: &Storage| matches!(s, Storage::Target(_));
        let at = match through.iter().position(target) {
            Some(k) => k,
            None if target(to) => usize::MAX,
            None => return None,
        };
        Some(Via { param, at })
    }

    /// The parameter storage `k` is reached through, if it is `via`'s.
    fn at(via: Option<Self>, k: usize) -> Option<&'a str> {
        via.and_then(|v| (v.at == k).then_some(v.param))
    }
}
