//! Printing statements: one line each, a nested block indented four
//! spaces, and the origin (when asked for) at the end of the first line.

use super::Printer;
use super::words::button;
use crate::ast::origin::Origin;
use crate::ast::stmt::{
    Block, Clause, ForSource, Frozen, KillTarget, Layer, Mask, Music, Stmt, StmtKind, Suspended,
    TestStmt, WaitFor,
};
use crate::ast::ty::Type;

const INDENT: &str = "    ";

impl Printer<'_> {
    /// One line at `depth`, ending with `origin` when origins are printed.
    pub(super) fn line(&self, out: &mut String, depth: usize, text: &str, origin: Option<&Origin>) {
        out.push_str(&INDENT.repeat(depth));
        out.push_str(text);
        if let (true, Some(o)) = (self.origins, origin) {
            out.push_str(&format!("  # {o}"));
        }
        out.push('\n');
    }

    /// `head {`, the first block, then `} joiner {` and each further block,
    /// then `}`.
    pub(super) fn blocks(
        &self,
        out: &mut String,
        depth: usize,
        head: &str,
        origin: Option<&Origin>,
        parts: &[(&str, &Block)],
    ) {
        self.line(out, depth, &format!("{head} {{"), origin);
        for (i, (joiner, block)) in parts.iter().enumerate() {
            if i > 0 {
                self.line(out, depth, &format!("}} {joiner} {{"), None);
            }
            self.write_block(out, block, depth + 1);
        }
        self.line(out, depth, "}", None);
    }

    pub(super) fn write_block(&self, out: &mut String, block: &Block, depth: usize) {
        for stmt in block {
            self.write_stmt(out, stmt, depth);
        }
    }

    fn clauses(&self, clauses: &[Clause]) -> String {
        clauses
            .iter()
            .map(|c| match c {
                Clause::Test(e) => self.write_expr(e),
                Clause::Let { pattern, value } => {
                    format!(
                        "let {} = {}",
                        self.write_pattern(pattern),
                        self.write_expr(value)
                    )
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// `x: u8`, from the slot's declaration.
    fn typed_binder(&self, slot: crate::ast::LocalSlot) -> String {
        let ty = self
            .scope
            .locals
            .get(slot.index())
            .map_or_else(|| "?".into(), |l| self.ty(&l.ty));
        format!("{}: {ty}", self.local(slot))
    }

    fn write_stmt(&self, out: &mut String, stmt: &Stmt, depth: usize) {
        let o = Some(&stmt.origin);
        let simple = |out: &mut String, text: String| self.line(out, depth, &text, o);
        match &stmt.kind {
            StmtKind::Let { binder, value } => {
                let word = match self
                    .scope
                    .locals
                    .get(binder.slot.index())
                    .map(|l| l.mutability)
                {
                    Some(crate::ast::Mutability::Var) => "var",
                    _ => "let",
                };
                let text = format!(
                    "{word} {} = {}",
                    self.typed_binder(binder.slot),
                    self.write_expr(value)
                );
                simple(out, text);
            }
            StmtKind::Destructure { bindings } => {
                let names: Vec<_> = bindings
                    .iter()
                    .map(|(b, _)| self.typed_binder(b.slot))
                    .collect();
                let values: Vec<_> = bindings.iter().map(|(_, e)| self.write_expr(e)).collect();
                simple(
                    out,
                    format!("let ({}) = ({})", names.join(", "), values.join(", ")),
                );
            }
            StmtKind::Assign { place, value } => {
                simple(
                    out,
                    format!("{} = {}", self.write_place(place), self.write_expr(value)),
                );
            }
            StmtKind::Call(call) => simple(out, self.call(call)),
            StmtKind::If {
                clauses,
                then,
                otherwise,
            } => {
                let head = format!("if {}", self.clauses(clauses));
                match otherwise {
                    Some(b) => self.blocks(out, depth, &head, o, &[("", then), ("else", b)]),
                    None => self.blocks(out, depth, &head, o, &[("", then)]),
                }
            }
            StmtKind::Guard { clauses, otherwise } => {
                let head = format!("guard {} else", self.clauses(clauses));
                self.blocks(out, depth, &head, o, &[("", otherwise)]);
            }
            StmtKind::Match { scrutinee, arms } => {
                self.line(
                    out,
                    depth,
                    &format!("match {} {{", self.write_expr(scrutinee)),
                    o,
                );
                for arm in arms {
                    let mut head = self.write_pattern(&arm.pattern);
                    if let Some(g) = &arm.guard {
                        head.push_str(&format!(" if {}", self.write_expr(g)));
                    }
                    head.push_str(" =>");
                    self.blocks(out, depth + 1, &head, Some(&arm.origin), &[("", &arm.body)]);
                }
                self.line(out, depth, "}", None);
            }
            StmtKind::While { cond, max, body } => {
                let mut head = format!("while {}", self.write_expr(cond));
                if let Some(m) = max {
                    head.push_str(&format!(" max {}", self.write_expr(m)));
                }
                self.blocks(out, depth, &head, o, &[("", body)]);
            }
            StmtKind::Repeat { count, body } => {
                let head = format!("repeat {}", self.write_expr(count));
                self.blocks(out, depth, &head, o, &[("", body)]);
            }
            StmtKind::For { source, body } => {
                let head = format!("for {}", self.for_source(source));
                self.blocks(out, depth, &head, o, &[("", body)]);
            }
            StmtKind::Error => simple(out, "<error>".into()),
            StmtKind::Break => simple(out, "break".into()),
            StmtKind::Continue => simple(out, "continue".into()),
            StmtKind::Return(None) => simple(out, "return".into()),
            StmtKind::Return(Some(e)) => simple(out, format!("return {}", self.write_expr(e))),
            StmtKind::Wait(w) => simple(out, self.wait_for(w)),
            StmtKind::Await(w) => simple(out, format!("await {}", self.wait(w))),
            StmtKind::Race { branches, finally } => {
                self.branches(out, depth, "race", o, branches, finally.as_ref());
            }
            StmtKind::Par { branches, finally } => {
                self.branches(out, depth, "par", o, branches, finally.as_ref());
            }
            StmtKind::Spawn { spawn, otherwise } => match otherwise {
                Some(b) => {
                    let head = format!("{} else", self.spawn(spawn));
                    self.blocks(out, depth, &head, o, &[("", b)]);
                }
                None => simple(out, self.spawn(spawn)),
            },
            StmtKind::Emit { event, args } => {
                let name = super::nth(&self.program.events, event.index(), |d| &d.name);
                if args.is_empty() {
                    simple(out, format!("emit {name}"));
                } else {
                    let args: Vec<_> = args.iter().map(|a| self.write_expr(a)).collect();
                    simple(out, format!("emit {name}({})", args.join(", ")));
                }
            }
            StmtKind::Kill(KillTarget::SelfActor) => simple(out, "kill self".into()),
            StmtKind::Kill(KillTarget::Actor(e)) => {
                simple(out, format!("kill {}", self.write_expr(e)))
            }
            StmtKind::Goto { scene, seamless } => {
                let mut text = format!(
                    "goto {}",
                    super::nth(&self.program.scenes, scene.index(), |d| &d.name)
                );
                if let Some(s) = seamless {
                    text.push_str(" seamless");
                    if let Some(n) = s.fade {
                        text.push_str(&format!(" fade {n}"));
                    }
                }
                simple(out, text);
            }
            StmtKind::Cut { fade, body } => {
                let head = match fade {
                    Some(n) => format!("cut fade {n}"),
                    None => "cut".into(),
                };
                self.blocks(out, depth, &head, o, &[("", body)]);
            }
            StmtKind::Suspend { which, body } => {
                let head = match which {
                    Suspended::Others => "suspend others".into(),
                    Suspended::Named(names) => {
                        let names: Vec<_> = names
                            .iter()
                            .map(|n| match n {
                                Frozen::Kind(k) => self.ty(&Type::Kind(*k)),
                                Frozen::Pool(q) => self.pool(*q),
                            })
                            .collect();
                        format!("suspend {}", names.join(", "))
                    }
                };
                self.blocks(out, depth, &head, o, &[("", body)]);
            }
            StmtKind::AllowTear(body) => self.blocks(out, depth, "allow tear", o, &[("", body)]),
            StmtKind::Play(e) => simple(out, format!("play {}", self.expr(e))),
            StmtKind::Music(Music::Play(e)) => simple(out, format!("music {}", self.expr(e))),
            StmtKind::Music(Music::Stop) => simple(out, "music stop".into()),
            StmtKind::Music(Music::Pause) => simple(out, "music pause".into()),
            StmtKind::Music(Music::Rewind) => simple(out, "music rewind".into()),
            StmtKind::Anim(Some(ix)) => simple(out, format!("anim {}", self.anim(*ix))),
            StmtKind::Anim(None) => simple(out, "anim none".into()),
            StmtKind::Text(t) => {
                let mut text = format!(
                    "text {} at ({}, {})",
                    self.write_expr(&t.text),
                    self.write_expr(&t.x),
                    self.write_expr(&t.y)
                );
                match t.layer {
                    Some(Layer::Bg) => text.push_str(" on bg"),
                    Some(Layer::Fixed) => text.push_str(" on fixed"),
                    None => {}
                }
                if let Some(f) = t.font {
                    text.push_str(&format!(" font {}", self.asset(f.index())));
                }
                if let Some(s) = &t.speed {
                    text.push_str(&format!(" {}", self.speed(s)));
                }
                simple(out, text);
            }
            StmtKind::Test(t) => simple(out, self.test_stmt(t)),
        }
    }

    fn branches(
        &self,
        out: &mut String,
        depth: usize,
        word: &str,
        origin: Option<&Origin>,
        branches: &[Block],
        finally: Option<&Block>,
    ) {
        let mut parts: Vec<(&str, &Block)> = branches
            .iter()
            .enumerate()
            .map(|(i, b)| (if i == 0 { "" } else { "with" }, b))
            .collect();
        if let Some(f) = finally {
            parts.push(("finally", f));
        }
        self.blocks(out, depth, word, origin, &parts);
    }

    fn for_source(&self, source: &ForSource) -> String {
        let pair = |index: &Option<crate::ast::Binder>, item: &crate::ast::Binder| match index {
            Some(i) => format!("({}, {})", self.local(i.slot), self.local(item.slot)),
            None => self.local(item.slot),
        };
        match source {
            ForSource::Range {
                binder,
                from,
                to,
                inclusive,
            } => {
                let dots = if *inclusive { "..=" } else { ".." };
                format!(
                    "{} in {}{dots}{}",
                    self.local(binder.slot),
                    self.write_expr(from),
                    self.write_expr(to)
                )
            }
            ForSource::Elements {
                index,
                item,
                source,
            } => {
                format!("{} in {}", pair(index, item), self.write_expr(source))
            }
            ForSource::Pool { index, item, pool } => {
                format!("{} in {}", pair(index, item), self.write_expr(pool))
            }
            ForSource::Protocol { item, protocol } => {
                format!(
                    "{} in {}",
                    self.local(item.slot),
                    self.ty(&Type::Protocol(*protocol))
                )
            }
            ForSource::Table { row, item, table } => {
                let name = super::nth(&self.program.tables, table.index(), |d| &d.name);
                format!("{} in {name}", pair(row, item))
            }
        }
    }

    fn wait_for(&self, w: &WaitFor) -> String {
        match w {
            WaitFor::Frames(e) => format!("wait {}", self.write_expr(e)),
            WaitFor::Until(e) => format!("wait until {}", self.write_expr(e)),
            WaitFor::Press(b) => format!("wait press {}", button(*b)),
            WaitFor::Release(b) => format!("wait release {}", button(*b)),
            WaitFor::Yield => "yield".into(),
        }
    }

    fn test_stmt(&self, t: &TestStmt) -> String {
        match t {
            TestStmt::Set { place, value } => {
                format!(
                    "set {} = {}",
                    self.write_place(place),
                    self.write_expr(value)
                )
            }
            TestStmt::Press(buttons) => {
                let names: Vec<_> = buttons.iter().map(|b| button(*b)).collect();
                format!("press {}", names.join(", "))
            }
            TestStmt::Release(b) => format!("release {}", button(*b)),
            TestStmt::HoldFor { button: b, frames } => {
                format!("hold {} for {}", button(*b), self.write_expr(frames))
            }
            TestStmt::HoldUntil {
                button: b,
                cond,
                within,
            } => format!(
                "hold {} until {} within {}",
                button(*b),
                self.write_expr(cond),
                self.write_expr(within)
            ),
            TestStmt::Tick(e) => format!("tick {}", self.write_expr(e)),
            TestStmt::Expect(e) => format!("expect {}", self.write_expr(e)),
            TestStmt::ExpectWithin { frames, cond } => {
                format!(
                    "expect within {}: {}",
                    self.write_expr(frames),
                    self.write_expr(cond)
                )
            }
            TestStmt::Screen { path, masks } => {
                let mut text = format!("screen {path:?}");
                if !masks.is_empty() {
                    let names: Vec<_> = masks
                        .iter()
                        .map(|m| match m {
                            Mask::Hud => "hud",
                            Mask::Named(n) => n.as_str(),
                        })
                        .collect();
                    text.push_str(&format!(" masking {}", names.join(", ")));
                }
                text
            }
            TestStmt::Seed(n) => format!("seed {n}"),
            TestStmt::Sav(path) => format!("sav {path:?}"),
            TestStmt::PowerCycle => "power_cycle".into(),
        }
    }
}
