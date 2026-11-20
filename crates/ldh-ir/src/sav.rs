//! The save RAM's format, the `.sav` image (05 ▸ Save/SRAM, Revision 690;
//! rulings ▸ Hundred-seventh round 5): the one definition the
//! interpreter's save memory and the ROM's save code (ldh-gb save.asm)
//! share, so a slot the interpreter saves is byte for byte the slot the
//! ROM saves.
//!
//! The image is the cartridge's save RAM. Its first bank holds a header:
//! [`MAGIC`], [`EDITION`], the slot count, the stride (each slot's bytes,
//! little-endian) and a checksum per slot (little-endian, 0 for a slot with
//! no save), then the slots, one stride apart. A slot is a run of records,
//! each a 2-byte tag ([`tag`]: the `saved` var's name and type), a 2-byte
//! length and the var's value bytes (its layout image, the bytes its WRAM
//! copy holds), ending with tag [`END`]. A reader copies the records whose
//! tag it knows at the length it expects and skips the rest, so a rebuild
//! that adds or removes a `saved` var keeps the others' saves, and a var
//! whose type changed is never read as its new type.
//!
//! The layout follows the build's saved set: the stride is its records,
//! and the slot count what of the first bank the header leaves divided by
//! it. A reader takes the layout the header names, so a save made under
//! another build still restores; a save under a layout other than the
//! header's starts the header over, every other slot emptied.

use std::ops::Range;

use crate::ast::{Program, Type};

/// The image's first bytes.
pub const MAGIC: [u8; 4] = *b"LDHS";
/// The format's edition, the header's fifth byte.
pub const EDITION: u8 = 1;
/// The header's bytes before the checksums: magic, edition, slot count
/// and stride.
pub const HEADER_FIXED: u16 = 8;
/// The bytes the slots are laid in: the save RAM's first bank, the one
/// MBC5 maps at `$A000` with RAM bank 0 (a 32 KiB save RAM's other banks
/// are unused; question 771).
pub const BANK: u32 = 0x2000;
/// The most slots: a slot count is a byte.
pub const MAX_SLOTS: u16 = 255;
/// The tag that ends a slot's records; no var's tag is 0.
pub const END: u16 = 0;
/// A record's bytes before its value: its tag and its length.
pub const RECORD_HEAD: u16 = 4;
/// The checksum's starting value, so a slot of zero bytes does not sum
/// to zero.
pub const CHECKSUM_SEED: u16 = 0x4C48;

/// A `saved` var's tag: FNV-1a over its name, `:` and its type's form
/// ([`type_form`]), folded to 16 bits; never [`END`].
pub fn tag(name: &str, form: &str) -> u16 {
    let mut h: u32 = 0x811C_9DC5;
    for b in name
        .bytes()
        .chain(std::iter::once(b':'))
        .chain(form.bytes())
    {
        h ^= u32::from(b);
        h = h.wrapping_mul(0x0100_0193);
    }
    match ((h >> 16) ^ (h & 0xFFFF)) as u16 {
        END => 1,
        t => t,
    }
}

/// A type's form for its tag: as an annotation writes it, with a record's
/// fields (`Name{a:u8,b:fx}`), an enum's members (`Name(a,b)`) and a union's
/// variants and payloads (`Name(A,B{x:u8})`) spelled out, so a change to
/// any changes the tag.
pub fn type_form(p: &Program, t: &Type) -> String {
    let printer = crate::ast::Printer::new(p);
    match t {
        Type::Record(id) => {
            let d = &p.records[id.index()];
            let fields: Vec<String> = d
                .fields
                .iter()
                .map(|f| format!("{}:{}", f.name, type_form(p, &f.ty)))
                .collect();
            format!("{}{{{}}}", d.name, fields.join(","))
        }
        Type::Enum(id) => {
            let d = &p.enums[id.index()];
            format!("{}({})", d.name, d.members.join(","))
        }
        // A union's variants, each with its payload's fields as a record's
        // (`Name(Dot,Box{w:u8,h:u8})`; Revision 751).
        Type::Union(id) => {
            let d = &p.unions[id.index()];
            let variants: Vec<String> = d
                .variants
                .iter()
                .map(|v| {
                    if v.fields.is_empty() {
                        return v.name.clone();
                    }
                    let fields: Vec<String> = v
                        .fields
                        .iter()
                        .map(|f| format!("{}:{}", f.name, type_form(p, &f.ty)))
                        .collect();
                    format!("{}{{{}}}", v.name, fields.join(","))
                })
                .collect();
            format!("{}({})", d.name, variants.join(","))
        }
        Type::Array(elem, n) => format!("{}[{n}]", type_form(p, elem)),
        Type::Optional(inner) => format!("{}?", type_form(p, inner)),
        other => printer.ty(other),
    }
}

/// A slot region's checksum: its bytes summed into a `u16` from
/// [`CHECKSUM_SEED`], wrapping, a sum of 0 taken as 1 (0 marks no save).
pub fn checksum(region: &[u8]) -> u16 {
    let sum = region
        .iter()
        .fold(CHECKSUM_SEED, |s, &b| s.wrapping_add(u16::from(b)));
    if sum == 0 { 1 } else { sum }
}

/// Where a build's slots lie.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub slots: u8,
    /// Each slot's bytes: its records and the end tag.
    pub stride: u16,
}

impl Layout {
    /// The layout of a saved set whose values take `lens` bytes each, in a
    /// save RAM of `sram` bytes; None when not one slot fits.
    pub fn new(sram: u32, lens: &[u16]) -> Option<Layout> {
        let records: u32 = lens
            .iter()
            .map(|&n| u32::from(RECORD_HEAD) + u32::from(n))
            .sum();
        let stride = records + 2;
        let room = sram.min(BANK).checked_sub(u32::from(HEADER_FIXED))?;
        let slots = (room / (stride + 2)).min(u32::from(MAX_SLOTS));
        Some(Layout {
            slots: u8::try_from(slots).ok().filter(|&n| n > 0)?,
            stride: u16::try_from(stride).ok()?,
        })
    }

    /// The header's bytes: the fixed part and the checksums.
    pub fn header_len(self) -> u16 {
        HEADER_FIXED + 2 * u16::from(self.slots)
    }

    /// Slot `slot`'s first byte; None past the slot count.
    pub fn slot_at(self, slot: u8) -> Option<u16> {
        (slot < self.slots).then(|| self.header_len() + u16::from(slot) * self.stride)
    }

    /// The header's fixed part.
    pub fn header(self) -> [u8; HEADER_FIXED as usize] {
        let [s0, s1] = self.stride.to_le_bytes();
        let [m0, m1, m2, m3] = MAGIC;
        [m0, m1, m2, m3, EDITION, self.slots, s0, s1]
    }
}

/// A record: a tag and its value's bytes.
pub type Record = (u16, Vec<u8>);

/// The save RAM's bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    bytes: Vec<u8>,
}

/// What a never-written save RAM holds: gbcli's cartridge RAM at power-on
/// (SameBoy fills it with `$FF`).
pub const BLANK: u8 = 0xFF;

impl Image {
    /// A save RAM of `sram` bytes that holds no save.
    pub fn blank(sram: u32) -> Image {
        Image {
            bytes: vec![BLANK; sram as usize],
        }
    }

    /// A save RAM's bytes, as a `.sav` file holds them.
    pub fn from_bytes(bytes: Vec<u8>) -> Image {
        Image { bytes }
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The layout the header names, if it holds this format's magic and
    /// edition. A slot of it is read only where it lies within the first
    /// bank ([`Image::has_save`]).
    pub fn header_layout(&self) -> Option<Layout> {
        let h = self.bytes.get(..usize::from(HEADER_FIXED))?;
        (h[..4] == MAGIC && h[4] == EDITION).then(|| Layout {
            slots: h[5],
            stride: u16::from_le_bytes([h[6], h[7]]),
        })
    }

    /// `save(slot)`: the records into slot `slot` under `layout`, the
    /// header started over first when it names another layout; false, and
    /// nothing written, for a slot past the count or records that are not
    /// the layout's stride.
    pub fn save(&mut self, layout: Layout, slot: u8, records: &[Record]) -> bool {
        let Some(at) = layout.slot_at(slot) else {
            return false;
        };
        let mut region = Vec::with_capacity(usize::from(layout.stride));
        for (tag, value) in records {
            region.extend(tag.to_le_bytes());
            region.extend((value.len() as u16).to_le_bytes());
            region.extend(value);
        }
        region.extend(END.to_le_bytes());
        if region.len() != usize::from(layout.stride)
            || self.bytes.len() < usize::from(at) + region.len()
        {
            return false;
        }
        if self.bytes[..usize::from(HEADER_FIXED)] != layout.header() {
            self.bytes[..usize::from(HEADER_FIXED)].copy_from_slice(&layout.header());
            let sums = usize::from(HEADER_FIXED)..usize::from(layout.header_len());
            self.bytes[sums].fill(0);
        }
        let at = usize::from(at);
        self.bytes[at..at + region.len()].copy_from_slice(&region);
        let sum = checksum(&region).to_le_bytes();
        let s = usize::from(HEADER_FIXED) + 2 * usize::from(slot);
        self.bytes[s..s + 2].copy_from_slice(&sum);
        true
    }

    /// Slot `slot`'s region under the header's layout, when it holds a
    /// good save: the header is this format's, the slot within its count
    /// and the first bank, and its checksum the region's.
    fn good_slot(&self, slot: u8) -> Option<Range<usize>> {
        let l = self.header_layout()?;
        if slot >= l.slots {
            return None;
        }
        let at = u32::from(l.header_len()) + u32::from(slot) * u32::from(l.stride);
        let end = at + u32::from(l.stride);
        if end > (self.bytes.len() as u32).min(BANK) {
            return None;
        }
        let region = at as usize..end as usize;
        let s = usize::from(HEADER_FIXED) + 2 * usize::from(slot);
        let stored = u16::from_le_bytes([self.bytes[s], self.bytes[s + 1]]);
        (stored == checksum(&self.bytes[region.clone()])).then_some(region)
    }

    /// `has_save(slot)`.
    pub fn has_save(&self, slot: u8) -> bool {
        self.good_slot(slot).is_some()
    }

    /// `restore(slot)`'s records, in slot order, every tag included (the
    /// reader keeps the ones it knows); None for a slot with no good save.
    /// The walk ends at the end tag or at a record that would run past the
    /// slot.
    pub fn restore(&self, slot: u8) -> Option<Vec<Record>> {
        let region = &self.bytes[self.good_slot(slot)?];
        let mut out = Vec::new();
        let mut at = 0;
        while at + usize::from(RECORD_HEAD) <= region.len() {
            let tag = u16::from_le_bytes([region[at], region[at + 1]]);
            if tag == END {
                break;
            }
            let len = usize::from(u16::from_le_bytes([region[at + 2], region[at + 3]]));
            let start = at + usize::from(RECORD_HEAD);
            if start + len > region.len() {
                break;
            }
            out.push((tag, region[start..start + len].to_vec()));
            at = start + len;
        }
        Some(out)
    }
}
