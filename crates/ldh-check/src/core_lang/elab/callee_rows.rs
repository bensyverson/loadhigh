//! D-FIXED-ROW-UNDECLARED in the code a scene runs (leaf `WnX6Em`; 08
//! Revision 1222): a `text` or a `menu` in a proc, a task or an actor
//! draws on the fixed layer of the scene running it, whose rows it is
//! judged by as fixed_rows.rs judges the scene's own (a constant row, its
//! run-on rows, and with no fixed layer any row of a text `on fixed`).
//! D-CHOICE-TOO-WIDE and W-CHOICE-WIDTH too (08 Revisions 1955 and 1957):
//! a `menu`'s or a `dialog` choice's items are as wide as the box of the
//! scene running them, so a menu in a proc called from a boxed scene and
//! one called only from an unboxed scene are judged differently.
//! Run after every body is typed, over the typed AST: what a scene runs is
//! its script's and handlers' code through every call and `await`, the
//! calls in its fields' defaults and those of the actors it can hold (run
//! at its start and at each spawn), and the actors it can hold (ldh-ir reach.rs and spawns.rs, the walks the
//! lowering and W-KIND-NEVER-SPAWNED read). Each draw is refused once, at
//! the first scene in declaration order that cannot show it. A row known
//! only at run time in a scene with rows is still the interpreter's debug
//! check `fixed_row_undeclared`, and a std body's draw is std's.
//! A `say`'s or `dialog`'s own W-TEXT-WRAPS is held until here too (issue
//! He4afK): it is dropped when every box that runs it has a variable font.

use std::collections::{HashMap, HashSet};

use ldh_ir::ast::{
    self, CallableKind, ExprKind, FontWidth, Layer, Origin, Program, SceneId, Span, StmtKind, Wait,
    default_text_layer, fixed_layer,
};
use ldh_ir::reach::{Reach, expr_children, stmt_roots, visit};
use ldh_ir::spawns::Spawns;
use ldh_target::FixedLayer;

use super::Elab;
use super::hud_overlay::{SceneLayer, box_font};
use super::text_bounds::text_origin;

/// A draw the walk found: a `text` statement, a `menu` and where its form
/// is, a `dialog`'s choice, or the text a `say` or `dialog` types.
enum Draw<'p> {
    Text(&'p ast::TextStmt),
    Menu(&'p ast::Menu, Origin),
    Dialog(&'p ast::Expr),
    Say(&'p ast::Expr),
}
impl Elab<'_, '_> {
    /// D-FIXED-ROW-UNDECLARED, D-CHOICE-TOO-WIDE and W-CHOICE-WIDTH at each
    /// draw of `prog`'s callables and actors that a scene runs and does not
    /// show or cannot fit.
    pub(super) fn callee_draws(&mut self, prog: &Program) {
        let owners = owners(prog, self.files.len());
        let spawns = Spawns::new(prog);
        let mut judged: HashSet<(u32, Span)> = HashSet::new();
        let label = std::mem::take(&mut self.label);
        // The `say` texts a variable font's box runs, and a fixed one's.
        let mut in_variable: HashSet<(u32, Span)> = HashSet::new();
        let mut in_fixed: HashSet<(u32, Span)> = HashSet::new();
        let never = |_: &ast::CallableDecl| false;
        // By the layer a scene draws on, all but its name: the walk of the
        // code the scenes with that layer run, and by kind whether it has
        // walked the kind's code. A draw is judged once per layer, not once
        // per scene: a later scene with the same rows judges it as the
        // first did, which refused it there or showed it (rv171's 2000
        // scenes each holding one actor once re-walked its code per scene:
        // leaf `xskPjX`).
        type Layered = (FixedLayer, Layer, bool, Option<FontWidth>);
        let mut layers: Vec<(Layered, Reach<'_, '_>, Vec<bool>)> = Vec::new();
        for (i, s) in prog.scenes.iter().enumerate() {
            let here = SceneLayer {
                name: s.name.clone(),
                layer: fixed_layer(&s.settings),
                default: default_text_layer(&s.settings),
                owns_pulse2: super::sfx_voice::owns_pulse2(&s.settings),
                box_font: box_font(&s.settings, &prog.assets),
            };
            let kind = here.box_font;
            let key = (here.layer.clone(), here.default, here.owns_pulse2, kind);
            let at = match layers.iter().position(|(k, ..)| *k == key) {
                Some(at) => at,
                None => {
                    let walk = Reach::new(prog, &never);
                    layers.push((key, walk, vec![false; prog.kinds.len()]));
                    layers.len() - 1
                }
            };
            self.scene_layer = Some(here);
            let (_, reach, walked) = &mut layers[at];
            let mut find = |st: &ast::Stmt| {
                let Some(owner) = owners.get(&(st.origin.file.0, st.origin.span)) else {
                    return;
                };
                for (at, d) in draws_of(st) {
                    if let Draw::Say(text) = d {
                        let at = text_origin(text);
                        match kind {
                            Some(FontWidth::Variable) => in_variable.insert((at.file.0, at.span)),
                            Some(FontWidth::Fixed) => in_fixed.insert((at.file.0, at.span)),
                            None => false,
                        };
                        continue;
                    }
                    if judged.contains(&(at.file.0, at.span)) {
                        continue;
                    }
                    owner.clone_into(&mut self.label);
                    let refused = match d {
                        Draw::Text(t) => self.text_fixed_row(&t.text, &t.x, &t.y, t.layer).is_err(),
                        Draw::Menu(m, o) => {
                            // Both judged: a row and a width are two causes.
                            let row = self.menu_fixed_rows(m, o).is_err();
                            row | self.menu_widths(m)
                        }
                        Draw::Dialog(choice) => self.dialog_choice_widths(choice),
                        Draw::Say(_) => false,
                    };
                    if refused {
                        judged.insert((at.file.0, at.span));
                    }
                }
            };
            reach.walk(&s.script.block, &mut find);
            for d in s.fields.iter().filter_map(|f| f.default.as_ref()) {
                reach.walk_expr(d, &mut find);
            }
            for h in &s.handlers {
                reach.walk(&h.body.block, &mut find);
            }
            let mut kinds: Vec<_> = spawns
                .scene(SceneId(i as u32))
                .iter()
                .map(|h| h.kind)
                .collect();
            kinds.sort();
            kinds.dedup();
            for k in kinds {
                if std::mem::replace(&mut walked[k.index()], true) {
                    continue;
                }
                let k = &prog.kinds[k.index()];
                reach.walk(&k.script.block, &mut find);
                for d in k.fields.iter().filter_map(|f| f.decl.default.as_ref()) {
                    reach.walk_expr(d, &mut find);
                }
                for h in &k.handlers {
                    reach.walk(&h.body.block, &mut find);
                }
            }
        }
        self.scene_layer = None;
        for (at, item, d) in std::mem::take(&mut self.held_wraps) {
            let key = (at.file.0, at.span);
            if in_fixed.contains(&key) || !in_variable.contains(&key) {
                self.label = item;
                self.report(d);
            }
        }
        self.label = label;
    }
}

/// By where it is: each statement of a callable's or an actor's body in
/// the program's own `files` files, and that body as a diagnostic names it
/// (item_bodies.rs). A scene's own statements are judged as they are typed.
fn owners(prog: &Program, files: usize) -> HashMap<(u32, Span), String> {
    let mut owners = HashMap::new();
    let mut note = |label: &str, block: &ast::Block| {
        visit(block, &mut |st| {
            if (st.origin.file.0 as usize) < files {
                owners.insert((st.origin.file.0, st.origin.span), label.to_owned());
            }
        });
    };
    for c in &prog.callables {
        let word = match c.kind {
            CallableKind::Fn => "fn",
            CallableKind::Task => "task",
            CallableKind::Proc => "proc",
        };
        note(&format!("{word} {}", c.name), &c.body.block);
    }
    for k in &prog.kinds {
        let label = format!("actor {}", k.name);
        note(&label, &k.script.block);
        for h in &k.handlers {
            note(&label, &h.body.block);
        }
    }
    owners
}

/// The draws statement `s` makes itself, each with where it is.
fn draws_of(s: &ast::Stmt) -> Vec<(Origin, Draw<'_>)> {
    let mut out = Vec::new();
    match &s.kind {
        StmtKind::Text(t) => out.push((s.origin, Draw::Text(t))),
        StmtKind::Await(Wait::Menu(m)) => out.push((s.origin, Draw::Menu(m, s.origin))),
        StmtKind::Await(Wait::Say { text, .. }) => out.push((s.origin, Draw::Say(text))),
        StmtKind::Await(Wait::Dialog { text, choice }) => {
            out.push((s.origin, Draw::Say(text)));
            if let Some(choice) = choice {
                out.push((s.origin, Draw::Dialog(choice)));
            }
        }
        _ => {}
    }
    let mut exprs = stmt_roots(s);
    while let Some(e) = exprs.pop() {
        if let ExprKind::Await(w) = &e.kind {
            match w.as_ref() {
                Wait::Menu(m) => out.push((e.origin, Draw::Menu(m, e.origin))),
                Wait::Say { text, .. } => out.push((e.origin, Draw::Say(text))),
                Wait::Dialog { text, choice } => {
                    out.push((e.origin, Draw::Say(text)));
                    if let Some(choice) = choice {
                        out.push((e.origin, Draw::Dialog(choice)));
                    }
                }
                _ => {}
            }
        }
        exprs.extend(expr_children(e));
    }
    out
}
