//! The drawing model's statements on the ROM (04 §7; patterns.md Errata
//! 230): `clear(bg)`, the first hardware map's every row, and
//! `clear(fixed)`, the fixed layer's declared rows, each row one fill
//! record of the game font's space, as the interpreter queues them
//! (ldh-interp clear.rs; ldh-target's `WriteBudget::shape_fill`). The
//! fixed layer's rows are the window map's first rows on the ROM
//! (text_box.rs ▸ windows), so a `clear(fixed)` is that many rows from
//! the window map's first, the screen's width each. `blit` is refused by
//! name: ldh-assets converts no picture, so the ROM holds no picture's
//! tiles to number.

use ldh_ir::ast::{self, Layer, Origin, fixed_layer};
use ldh_ir::lir::Op;
use ldh_target::Write;

use crate::LowerError;
use crate::code::Lower;

impl Lower<'_> {
    /// `clear(layer)` called as a statement.
    pub(crate) fn clear_stmt(&mut self, o: &Origin, layer: Layer) -> Result<(), LowerError> {
        let profile = self.m.profile();
        let (address, length, rows) = match layer {
            Layer::Bg => {
                if self.scene_map_double() {
                    return Err(self.unsupported(
                        "a `clear(bg)` on a `double` map (the `double` lane, question 450)",
                        o,
                    ));
                }
                let first = profile.maps.cell_address(0, 0, 0);
                (first, profile.maps.width_tiles, profile.maps.height_tiles)
            }
            Layer::Fixed => {
                let rows = self.fixed_rows_everywhere(o)?;
                let first = profile.maps.cell_address(1, 0, 0);
                (first, profile.screen.width_tiles, rows)
            }
        };
        if rows == 0 {
            return Ok(());
        }
        let refuse = || self.unsupported("a `clear` whose rows are not one fill each", o);
        let address = address.ok_or_else(refuse)?;
        let budget = &profile.write_budget;
        let one_fill = (0..rows).all(|r| {
            let at = u32::from(address) + u32::from(r) * u32::from(profile.maps.width_tiles);
            u16::try_from(at)
                .is_ok_and(|address| budget.shape_fill(Write { address, length }).len() == 1)
        });
        let (Ok(length), Ok(rows)) = (u8::try_from(length), u8::try_from(rows)) else {
            return Err(refuse());
        };
        if !one_fill || profile.maps.width_tiles != 32 {
            return Err(refuse());
        }
        let allow_tear = self.allow_tear("`clear`", o)?;
        self.op(
            o,
            Op::FillRows {
                address,
                length,
                rows,
                allow_tear,
            },
        );
        Ok(())
    }

    /// How many rows the fixed layer declares, the same in every scene the
    /// code runs in, or refused by name.
    fn fixed_rows_everywhere(&self, o: &Origin) -> Result<u16, LowerError> {
        let screen = &self.m.profile().screen;
        let mut found = None;
        for s in self.run_scenes.clone().unwrap_or_default() {
            let d = &self.m.p.scenes[self.m.scenes[s].index()];
            let n = u16::try_from(fixed_layer(&d.settings).rows(screen).len()).unwrap_or(u16::MAX);
            if found.is_some_and(|f| f != n) {
                return Err(self.unsupported(
                    "a `clear(fixed)` in code that runs in scenes whose fixed layers differ in rows",
                    o,
                ));
            }
            found = Some(n);
        }
        Ok(found.unwrap_or(0))
    }

    /// Whether a scene the code runs in shows a `double` map, whose writes
    /// go to the `double` lane the interpreter stops at.
    fn scene_map_double(&self) -> bool {
        self.run_scenes
            .clone()
            .unwrap_or_default()
            .iter()
            .any(|&s| {
                crate::scene_maps::named(self.m, s).is_some_and(|(a, _)| {
                    matches!(&self.m.p.assets[a.index()].data,
                    ast::AssetData::Map(m) if m.storage.double)
                })
            })
    }
}
