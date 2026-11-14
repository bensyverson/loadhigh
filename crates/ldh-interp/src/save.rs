//! The save record (05 ▸ Save/SRAM; 03 ▸ `saved` vars; 04 ▸ Power-on):
//! the program's `saved` vars, which `save(slot)` copies into a slot and
//! `restore(slot)` copies back, true when the slot held a save. The
//! record's layout, magic, edition and checksum are the compiler's; here a
//! slot holds the values themselves, so a slot "holds a good save" exactly
//! when this run saved to it. A run starts with save memory empty, so a
//! `saved` var takes its initializer until `restore` is called (04 ▸
//! Power-on). A look (04 §7 ▸ Sprite parts) is not in the record.

use ldh_tables::Value;

use crate::error::R;
use crate::exec::Exec;
use crate::place::{PlaceRef, Root};
use crate::value::Val;

impl Exec<'_, '_> {
    /// The `vars` indexes of the `saved` vars, in declaration order.
    fn saved_vars(&self) -> Vec<usize> {
        let typed = self.model.typed;
        typed
            .globals
            .iter()
            .zip(&self.model.global_vars)
            .filter_map(|(g, v)| v.filter(|_| g.saved))
            .collect()
    }

    /// `save(slot)`: the slot holds the `saved` vars as they are now.
    pub(crate) fn save_slot(&mut self, slot: &Val, at: &str) -> R<()> {
        let slot = slot_of(slot, at)?;
        let vals = self
            .saved_vars()
            .into_iter()
            .map(|i| self.world.vars[i].clone())
            .collect();
        self.world.sram.insert(slot, vals);
        Ok(())
    }

    /// `restore(slot)`: the `saved` vars take the slot's values, logged as
    /// writes; false, and nothing written, for a slot with no save.
    pub(crate) fn restore_slot(&mut self, slot: &Val, at: &str) -> R<Val> {
        let slot = slot_of(slot, at)?;
        let Some(vals) = self.world.sram.get(&slot).cloned() else {
            return Ok(Val::Num(Value::bool(false)));
        };
        for (i, v) in self.saved_vars().into_iter().zip(vals) {
            let p = PlaceRef {
                root: Root::Var(i),
                path: Vec::new(),
            };
            self.log_write(&p, &v);
            self.world.vars[i] = v;
        }
        Ok(Val::Num(Value::bool(true)))
    }

    /// `has_save(slot)`.
    pub(crate) fn has_save(&self, slot: &Val, at: &str) -> R<Val> {
        let held = self.world.sram.contains_key(&slot_of(slot, at)?);
        Ok(Val::Num(Value::bool(held)))
    }
}

/// A slot is a `u8` (05 ▸ Save/SRAM).
fn slot_of(v: &Val, at: &str) -> R<u8> {
    Ok(v.int(at)? as u8)
}
