//! `clear(fixed)` and `clear(bg)` (05 ▸ Text and font; rulings ▸
//! Eighty-eighth round 7 (c), question 520 (c)): the fixed layer's
//! declared rows, a `hud`'s, the message box's and a top HUD's overlay
//! (question 570), read from the scene's settings as the checker reads
//! them (ldh_ir::ast::fixed_layer), each the screen's width from column 0, and the background's
//! whole hardware map, a row a write. The writes are ldh-target's, as the
//! checker sizes them for D-WRITES-EXCEED-BUDGET, and go through the queue
//! as any background write, so a clear of the whole map tears a tick
//! outside a cut, a scene start or `allow tear`. Each row is one byte
//! repeated, so it is queued as fill records, 8 bytes of the ring however
//! long the row, charged as a copy (question 812 (b)): the whole map is
//! 260 bytes of the 1,024-byte ring, where its copies would pass it. A
//! cleared cell holds the blank glyph, as a say's blanked box row does.

use ldh_ir::ast::{Layer, fixed_layer};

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
                // The window map's first rows, one a shown row (question
                // 917 (a)), as the cartridge's window shows them.
                let n = fixed_layer(&scene.settings).rows(&p.screen).len() as u16;
                p.clear_fixed(&(0..n).collect::<Vec<u16>>())
            }
        };
        for w in writes {
            let cells = vec![Cell::Glyph(' ', None); usize::from(w.length)];
            self.queue_fill(w, &cells)?;
        }
        Ok(())
    }
}
