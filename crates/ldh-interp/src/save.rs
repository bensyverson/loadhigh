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
//! A text's record is its glyphs' codes, two bytes each
//! ([`sav::glyph_code`], question 996 (a)): the glyphs it shows when
//! saved, its holes read then (question 772 (b)), at most
//! [`sav::TEXT_CAP`] of them, the same whole-part cut the ROM's showing
//! makes. A restore maps each code back to the glyph it spells through the
//! glyphs the program's texts show, which its host hands
//! ([`ldh_ir::sav::save_glyphs`]; a battery keeps them across its power
//! cycles) — a named glyph, which has no character, restores as itself so
//! its code saves back unchanged — and a code none of them spells restores
//! as [`sav::BLANK_GLYPH`], which saves back as the blank's own code
//! ([`sav::BLANK_CODE`]), as the ROM's glyph 0 does. A host that hands no
//! glyphs keeps every scalar, which no same-build save can make differ,
//! but draws a restored scalar past the BMP as its Private Use stand-in.
//!
//! A union's image is its layout's, the tag then the largest payload's
//! bytes (Revision 751; patterns.md Errata 173); a map handle's its map's
//! place among the program's maps, the ROM's handle byte (review rv165
//! F2). Which vars have a record is ldh-ir's one rule, `sav::image_len`,
//! which the ROM's lowering reads too: a var it refuses (an actor
//! reference, a ring, a union whose variant holds text, an asset handle
//! other than a map's) is kept beside the image, by slot and tag, for
//! this run and its power cycles alone; the ROM refuses such a var
//! (ldh-lower saves.rs), and a `.sav` file does not carry it (question
//! 772). The slots are `sav::Layout::of`'s, under `game { save_slots: N
//! }` or derived from the saved set.

use std::collections::BTreeMap;

use ldh_ir::ast::{GlobalDecl, Glyph, Glyphs, Program};
use ldh_ir::sav::{self, Image, Layout, Record};
use ldh_tables::{Scalar, Value};

use crate::error::{R, Unsupported};
use crate::exec::Exec;
use crate::place::{PlaceRef, Root};
use crate::text::{HOLE_KIND, HoleKind, Text, TextPart};
use crate::text_format::{Sink, scalar};
use crate::trail::Env;
use crate::value::{Storage, Val};

/// The save memory: the image once anything saved to it or a battery was
/// given, the values that have no image, and the glyphs this build
/// numbers.
#[derive(Clone, Debug, Default)]
pub(crate) struct Battery {
    pub image: Option<Image>,
    beside: BTreeMap<(u8, u16), Val>,
    /// The glyphs the program's texts show, a host handing them
    /// ([`ldh_ir::sav::save_glyphs`]); a restore maps a record's codes
    /// back through them, a named glyph included. None keeps every scalar.
    pub glyphs: Option<Vec<Glyph>>,
}

impl Battery {
    /// The battery a run starts with: `bytes`, a `.sav` image as a save
    /// RAM of `sram` bytes (blank past an 8 KiB build's battery, cut past
    /// a bigger one's), or none, and the glyphs the host hands where it
    /// hands them.
    pub fn given(bytes: Option<Vec<u8>>, glyphs: Option<Vec<Glyph>>, sram: u32) -> Battery {
        Battery {
            image: bytes.map(|b| Image::from_bytes(b).resized(sram)),
            beside: BTreeMap::new(),
            glyphs,
        }
    }

    /// A `.sav` file's bytes in place of the save memory, as a battery
    /// swapped for another: the values kept beside the image go with the
    /// old one, since a file never carries them (question 772). A host
    /// checks the file is the game's `sram:` before handing it.
    pub fn load(&mut self, bytes: Vec<u8>, sram: u32) {
        self.image = Some(Image::from_bytes(bytes).resized(sram));
        self.beside.clear();
    }
}

/// A `saved` var: its `vars` index, tag and storage, and its record's
/// bytes, or none where the format has no record for its type.
struct Saved<'m> {
    var: usize,
    tag: u16,
    storage: &'m Storage,
    len: Option<u16>,
}

impl Exec<'_, '_> {
    /// The `saved` vars, in the typed AST's order, by name. Takes the model so the
    /// storages it lends outlive the `&mut self` a save images through.
    fn saved_vars_of<'m>(model: &'m crate::model::Model<'m>) -> Vec<Saved<'m>> {
        let typed = model.typed;
        typed
            .globals
            .iter()
            .zip(&model.global_vars)
            .filter_map(|(g, v)| v.filter(|_| g.saved).map(|i| (g, i)))
            .map(|(g, var): (&GlobalDecl, usize)| Saved {
                var,
                tag: sav::tag(&g.name, &sav::type_form(typed, &g.ty)),
                storage: &model.vars[var].storage,
                len: sav::image_len(typed, &g.ty).ok(),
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
    pub(crate) fn save_slot(&mut self, slot: &Val, env: &mut Env, at: &str) -> R<()> {
        let slot = slot_of(slot, at)?;
        let typed = self.model.typed;
        let saved = Self::saved_vars_of(self.model);
        let mut records: Vec<Record> = Vec::new();
        let mut beside = Vec::new();
        for s in saved {
            let v = self.world.vars[s.var].clone();
            let Some(len) = s.len else {
                beside.push((s.tag, v));
                continue;
            };
            let mut bytes = Vec::new();
            self.image_of(typed, &v, s.storage, env, at, &mut bytes)?;
            if bytes.len() != usize::from(len) {
                return Err(Unsupported::new(
                    "a saved var whose storage is not its record's bytes (an interpreter defect)",
                    at,
                )
                .into());
            }
            records.push((s.tag, bytes));
        }
        records.extend(self.canvas_records());
        let lens: Vec<u16> = records.iter().map(|(_, b)| b.len() as u16).collect();
        let sram = self.sram_bytes();
        let count = typed.game.as_ref().and_then(|g| g.save_slots);
        let layout = Layout::of(sram, count, &lens).ok_or_else(|| {
            Unsupported::new("a save record bigger than a slot of the save RAM", at)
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
        let typed = self.model.typed;
        let glyphs = self.world.sram.glyphs.clone();
        let saved = Self::saved_vars_of(self.model);
        let mut writes = Vec::new();
        for s in saved {
            // D-SAVED-TAG-CLASH leaves one var a tag.
            let value = match s.len {
                Some(len) => records
                    .iter()
                    .find(|(t, b)| *t == s.tag && b.len() == usize::from(len))
                    .map(|(_, b)| from_image(typed, b, s.storage, glyphs.as_deref()).0),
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
        self.restore_canvases(&records);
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
/// fields and an array's elements in order, a map handle one byte, a text
/// [`sav::TEXT_RECORD`] — a count and its glyphs' codes); None for storage
/// with no image. A var's type passes `sav::image_len` before its storage
/// is read here.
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
        // A text: a count and up to 128 two-byte scalars (question 996
        // (a)), its glyphs' codes.
        Storage::Text => Some(sav::TEXT_RECORD),
        Storage::Asset(_) => Some(1),
        _ => None,
    }
}

impl Exec<'_, '_> {
    /// `v`'s layout image, of storage `s`, which [`image_len`] accepts,
    /// in program `p` (06 ▸ Data layout), a text's glyphs read now
    /// ([`Self::saved_run`], question 772 (b)).
    fn image_of(
        &mut self,
        p: &Program,
        v: &Val,
        s: &Storage,
        env: &mut Env,
        at: &str,
        out: &mut Vec<u8>,
    ) -> R<()> {
        match (v, s) {
            (Val::Num(n), Storage::Scalar(t)) => out.extend(t.to_le_bytes(n.raw())),
            (Val::Vec2(x, y), Storage::Vec2(t)) => {
                out.extend(t.to_le_bytes(x.raw()));
                out.extend(t.to_le_bytes(y.raw()));
            }
            (Val::Array(vs), Storage::Array(e, _)) => {
                for v in vs {
                    self.image_of(p, v, e, env, at, out)?;
                }
            }
            (Val::Record(vs), Storage::Record(_, fs)) => {
                for (v, f) in vs.iter().zip(fs) {
                    self.image_of(p, v, f, env, at, out)?;
                }
            }
            // A map handle: its map's place among the maps (sav.rs); a
            // saved handle's type is a map's, which `sav::image_len`
            // alone passes.
            (Val::Asset(a), Storage::Asset(_)) => {
                out.push(sav::map_handle(p, *a).map_or(0, |h| h as u8));
            }
            // The tag, the variant's fields, then zeros to the largest
            // payload, as the ROM's construction leaves them (ldh-lower
            // unions.rs). A union's variant holds no text: the one rule
            // refuses it.
            (Val::Variant(tag, payload), Storage::Union(_, variants))
                if (*tag as usize) < variants.len() =>
            {
                let start = out.len();
                out.push(*tag as u8);
                let fs = &variants[*tag as usize];
                for (v, f) in payload.iter().zip(fs) {
                    self.image_of(p, v, f, env, at, out)?;
                }
                let len = image_len(s).map_or(0, usize::from);
                out.resize(start + len, 0);
            }
            // A text: a count, then its glyphs' codes, zero-padded to the
            // record's bytes (question 996 (a)).
            (Val::Text(t), Storage::Text) => {
                let run = self.saved_run(t, env, at)?;
                let n = run.len().min(usize::from(sav::TEXT_CAP));
                out.push(n as u8);
                for g in &run[..n] {
                    out.extend(sav::glyph_code(g).to_le_bytes());
                }
                out.resize(out.len() + usize::from(sav::TEXT_RECORD) - 1 - 2 * n, 0);
            }
            // A value and storage that disagree are a mistyped tree,
            // which the run would have stopped at before; its image is
            // zeros.
            _ => out.extend(std::iter::repeat_n(0, image_len(s).map_or(0, usize::from))),
        }
        Ok(())
    }

    /// The glyphs a saved text's record holds: what it shows when saved,
    /// its holes read then (question 772 (b)), at most [`sav::TEXT_CAP`]
    /// of them, a part that would pass the capacity skipped whole and the
    /// rest with it, as the ROM's showing stops at its buffer's end
    /// (textstore.asm ▸ TsFits).
    fn saved_run(&mut self, t: &Text, env: &mut Env, at: &str) -> R<Vec<Glyph>> {
        let mut out = SavedRun::default();
        self.render_into(t, env, at, &mut Vec::new(), &mut out)?;
        Ok(out.glyphs)
    }
}

/// A saved text's glyphs, cut as the ROM's showing cuts.
#[derive(Default)]
struct SavedRun {
    glyphs: Vec<Glyph>,
    /// A part that did not fit, which ends the run as the ROM's `.stop`.
    full: bool,
}

impl Sink for SavedRun {
    fn full(&self) -> bool {
        self.full
    }

    fn glyphs(&mut self, g: &Glyphs, _at: &str) -> R<()> {
        if self.glyphs.len() + g.len() > usize::from(sav::TEXT_CAP) {
            self.full = true;
            return Ok(());
        }
        self.glyphs.extend(g.0.iter().cloned());
        Ok(())
    }

    fn value(&mut self, v: &Val, kind: HoleKind, format: Option<&str>, at: &str) -> R<()> {
        let shown = match v {
            Val::Num(n) => scalar(kind, *n, format, at),
            _ => None,
        };
        match shown {
            Some(Ok(s)) => self.glyphs(&Glyphs::plain(&s), at),
            // A hole the renderer does not draw: the ROM's lowering
            // refuses the program, so only an interpreter-only run meets
            // one here.
            _ => Err(Unsupported::new(HOLE_KIND, at).into()),
        }
    }
}

/// The value of storage `s` whose image starts `bytes`, and the bytes
/// past it, in program `p`, `glyphs` the glyphs this build numbers for a
/// text's codes to map back through a host's list ([`sav::glyph_of_code`]).
fn from_image<'b>(
    p: &Program,
    bytes: &'b [u8],
    s: &Storage,
    glyphs: Option<&[Glyph]>,
) -> (Val, &'b [u8]) {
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
                let (v, r) = from_image(p, rest, e, glyphs);
                vs.push(v);
                rest = r;
            }
            (Val::Array(vs), rest)
        }
        Storage::Record(_, fs) => {
            let mut rest = bytes;
            let mut vs = Vec::with_capacity(fs.len());
            for f in fs {
                let (v, r) = from_image(p, rest, f, glyphs);
                vs.push(v);
                rest = r;
            }
            (Val::Record(vs), rest)
        }
        // A text: a count, then each code's glyph, at most
        // [`sav::TEXT_CAP`] of them however many the record claims, then
        // the record's zero padding. A code the host's glyphs lack —
        // a save made by another build — restores as
        // [`sav::BLANK_GLYPH`], as it does on the ROM; with no glyphs
        // handed, every code the char it decodes to keeps, which no
        // same-build save can make differ but a code past the BMP draws
        // as its Private Use stand-in.
        Storage::Text => {
            let len = usize::from(sav::TEXT_RECORD).min(bytes.len());
            let (head, past) = bytes.split_at(len);
            let count = usize::from(head.first().map_or(0, |&c| c.min(sav::TEXT_CAP as u8)));
            let mut gs = Vec::with_capacity(count);
            for s in head[1..1 + 2 * count].as_chunks::<2>().0 {
                let code = u16::from_le_bytes(*s);
                let glyph = match glyphs {
                    // The build's glyphs: the one whose code this is, a
                    // named glyph as itself, a code the build lacks the
                    // blank.
                    Some(gs) => sav::glyph_of_code(code, gs)
                        .cloned()
                        .unwrap_or(Glyph::Char(sav::BLANK_GLYPH)),
                    // No glyphs handed: the blank's own code is the blank
                    // (NUL is never numbered, so no glyph shares it), and
                    // any other the char it decodes to, a surrogate or
                    // past the BMP the blank.
                    None if code == sav::BLANK_CODE => Glyph::Char(sav::BLANK_GLYPH),
                    None => char::from_u32(u32::from(code))
                        .map_or(Glyph::Char(sav::BLANK_GLYPH), Glyph::Char),
                };
                gs.push(glyph);
            }
            (Val::Text(Text(vec![TextPart::Glyphs(Glyphs(gs))])), past)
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
                let (v, r) = from_image(p, rest, f, glyphs);
                vs.push(v);
                rest = r;
            }
            (Val::Variant(tag as u32, vs), past)
        }
        // A map handle: the map at that place. One past the maps, which
        // only another writer leaves (the tag names the maps), reads as the
        // first.
        Storage::Asset(_) => {
            let (head, rest) = bytes.split_at(bytes.len().min(1));
            let handle = head.first().map_or(0, |&h| usize::from(h));
            let map = sav::handle_map(p, handle).or_else(|| sav::handle_map(p, 0));
            (Val::Asset(map.unwrap_or(ldh_ir::ast::AssetId(0))), rest)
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
