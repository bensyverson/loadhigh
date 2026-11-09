//! The walk's calls: each records its site when the walk reaches it, and
//! its event, with a built-in's effects, once its arguments are walked, so
//! a statement's events stay in evaluation order.

use ldh_syntax::ast::{Node, Place};

use super::{Step, Walker};
use crate::effects::calls::{Call, Callee};
use crate::effects::facts::{Device, Target, Waits};
use crate::effects::site::{CallPos, Event, Site};
use crate::effects::walk::id;

impl<'a> Walker<'_, 'a> {
    pub(super) fn place_call(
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

    /// Records a call reached by the walk, before its arguments, and
    /// queues its [`Walker::leave`] after them.
    pub(super) fn call(
        &mut self,
        name: &'a str,
        callee: Callee,
        node: Node<'a>,
        await_kw: Option<(usize, usize)>,
        pos: CallPos,
    ) {
        let start = self.cur.stmt.map_or(0, |s| self.out.stmts[s].events.len());
        let site = Site {
            stmt: self.cur.stmt,
            cond: self.cur.cond,
            start,
            end: start,
        };
        let index = self.out.calls.len();
        if callee == Callee::Unknown {
            self.out.complete = false;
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
        self.leaves.push(Step::Leave(index, self.cur));
    }

    /// The call at `index` runs, its arguments evaluated.
    pub(super) fn leave(&mut self, index: usize) {
        let c = self.out.calls[index];
        if let Some(s) = self.cur.stmt {
            self.out.calls[index].site.end = self.out.stmts[s].events.len();
        }
        self.event(Event::Call(index));
        if c.callee == Callee::Builtin {
            self.builtin(c.name, c.node, c.await_kw.is_some());
        }
    }

    /// A built-in's effects (05 ▸ the standard library's core).
    pub(super) fn builtin(&mut self, name: &str, at: Node<'a>, awaited: bool) {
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
