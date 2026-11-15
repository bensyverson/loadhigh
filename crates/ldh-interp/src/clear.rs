//! `clear(fixed)` and `clear(bg)` (05 ▸ Text and font; rulings ▸
//! Eighty-eighth round 7 (c), question 520 (c)): the fixed layer's
//! declared rows, a `hud`'s, the message box's and a second window
//! segment's, each the screen's width from column 0, and the background's
//! whole hardware map, a row a write. The writes are ldh-target's, as the
//! checker sizes them for D-WRITES-EXCEED-BUDGET, and go through the queue
//! as any background write, so a clear of the whole map tears a tick
//! outside a cut, a scene start or `allow tear`. A cleared cell holds the
//! blank glyph, as a say's blanked box row does.

use ldh_ir::ast::{
    Block, Edge, ExprKind, Layer, SceneDecl, SceneSetting, Stmt, StmtKind, TextStmt,
};
use ldh_target::FixedLayer;

use crate::error::{R, Unsupported};
use crate::exec::Exec;
use crate::screen::Cell;

/// What `clear(bg)` on a `double` map stops as: its writes go to the
/// `double` lane, which queue.rs does not build (question 450).
const CLEAR_DOUBLE: &str = "a clear(bg) on a `double` map (the `double` lane)";

impl Exec<'_, '_> {
    /// `clear(layer)`: each of its writes queued, every cell blank.
    pub(crate) fn clear(&mut self, layer: Layer, at: &str) -> R<()> {
        let p = self.model.profile();
        let writes = match layer {
            Layer::Bg => {
                if self.scene_map_is_double() {
                    return Err(Unsupported::new(CLEAR_DOUBLE, at).into());
                }
                p.clear_bg()
            }
            Layer::Fixed => {
                let scene = &self.model.typed.scenes[self.world.scene_index];
                p.clear_fixed(&fixed_layer(scene).rows(&p.screen))
            }
        };
        for w in writes {
            let cells = vec![Cell::Glyph(' '); usize::from(w.length)];
            self.queue_write(w, Some(&cells))?;
        }
        Ok(())
    }
}

/// What `scene` declares of the fixed layer: its settings, and the
/// constant rows of the texts its own script and handlers write `on
/// fixed`, which below a top HUD open a second window segment.
pub(crate) fn fixed_layer(scene: &SceneDecl) -> FixedLayer {
    let mut layer = FixedLayer::default();
    for s in &scene.settings {
        match *s {
            SceneSetting::Hud {
                edge: Edge::Top,
                rows,
            } => layer.hud_top = rows,
            SceneSetting::Hud {
                edge: Edge::Bottom,
                rows,
            } => layer.hud_bottom = rows,
            SceneSetting::Messages { rows, at_row, .. } => layer.messages = Some((at_row, rows)),
            _ => {}
        }
    }
    texts(&scene.script.block, &mut layer.texts);
    for h in &scene.handlers {
        texts(&h.body.block, &mut layer.texts);
    }
    layer
}

/// The constant rows of `block`'s texts on the fixed layer, at any depth.
fn texts(block: &Block, out: &mut Vec<i64>) {
    for s in block {
        stmt(s, out);
    }
}

fn stmt(s: &Stmt, out: &mut Vec<i64>) {
    match &s.kind {
        StmtKind::Text(t) => out.extend(fixed_row(t)),
        StmtKind::If {
            then, otherwise, ..
        } => {
            texts(then, out);
            otherwise.iter().for_each(|b| texts(b, out));
        }
        StmtKind::Guard { otherwise, .. } => texts(otherwise, out),
        StmtKind::Match { arms, .. } => arms.iter().for_each(|a| texts(&a.body, out)),
        StmtKind::While { body, .. }
        | StmtKind::Repeat { body, .. }
        | StmtKind::For { body, .. }
        | StmtKind::Cut { body, .. }
        | StmtKind::Suspend { body, .. }
        | StmtKind::AllowTear(body) => texts(body, out),
        StmtKind::Race { branches, finally } | StmtKind::Par { branches, finally } => {
            branches.iter().for_each(|b| texts(b, out));
            finally.iter().for_each(|b| texts(b, out));
        }
        StmtKind::Spawn { otherwise, .. } => otherwise.iter().for_each(|b| texts(b, out)),
        _ => {}
    }
}

/// A text's row, when it is written `on fixed` at a constant row.
fn fixed_row(t: &TextStmt) -> Option<i64> {
    match (&t.layer, &t.y.kind) {
        (Some(Layer::Fixed), ExprKind::Const(v)) => Some(v.raw()),
        _ => None,
    }
}
