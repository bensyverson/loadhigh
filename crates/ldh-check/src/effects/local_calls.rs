//! The walk's calls: each records its site when the walk reaches it, and
//! its event, with a built-in's effects, once its arguments are walked, so
//! a statement's events stay in evaluation order.

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Arg, Node, Place, PlaceSeg};

use super::{Forward, Step, Walker};
use crate::arg_binding::param_for;
use crate::builtins;
use crate::effects::calls::{Call, Callee};
use crate::effects::facts::{Device, RESEED, Target, Waits, builtin_reads};
use crate::effects::site::{CallPos, Event, Site};
use crate::effects::storage::Storage;
use crate::effects::walk::id;
use crate::symbols::Def;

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
            if await_kw.is_none() && self.method_stmt(node, p) {
                return;
            }
            // `platformer.step(…)`: a member of an embedded std module, with
            // its facts; `grid.step(…)`, of one not embedded, whose facts
            // are unknown.
            let (name, kind) = match p.segments().as_slice() {
                [PlaceSeg::Field(m)] => self.std_callee(base.text, m.text),
                _ => None,
            }
            .unwrap_or((base.text, Callee::Unknown));
            self.call(name, kind, node, await_kw, pos);
            return;
        }
        let kind = self.callee_of(p.0, base.text);
        self.call(base.text, kind, node, await_kw, pos);
    }

    /// `module.member` as a callee, when `module` is an embedded std module
    /// the body does not shadow: the member's qualified name and kind (a
    /// record constructs a value); `bag.rand`, `bag` an `rng`, is the
    /// built-in `rand`. None for anything else.
    pub(super) fn std_callee(&self, module: &str, member: &str) -> Option<(&'a str, Callee)> {
        if self.scope.is_local(module) {
            return None;
        }
        // A stream's `bag.rand` is the built-in `rand` on another stream
        // (04 ▸ 6, `rand` streams).
        if member == "rand" && self.program.symbols.def(module) == Some(Def::Rng) {
            return Some(("rand", Callee::Builtin));
        }
        // And `bag.reseed(n)` sets its state, a write of the same device
        // (04 ▸ 6, Revision 1554).
        if member == RESEED && self.program.symbols.def(module) == Some(Def::Rng) {
            return Some((RESEED, Callee::Builtin));
        }
        let (q, def) = self.program.symbols.std_member(module, member)?;
        Some(match def {
            Def::Record => (q, Callee::Builtin),
            d if d.is_callable() => (q, Callee::User(d)),
            _ => (q, Callee::Unknown),
        })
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
            hole: self.cur.hole,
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

    /// The call at `index` runs, its arguments evaluated. A declared or
    /// unknown callee writes each place passed as `&place` (03 ▸
    /// Parameters: the call site marks every `inout` argument), within the
    /// call's events.
    pub(super) fn leave(&mut self, index: usize) {
        let c = self.out.calls[index];
        if matches!(c.callee, Callee::User(_) | Callee::Unknown) {
            self.inout_args(&c, index);
        }
        if matches!(c.callee, Callee::User(_)) {
            self.by_value_args(&c, index);
        }
        if let Some(s) = self.cur.stmt {
            self.out.calls[index].site.end = self.out.stmts[s].events.len();
        }
        self.event(Event::Call(index));
        if c.callee == Callee::Builtin {
            self.builtin(c.name, c.node, c.await_kw.is_some());
        }
    }

    /// The writes of call `c` (at `index`)'s `inout` arguments. An argument
    /// to an `inout` parameter that is not marked `&` cannot be placed, so
    /// it makes the facts incomplete. A `&` argument naming the body's own
    /// `inout` parameter is still the body's write of that place, but a
    /// write through the parameter only if the callee writes through the
    /// one it binds (a [`Forward`]); to a callee whose parameters are not
    /// known it counts as one.
    fn inout_args(&mut self, c: &Call<'a>, index: usize) {
        let args = c
            .node
            .child(NodeKind::Args)
            .into_iter()
            .flat_map(|a| a.children().filter_map(Arg::cast))
            .collect::<Vec<_>>();
        let sig = match c.callee {
            Callee::User(_) => self.program.symbols.callable(c.name),
            _ => None,
        };
        for (i, &a) in args.iter().enumerate() {
            if a.is_ref() {
                match a.place() {
                    Some(p) => {
                        let bound = sig.and_then(|s| param_for(&s.params, &args, i));
                        if let (Some((_, param)), (Storage::Target(Target::Param(own)), _)) =
                            (bound, self.scope.place(p))
                        {
                            self.out.forwards.push(Forward {
                                call: index,
                                param: param.name,
                                own,
                            });
                            self.forwarding = true;
                        }
                        self.place_write(p, c.node);
                        self.forwarding = false;
                    }
                    None => self.unplaced(c.node, a.0.text()),
                }
            } else if sig
                .and_then(|s| param_for(&s.params, &args, i))
                .is_some_and(|(_, p)| p.marked)
            {
                self.unplaced(c.node, a.0.text());
            }
        }
    }

    /// A built-in's effects (05 ▸ the standard library's core), each named;
    /// a built-in callable not named here is incomplete, so a new one is
    /// never read as having no effect.
    pub(super) fn builtin(&mut self, name: &str, at: Node<'a>, awaited: bool) {
        let background = Target::Device(Device::Background);
        if builtins::CALLABLES.contains(&name) {
            for &d in builtin_reads(name) {
                self.read(Target::Device(d));
            }
        }
        match name {
            RESEED => self.write(Target::Device(Device::Random), at),
            // A record constructor or a union variant (names.rs ▸
            // callee_of): a value.
            _ if !builtins::CALLABLES.contains(&name) => {}
            "abs" | "sign" | "min" | "max" | "clamp" | "floor" | "ceil" | "round" | "sin"
            | "cos" | "aim" | "rotated" | "angle_of" | "len" | "any" | "all" => {}
            "rand" => self.write(Target::Device(Device::Random), at),
            "settile" | "clear_edits" | "repaint" | "blit" | "clear" | "center" => {
                self.write(background, at);
            }
            // Reads only (facts.rs ▸ builtin_reads, recorded above): the
            // background, sound and music, the save slots, a canvas.
            "tile_at" | "props_at" | "shown" | "scroll_x_at" | "scroll_y_at" | "show_at"
            | "played" | "has_save" => {}
            n if builtins::CANVAS_READS.contains(&n) => {}
            // Drawing writes the canvas its first argument names, a
            // proc-level effect (03 ▸ A canvas).
            n if builtins::CANVAS_DRAWS.contains(&n) => {
                self.write(Target::Device(Device::Canvas), at);
            }
            // `save` copies the saved vars to a slot, `restore` the slot to
            // them (05 ▸ Save/SRAM).
            "save" => {
                for g in self.env.saved.clone() {
                    self.read(Target::Global(g));
                }
                if self.env.saved_canvas {
                    self.read(Target::Device(Device::Canvas));
                }
                self.write(Target::Device(Device::Save), at);
            }
            // Its read of the slots is recorded above.
            "restore" => {
                self.write(Target::Device(Device::Save), at);
                for g in self.env.saved.clone() {
                    self.write(Target::Global(g), at);
                }
                if self.env.saved_canvas {
                    self.write(Target::Device(Device::Canvas), at);
                }
            }
            "fade" | "say" | "dialog" | "menu" => {
                self.write(background, at);
                if awaited {
                    // These draw or fade over counted ticks, so their trail
                    // has a timer (rulings ▸ Twenty-fifth round 8).
                    self.wait(at, Waits::Timed);
                }
            }
            // A built-in added without its effects named here.
            _ => self.incomplete(),
        }
    }
}
