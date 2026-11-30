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
//! He4afK): it is dropped when only variable fonts' boxes run it
//! (ldh-ir say_boxes.rs).
//! D-VARIABLE-FONT-FIXED-ONLY at a `dialog`'s choice that a variable font's
//! box runs (08 Revision 2090): a choice is drawn in fixed-font cells,
//! which neither executor draws in such a box yet.

use std::collections::{HashMap, HashSet};

use ldh_diag::Code;
use ldh_ir::ast::{
    self, CallableKind, ExprKind, FontWidth, Layer, Origin, Program, SceneId, SceneSetting, Span,
    StmtKind, Wait, default_text_layer, fixed_layer,
};
use ldh_ir::reach::{Reach, expr_children, stmt_roots, visit};
use ldh_ir::say_boxes::{box_font, variable_only, walk_scene};
use ldh_ir::spawns::Spawns;
use ldh_target::FixedLayer;

use super::Elab;
use super::hud_overlay::SceneLayer;

/// A draw the walk found: a `text` statement, a `menu` and where its form
/// is, or a `dialog`'s choice.
enum Draw<'p> {
    Text(&'p ast::TextStmt),
    Menu(&'p ast::Menu, Origin),
    Dialog(&'p ast::Expr),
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
        let never = |_: &ast::CallableDecl| false;
        // By the layer a scene draws on, all but its name: the walk of the
        // code the scenes with that layer run, and by kind whether it has
        // walked the kind's code. A draw is judged once per layer, not once
        // per scene: a later scene with the same rows judges it as the
        // first did, which refused it there or showed it (rv171's 2000
        // scenes each holding one actor once re-walked its code per scene:
        // leaf `xskPjX`).
        type Layered = (FixedLayer, Layer, bool);
        let mut layers: Vec<(Layered, Reach<'_, '_>, Vec<bool>)> = Vec::new();
        for (i, s) in prog.scenes.iter().enumerate() {
            let here = SceneLayer {
                name: s.name.clone(),
                layer: fixed_layer(&s.settings),
                default: default_text_layer(&s.settings),
                owns_pulse2: super::sfx_voice::owns_pulse2(&s.settings),
                box_font: box_font(&s.settings, &prog.assets),
            };
            let key = (here.layer.clone(), here.default, here.owns_pulse2);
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
                    };
                    if refused {
                        judged.insert((at.file.0, at.span));
                    }
                }
            };
            walk_scene(prog, &spawns, SceneId(i as u32), reach, walked, &mut find);
        }
        self.scene_layer = None;
        let variable = variable_only(prog);
        for (at, item, d) in std::mem::take(&mut self.held_wraps) {
            if !variable.contains(&(at.file.0, at.span)) {
                self.label = item;
                self.report(d);
            }
        }
        self.variable_choices(prog, &owners, &spawns);
        self.label = label;
    }

    /// D-VARIABLE-FONT-FIXED-ONLY at each `dialog` choice a scene with a
    /// variable font's box runs, once, naming the first such scene. Its
    /// walk is apart from the rows': that one is shared by the scenes with
    /// one fixed layer, whatever font their boxes take.
    fn variable_choices(
        &mut self,
        prog: &Program,
        owners: &HashMap<(u32, Span), String>,
        spawns: &Spawns,
    ) {
        let never = |_: &ast::CallableDecl| false;
        let mut reach = Reach::new(prog, &never);
        let mut walked = vec![false; prog.kinds.len()];
        for (i, s) in prog.scenes.iter().enumerate() {
            if box_font(&s.settings, &prog.assets) != Some(FontWidth::Variable) {
                continue;
            }
            let Some(font) = s.settings.iter().find_map(|x| match *x {
                SceneSetting::Messages { font, .. } => font,
                _ => None,
            }) else {
                continue;
            };
            let font = prog.assets[font.index()].name.clone();
            let mut found = Vec::new();
            let mut find = |st: &ast::Stmt| {
                for (_, d) in draws_of(st) {
                    if let Draw::Dialog(choice) = d {
                        let owner = owners.get(&(st.origin.file.0, st.origin.span));
                        found.push((choice.origin, owner.cloned()));
                    }
                }
            };
            let id = SceneId(i as u32);
            walk_scene(prog, spawns, id, &mut reach, &mut walked, &mut find);
            for (at, owner) in found {
                self.label = owner.unwrap_or_else(|| format!("scene {}", s.name));
                let d = self.catalog(
                    Code::VariableFontFixedOnly,
                    at,
                    &[
                        ("stmt", &format!("choice {}", self.text(at))),
                        ("place", &format!("scene {}'s message box", s.name)),
                        ("rule", "a dialog's choice is drawn in fixed-font cells"),
                        ("font", &font),
                        ("fixed", &font),
                    ],
                );
                let d = d.with_remedy(format!(
                    "give scene {}'s message box a fixed font (dropping font {font} leaves it the game font), or drop the choice",
                    s.name
                ));
                self.report(d);
            }
        }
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
        StmtKind::Await(Wait::Dialog {
            choice: Some(choice),
            ..
        }) => out.push((s.origin, Draw::Dialog(choice))),
        _ => {}
    }
    let mut exprs = stmt_roots(s);
    while let Some(e) = exprs.pop() {
        if let ExprKind::Await(w) = &e.kind {
            match w.as_ref() {
                Wait::Menu(m) => out.push((e.origin, Draw::Menu(m, e.origin))),
                Wait::Dialog {
                    choice: Some(choice),
                    ..
                } => out.push((e.origin, Draw::Dialog(choice))),
                _ => {}
            }
        }
        exprs.extend(expr_children(e));
    }
    out
}
