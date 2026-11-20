//! The save record (05 ▸ Save/SRAM; 03 ▸ `saved` vars; 04 ▸ Power-on):
//! the program's `saved` vars, which `save(slot)` copies into a slot and
//! `restore(slot)` copies back, true when the slot held a good save. The
//! save memory is the `.sav` image ldh-ir's `sav` module defines, the one
//! the ROM's save code writes (Revision 690): each var a record of its
//! tag and its layout image, the bytes its WRAM copy holds. A run starts
//! with the battery it is given, or none, so a `saved` var takes its
//! initializer until `restore` is called (04 ▸ Power-on). A look (04 §7 ▸
//! Sprite parts) is not in the record.
//!
//! A union's image is its layout's, the tag then the largest payload's
//! bytes (Revision 751; patterns.md Errata 173). A var whose type has no
//! layout image here (a text, a ring, an asset handle) is kept beside the
//! image, by slot and tag, for this run and its power cycles alone; the ROM
//! refuses such a var (ldh-lower saves.rs), and a `.sav` file does not
//! carry it (question 772).

use std::collections::BTreeMap;

use ldh_ir::ast::GlobalDecl;
use ldh_ir::sav::{self, Image, Layout, Record};
use ldh_tables::{Scalar, Value};

use crate::error::{R, Unsupported};
use crate::exec::Exec;
use crate::place::{PlaceRef, Root};
use crate::value::{Storage, Val};

/// The save memory: the image once anything saved to it or a battery was
/// given, and the values that have no image.
#[derive(Clone, Debug, Default)]
pub(crate) struct Battery {
    pub image: Option<Image>,
    beside: BTreeMap<(u8, u16), Val>,
}

impl Battery {
    /// The battery a run starts with: `bytes`, a `.sav` image, or none.
    pub fn given(bytes: Option<Vec<u8>>) -> Battery {
        Battery {
            image: bytes.map(Image::from_bytes),
            beside: BTreeMap::new(),
        }
    }
}

/// A `saved` var: its `vars` index, tag and storage.
struct Saved<'m> {
    var: usize,
    tag: u16,
    storage: &'m Storage,
}

impl Exec<'_, '_> {
    /// The `saved` vars, in declaration order.
    fn saved_vars(&self) -> Vec<Saved<'_>> {
        let typed = self.model.typed;
        typed
            .globals
            .iter()
            .zip(&self.model.global_vars)
            .filter_map(|(g, v)| v.filter(|_| g.saved).map(|i| (g, i)))
            .map(|(g, var): (&GlobalDecl, usize)| Saved {
                var,
                tag: sav::tag(&g.name, &sav::type_form(typed, &g.ty)),
                storage: &self.model.vars[var].storage,
            })
            .collect()
    }

    /// The save RAM's bytes (`game { sram: … }`; the checker refuses a game
    /// that saves without one).
    fn sram_bytes(&self) -> u32 {
        (self.model.typed.game.as_ref())
            .and_then(|g| g.sram)
            .unwrap_or(sav::BANK)
    }

    /// `save(slot)`: the slot holds the `saved` vars as they are now; a
    /// slot past the layout's count is left alone, as the ROM leaves it.
    pub(crate) fn save_slot(&mut self, slot: &Val, at: &str) -> R<()> {
        let slot = slot_of(slot, at)?;
        let mut records: Vec<Record> = Vec::new();
        let mut beside = Vec::new();
        for s in self.saved_vars() {
            let v = &self.world.vars[s.var];
            match image_len(s.storage) {
                Some(_) => {
                    let mut bytes = Vec::new();
                    image(v, s.storage, &mut bytes);
                    records.push((s.tag, bytes));
                }
                None => beside.push((s.tag, v.clone())),
            }
        }
        let lens: Vec<u16> = records.iter().map(|(_, b)| b.len() as u16).collect();
        let sram = self.sram_bytes();
        let layout = Layout::new(sram, &lens).ok_or_else(|| {
            Unsupported::new("a save record bigger than the save RAM's first bank", at)
        })?;
        let battery = &mut self.world.sram;
        let img = battery.image.get_or_insert_with(|| Image::blank(sram));
        if img.save(layout, slot, &records) {
            battery.beside.retain(|(s, _), _| *s != slot);
            for (tag, v) in beside {
                battery.beside.insert((slot, tag), v);
            }
        }
        Ok(())
    }

    /// `restore(slot)`: each `saved` var whose record the slot holds, at
    /// its image's length, takes it, logged as a write; false, and nothing
    /// written, for a slot with no good save.
    pub(crate) fn restore_slot(&mut self, slot: &Val, at: &str) -> R<Val> {
        let slot = slot_of(slot, at)?;
        let Some(records) = self.world.sram.image.as_ref().and_then(|i| i.restore(slot)) else {
            return Ok(Val::Num(Value::bool(false)));
        };
        let mut writes = Vec::new();
        for s in self.saved_vars() {
            let value = match image_len(s.storage) {
                Some(len) => records
                    .iter()
                    .rfind(|(t, b)| *t == s.tag && b.len() == usize::from(len))
                    .map(|(_, b)| from_image(b, s.storage).0),
                None => self.world.sram.beside.get(&(slot, s.tag)).cloned(),
            };
            if let Some(v) = value {
                writes.push((s.var, v));
            }
        }
        for (i, v) in writes {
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
        let slot = slot_of(slot, at)?;
        let held = (self.world.sram.image.as_ref()).is_some_and(|i| i.has_save(slot));
        Ok(Val::Num(Value::bool(held)))
    }
}

/// A slot is a `u8` (05 ▸ Save/SRAM).
fn slot_of(v: &Val, at: &str) -> R<u8> {
    Ok(v.int(at)? as u8)
}

/// The bytes a value of `s` takes in its layout image (06 ▸ Data layout:
/// each scalar little-endian at its width, a vector's x then y, a record's
/// fields and an array's elements in order); None for storage with no
/// image.
fn image_len(s: &Storage) -> Option<u16> {
    match s {
        Storage::Scalar(t) | Storage::Vec2(t) => {
            let n = t.bytes() as u16;
            Some(if matches!(s, Storage::Vec2(_)) {
                2 * n
            } else {
                n
            })
        }
        Storage::Array(e, n) => image_len(e)?.checked_mul(u16::try_from(*n).ok()?),
        Storage::Record(_, fields) => fields
            .iter()
            .try_fold(0u16, |acc, f| acc.checked_add(image_len(f)?)),
        // A union: its tag byte, then its largest payload's bytes (06 ▸ Data
        // layout; patterns.md Errata 126, 173).
        Storage::Union(_, variants) => {
            let mut most = 0u16;
            for fields in variants {
                let n = fields
                    .iter()
                    .try_fold(0u16, |acc, f| acc.checked_add(image_len(f)?))?;
                most = most.max(n);
            }
            most.checked_add(1)
        }
        _ => None,
    }
}

/// `v`'s layout image, of storage `s`, which [`image_len`] accepts.
fn image(v: &Val, s: &Storage, out: &mut Vec<u8>) {
    match (v, s) {
        (Val::Num(n), Storage::Scalar(t)) => out.extend(t.to_le_bytes(n.raw())),
        (Val::Vec2(x, y), Storage::Vec2(t)) => {
            out.extend(t.to_le_bytes(x.raw()));
            out.extend(t.to_le_bytes(y.raw()));
        }
        (Val::Array(vs), Storage::Array(e, _)) => vs.iter().for_each(|v| image(v, e, out)),
        (Val::Record(vs), Storage::Record(_, fs)) => {
            vs.iter().zip(fs).for_each(|(v, f)| image(v, f, out));
        }
        // The tag, the variant's fields, then zeros to the largest payload,
        // as the ROM's construction leaves them (ldh-lower unions.rs).
        (Val::Variant(tag, payload), Storage::Union(_, variants))
            if (*tag as usize) < variants.len() =>
        {
            let start = out.len();
            out.push(*tag as u8);
            let fs = &variants[*tag as usize];
            payload.iter().zip(fs).for_each(|(v, f)| image(v, f, out));
            let len = image_len(s).map_or(0, usize::from);
            out.resize(start + len, 0);
        }
        // A value and storage that disagree are a mistyped tree, which the
        // run would have stopped at before; its image is zeros.
        _ => out.extend(std::iter::repeat_n(0, image_len(s).map_or(0, usize::from))),
    }
}

/// The value of storage `s` whose image starts `bytes`, and the bytes
/// past it.
fn from_image<'b>(bytes: &'b [u8], s: &Storage) -> (Val, &'b [u8]) {
    match s {
        Storage::Scalar(t) => {
            let (v, rest) = scalar_at(bytes, *t);
            (Val::Num(v), rest)
        }
        Storage::Vec2(t) => {
            let (x, rest) = scalar_at(bytes, *t);
            let (y, rest) = scalar_at(rest, *t);
            (Val::Vec2(x, y), rest)
        }
        Storage::Array(e, n) => {
            let mut rest = bytes;
            let mut vs = Vec::with_capacity(*n);
            for _ in 0..*n {
                let (v, r) = from_image(rest, e);
                vs.push(v);
                rest = r;
            }
            (Val::Array(vs), rest)
        }
        Storage::Record(_, fs) => {
            let mut rest = bytes;
            let mut vs = Vec::with_capacity(fs.len());
            for f in fs {
                let (v, r) = from_image(rest, f);
                vs.push(v);
                rest = r;
            }
            (Val::Record(vs), rest)
        }
        // The variant the tag names, its fields from the bytes after it, the
        // rest of the payload skipped. A tag past the variants, which only
        // another writer leaves, reads as the first variant.
        Storage::Union(_, variants) => {
            let len = image_len(s).map_or(0, usize::from).min(bytes.len());
            let (head, past) = bytes.split_at(len);
            let tag = head.first().map_or(0, |&t| usize::from(t));
            let tag = if tag < variants.len() { tag } else { 0 };
            let mut rest = head.get(1..).unwrap_or(&[]);
            let mut vs = Vec::new();
            for f in variants.get(tag).map_or(&[][..], |v| v) {
                let (v, r) = from_image(rest, f);
                vs.push(v);
                rest = r;
            }
            (Val::Variant(tag as u32, vs), past)
        }
        // image_len refuses every other storage, so no record is read as it.
        _ => (Val::Unit, bytes),
    }
}

/// A scalar of type `t` read little-endian, wrapped to its type (a
/// `bool` byte other than 0 or 1, which only another writer leaves, keeps
/// its low bit).
fn scalar_at(bytes: &[u8], t: Scalar) -> (Value, &[u8]) {
    let n = t.bytes().min(bytes.len());
    let (head, rest) = bytes.split_at(n);
    let raw = head
        .iter()
        .rev()
        .fold(0i128, |acc, &b| (acc << 8) | i128::from(b));
    (Value::new(t.wrap(raw), t), rest)
}
