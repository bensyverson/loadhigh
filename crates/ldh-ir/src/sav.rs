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
//! A text's value bytes are not its WRAM copy's: they are a count and up
//! to [`TEXT_CAP`] Unicode scalars, two bytes each ([`glyph_code`]), the
//! BMP, zero-padded to [`TEXT_RECORD`] bytes, and its type form spells
//! the capacity (`text128`), so a change to the record's shape gives the
//! var another tag (question 996 (a)). The scalars are the glyphs the
//! text shows when saved, its holes read then (question 772 (b)); on the
//! ROM the place's own glyphs map through the build's glyph table, and
//! the interpreter writes its value's glyphs as their codes with no
//! table at all, so a save made by one build restores in another, a
//! scalar the build's glyphs lack restoring as a blank on both executors.
//!
//! The layout is the build's: under `game { save_slots: N }` the stride
//! is what of the save RAM the header leaves divided by N, so a rebuild
//! that keeps N keeps every slot where it was (rulings ▸ Hundred-ninth
//! round 1); with no count the stride is the saved set's records and the
//! slot count what of the RAM the header leaves divided by it. A reader
//! takes the layout the header names, so a save made under another build
//! still restores; a save under a layout other than the header's starts
//! the header over, every other slot emptied. A 32 KiB save RAM's four
//! 8 KiB banks are all the layout's (question 771 (b)): a slot may begin
//! past the first bank and a record may straddle two, which the ROM's
//! save code pages across (ldh-gb saves.asm).
//!
//! A slot's checksum covers its records through the end tag, which may
//! fall short of its stride; a reader finds them by walking the records
//! (a slot whose records reach no end tag within the stride holds no
//! save). A save writes in an order that makes a save cut off anywhere
//! read as the old save, the new one or none (review rv165 F4;
//! [`Image::writes`]): the slot's checksum zeroed first, the records, then
//! the checksum; a header started over zeroes its checksums before it
//! writes its own bytes. The ROM's save code writes in the same order.
//!
//! Which types a `saved` var may hold, and the bytes each takes, is
//! [`image_len`]: the one rule both executors read.

use std::ops::Range;

use crate::ast::{AssetData, AssetKind, Glyph, Program, Type};
use crate::lir::{CURSOR_GLYPH, HOLE_GLYPHS, MORE_GLYPH};

mod saveable;
pub use saveable::{Unsaveable, handle_map, image_len, map_handle};

/// The image's first bytes.
pub const MAGIC: [u8; 4] = *b"LDHS";
/// The format's edition, the header's fifth byte.
pub const EDITION: u8 = 1;
/// The header's bytes before the checksums: magic, edition, slot count
/// and stride.
pub const HEADER_FIXED: u16 = 8;
/// One 8 KiB bank of the save RAM, MBC5's at `$A000` with one RAM bank
/// mapped: the smallest save RAM there is (an 8 KiB game's whole), and
/// the size a game without `sram:` is given.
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
/// The most scalars a saved text's record holds (question 996 (a)): the
/// BMP's two bytes each, a fixed capacity so a slot's layout does not
/// move with a name's length. The same bound as a stored template's
/// copied glyphs (`lir::GLYPH_COPY`), the most a text's showing writes.
pub const TEXT_CAP: u16 = 128;
/// A saved text's record value: a count and [`TEXT_CAP`] two-byte
/// scalars, zero-padded past the count.
pub const TEXT_RECORD: u16 = 1 + 2 * TEXT_CAP;
/// The Private Use block's first code, which a glyph the BMP cannot
/// spell takes (a char past U+FFFF, a named glyph): question 996's
/// applied call, so a save never refuses such a glyph.
pub const PUA_FIRST: u32 = 0xE000;
/// The Private Use block's codes.
pub const PUA_CODES: u32 = 0x1900;

/// The blank's code in a saved text's record: its own, not 0 (review rv226
/// F7). 0 is no glyph's code — NUL is the blank and the build never
/// numbers it — so a record an earlier build wrote with a blank as 0 still
/// restores as the blank, while a font that numbers U+FFFF, whose code is
/// this, is refused where a text is saved (`ldh-lower saves.rs ▸
/// check_codes`).
pub const BLANK_CODE: u16 = 0xFFFF;

/// A glyph's two bytes in a saved text's record: the blank's own code
/// ([`BLANK_CODE`]); a char's code point while it is of the BMP, else a
/// Private Use code — a char past U+FFFF by `0xE000 + (c − 0x10000) mod
/// 6400`, a named glyph by a fold of its name into the same block — a
/// pure function of the glyph, so the interpreter writes the same bytes
/// the ROM's glyph table maps its numbers to without knowing the
/// numbering. A build refuses two glyphs whose codes collide, and a glyph
/// whose code is the blank's (ldh-lower saves.rs).
pub fn glyph_code(g: &Glyph) -> u16 {
    let pua = |x: u32| (PUA_FIRST + (x % PUA_CODES)) as u16;
    match g {
        Glyph::Char(c) => match u32::from(*c) {
            // NUL is the blank: the build numbers no NUL glyph, and a
            // blank cell draws tile 0.
            0 => BLANK_CODE,
            n if n <= 0xFFFF => n as u16,
            n => pua(n - 0x10000),
        },
        Glyph::Named(name) => {
            let mut h: u32 = PUA_CODES;
            for b in name.bytes() {
                h = (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
            }
            pua(h)
        }
    }
}

/// What a scalar this build's glyphs lack restores as, on both executors
/// (question 996 (a)): a blank cell, whose glyph is NUL and whose code is
/// [`BLANK_CODE`]. NUL is never a glyph the build numbers, so a text's
/// `\u{0}` draws the blank tile.
pub const BLANK_GLYPH: char = '\u{0}';

/// The glyph a saved text's code spells through `glyphs`, the list a host
/// hands ([`save_glyphs`]): the one whose [`glyph_code`] it is, as the
/// ROM's restore searches its table. None for a code the list lacks, which
/// restores as [`BLANK_GLYPH`].
pub fn glyph_of_code(code: u16, glyphs: &[Glyph]) -> Option<&Glyph> {
    glyphs.iter().find(|g| glyph_code(g) == code)
}

/// The glyphs a program's texts show, each once, in the order met: the list
/// a host hands a run's `RunOptions::save_glyphs`, which a restore maps a
/// saved text's codes back through (05 ▸ Save/SRAM; question 996 (a)).
/// [`glyph_code`] is a pure function of the glyph, so a record's code finds
/// its glyph through this list as it finds it through the build's glyph
/// table, whatever the numbering — the one source both the hosts (`ldh
/// run`, `ldh test`) and a test that plays a saved text read, so no host
/// can disagree with another about what a code spells. Every glyph the
/// build numbers is one of these: a text shows it, a hole writes it, a
/// test's `set` stores it, or a text wait's own drawing does (a `menu`'s
/// cursor, a `say`'s more arrow, their blank cells:
/// `ldh-lower/tests/it/save_glyphs.rs` holds the two lists to that). A
/// named glyph, which has no character and which no build numbers yet
/// (every text path's lowering refuses it by name, `ldh-lower text_store.rs
/// ▸ glyph_chars`), is one too: the interpreter's own saves hold one's
/// code, and only a list of glyphs can spell it back (leaf `gkIazN`).
pub fn save_glyphs(p: &Program) -> Vec<Glyph> {
    let mut walk = TextGlyphs {
        program: p,
        out: Vec::new(),
        seen: Default::default(),
    };
    for g in &p.globals {
        if let Some(v) = &g.value {
            walk.expr(v);
        }
    }
    for r in &p.records {
        for f in &r.fields {
            if let Some(d) = &f.default {
                walk.expr(d);
            }
        }
    }
    for u in &p.unions {
        for v in &u.variants {
            for f in &v.fields {
                if let Some(d) = &f.default {
                    walk.expr(d);
                }
            }
        }
    }
    for t in &p.tables {
        for r in &t.rows {
            for c in &r.cells {
                walk.expr(c);
            }
        }
    }
    for s in &p.scenes {
        for f in &s.fields {
            if let Some(d) = &f.default {
                walk.expr(d);
            }
        }
        walk.block(&s.script.block);
        for h in &s.handlers {
            if let Some(w) = &h.when {
                walk.expr(w);
            }
            walk.block(&h.body.block);
        }
    }
    for k in &p.kinds {
        // A kind's and a scene's field defaults are texts the lowering
        // numbers and cannot fold (ldh-lower field_defaults.rs), so the
        // table holds their glyphs (review rv234 F1).
        for f in &k.fields {
            if let Some(d) = &f.decl.default {
                walk.expr(d);
            }
        }
        walk.block(&k.script.block);
        for h in &k.handlers {
            if let Some(w) = &h.when {
                walk.expr(w);
            }
            walk.block(&h.body.block);
        }
    }
    for r in &p.rasters {
        for b in &r.bands {
            walk.expr(&b.value);
        }
    }
    for c in &p.callables {
        for prm in &c.params {
            if let Some(d) = &prm.default {
                walk.expr(d);
            }
        }
        walk.block(&c.body.block);
    }
    // A test's `set` stores a text the host saves and restores, though no
    // scene code shows it (leaf `esb4Vs`).
    for t in &p.tests {
        walk.block(&t.body.block);
    }
    walk.out
}

/// [`save_glyphs`]'s walk: each text expression's glyphs, in order.
struct TextGlyphs<'p> {
    program: &'p Program,
    out: Vec<Glyph>,
    seen: std::collections::HashSet<Glyph>,
}

impl TextGlyphs<'_> {
    fn block(&mut self, b: &crate::ast::Block) {
        let mut each = |s: &crate::ast::Stmt| {
            // `clear(layer)` fills each row with the game font's space
            // (glyphs.rs ▸ number; clears.rs).
            if let crate::ast::StmtKind::Call(c) = &s.kind
                && matches!(
                    c.callee,
                    crate::ast::Callee::Builtin(crate::ast::Builtin::Clear(_))
                )
            {
                self.add(Glyph::Char(' '));
            }
            // A test's `set` stores its value, which may be a text; its
            // other statements only read (`shown`, `tick`, `expect`).
            if let crate::ast::StmtKind::Test(crate::ast::TestStmt::Set { place, value }) = &s.kind
            {
                self.expr(value);
                for r in crate::reach::place_exprs(place) {
                    self.expr(r);
                }
            }
            if let crate::ast::StmtKind::Await(w) = &s.kind {
                self.wait(w);
            }
            for r in crate::reach::stmt_roots(s) {
                self.expr(r);
            }
        };
        crate::reach::visit(b, &mut each);
    }

    fn expr(&mut self, e: &crate::ast::Expr) {
        match &e.kind {
            crate::ast::ExprKind::Text(g) => self.glyphs(g),
            crate::ast::ExprKind::Await(w) => self.wait(w),
            crate::ast::ExprKind::Template(parts) => {
                for part in parts {
                    match part {
                        crate::ast::TemplatePart::Text(g) => self.glyphs(g),
                        // A hole writes the glyphs its shape does, as the
                        // lowering numbers them (`lir::hole_shape`).
                        crate::ast::TemplatePart::Hole { value, format } => {
                            for c in self.hole_glyphs(value, format.as_deref()) {
                                self.add(Glyph::Char(c));
                            }
                        }
                    }
                }
            }
            _ => {}
        }
        for x in crate::reach::expr_children(e) {
            self.expr(x);
        }
    }

    /// The glyphs a hole writes. A hole the lowering refuses (a row with
    /// no name, a format it does not know) still runs on the interpreter,
    /// which shows a name where it has one and a number otherwise: those
    /// get every name the type holds and every number glyph.
    fn hole_glyphs(&self, value: &crate::ast::Expr, format: Option<&str>) -> Vec<char> {
        match crate::lir::hole_shape(self.program, &value.ty, format) {
            Ok(shape) => shape.glyphs(),
            Err(_) => crate::lir::named_members(self.program, &value.ty)
                .into_iter()
                .flatten()
                .flatten()
                .flat_map(|n| n.chars().collect::<Vec<_>>())
                .chain(HOLE_GLYPHS)
                .collect(),
        }
    }

    /// The glyphs a text wait's own drawing numbers beside its texts: a
    /// `say`'s (or a `dialog`'s) more arrow [`MORE_GLYPH`] and its box
    /// rows' blanks, and a `menu`'s (or a `dialog` choice's) cursor
    /// [`CURSOR_GLYPH`] and blanks, which no text value shows (ldh-lower
    /// say_waits.rs and text_menus.rs number them).
    fn wait(&mut self, w: &crate::ast::Wait) {
        match w {
            crate::ast::Wait::Say { .. } => {
                self.add(Glyph::Char(MORE_GLYPH));
                self.add(Glyph::Char(' '));
            }
            crate::ast::Wait::Dialog { choice, .. } => {
                self.add(Glyph::Char(MORE_GLYPH));
                self.add(Glyph::Char(' '));
                if choice.is_some() {
                    self.add(Glyph::Char(CURSOR_GLYPH));
                }
            }
            crate::ast::Wait::Menu(m) => {
                // Every item is drawn on a row blanked around it, cursor
                // or not; a `cursor NAME` draws the sprite instead.
                self.add(Glyph::Char(' '));
                if !m
                    .options
                    .iter()
                    .any(|o| matches!(o, crate::ast::MenuOption::Cursor(_)))
                {
                    self.add(Glyph::Char(CURSOR_GLYPH));
                }
            }
            crate::ast::Wait::Task(_) | crate::ast::Wait::Fade { .. } => {}
        }
    }

    fn glyphs(&mut self, g: &crate::ast::Glyphs) {
        for x in &g.0 {
            self.add(x.clone());
        }
    }

    /// A glyph no text has shown yet, the first time it is met; a named
    /// glyph has no character to stand for it, so it is its own entry.
    fn add(&mut self, g: Glyph) {
        if self.seen.insert(g.clone()) {
            self.out.push(g);
        }
    }
}

/// The game font's glyphs in number order: the save table's list, its
/// entry n the code of glyph number n (05 ▸ Save/SRAM, 09 ▸ Subsetting).
/// The game font's run is the first of `runs` — the game font's glyphs
/// first and each declared font's after (lir's `Program::fonts`) — and a
/// program that draws in no declared font has one run for every glyph,
/// so `font` is the list.
pub fn game_glyphs<'a>(font: &'a [char], runs: &[crate::lir::FontRun]) -> &'a [char] {
    let len = runs.first().map_or(font.len(), |r| usize::from(r.len));
    &font[..len]
}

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
/// any changes the tag. A text's form spells its record's capacity
/// (`text128`, question 996 (a)), so a change to the record's shape gives
/// a var of it another tag.
pub fn type_form(p: &Program, t: &Type) -> String {
    let printer = crate::ast::Printer::new(p);
    match t {
        Type::Text => format!("text{TEXT_CAP}"),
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
        // A map handle's image is its map's place among the program's
        // maps ([`map_handle`]), so its form names them in order
        // (`map(level1,level2)`): a rebuild that adds, drops or reorders a
        // map gives the var another tag, and its old record is skipped
        // rather than read as another map.
        Type::Map(_) | Type::Asset(AssetKind::Map) => {
            let maps: Vec<&str> = (p.assets.iter())
                .filter(|d| matches!(d.data, AssetData::Map(_)))
                .map(|d| d.name.as_str())
                .collect();
            format!("{}({})", printer.ty(t), maps.join(","))
        }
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
    /// Each slot's bytes: with no `save_slots`, its records and the end
    /// tag; with one, the first bank past the header divided by the count.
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
        let room = sram.checked_sub(u32::from(HEADER_FIXED))?;
        let slots = (room / (stride + 2)).min(u32::from(MAX_SLOTS));
        Some(Layout {
            slots: u8::try_from(slots).ok().filter(|&n| n > 0)?,
            stride: u16::try_from(stride).ok()?,
        })
    }

    /// The layout of a saved set whose values take `lens` bytes each in a
    /// save RAM of `sram` bytes, under `game { save_slots: N }`'s `slots`:
    /// N slots, each the save RAM past the header divided by N; with no
    /// count, [`Layout::new`]'s. None when the records and the end tag
    /// pass the stride, or for 0 slots.
    pub fn of(sram: u32, slots: Option<u8>, lens: &[u16]) -> Option<Layout> {
        let Some(slots) = slots else {
            return Layout::new(sram, lens);
        };
        let stride = Layout::fixed_stride(sram, slots)?;
        (Layout::used(lens)? <= stride).then_some(Layout { slots, stride })
    }

    /// Each slot's bytes under `save_slots: slots`: what of the save RAM
    /// the header of `slots` checksums leaves, divided by `slots`; None
    /// for 0 slots.
    pub fn fixed_stride(sram: u32, slots: u8) -> Option<u16> {
        let header = u32::from(HEADER_FIXED) + 2 * u32::from(slots);
        let room = sram.checked_sub(header)?;
        u16::try_from(room.checked_div(u32::from(slots))?).ok()
    }

    /// The most slots whose fixed stride holds a saved set of `lens`: the
    /// count [`Layout::new`] derives, 0 when not one fits.
    pub fn most_slots(sram: u32, lens: &[u16]) -> u8 {
        Layout::new(sram, lens).map_or(0, |l| l.slots)
    }

    /// A slot's records and the end tag, the bytes a save writes; None past
    /// a `u16`.
    pub fn used(lens: &[u16]) -> Option<u16> {
        let records: u32 = lens
            .iter()
            .map(|&n| u32::from(RECORD_HEAD) + u32::from(n))
            .sum();
        u16::try_from(records + 2).ok()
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

    /// The image as a save RAM of `sram` bytes: blank bytes past its end
    /// where it is shorter (a 32 KiB cartridge given an 8 KiB build's
    /// battery), cut where it is longer. Both executors then read the
    /// cartridge's whole RAM, the one the `.sav` file is checked against.
    pub fn resized(mut self, sram: u32) -> Image {
        self.bytes.resize(sram as usize, BLANK);
        self
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The layout the header names, if it holds this format's magic and
    /// edition. A slot of it is read only where it lies within the image
    /// ([`Image::has_save`]).
    pub fn header_layout(&self) -> Option<Layout> {
        let h = self.bytes.get(..usize::from(HEADER_FIXED))?;
        (h[..4] == MAGIC && h[4] == EDITION).then(|| Layout {
            slots: h[5],
            stride: u16::from_le_bytes([h[6], h[7]]),
        })
    }

    /// `save(slot)`: the records into slot `slot` under `layout`, the
    /// header started over first when it names another layout; false, and
    /// nothing written, for a slot past the count or records past the
    /// layout's stride.
    pub fn save(&mut self, layout: Layout, slot: u8, records: &[Record]) -> bool {
        let Some(writes) = self.writes(layout, slot, records) else {
            return false;
        };
        for (at, b) in writes {
            self.bytes[at] = b;
        }
        true
    }

    /// The bytes `save(slot)` writes, each address and byte in the order
    /// written, the order the ROM's save code writes them in (ldh-gb
    /// saves.asm): where the header is not `layout`'s, its checksums zeroed
    /// and then its fixed bytes; then the slot's checksum zeroed, its
    /// records and end tag, and its checksum. So a save cut off after any
    /// of them leaves each slot holding its old save, the new one or none
    /// (review rv165 F4). None where `save` writes nothing.
    pub fn writes(&self, layout: Layout, slot: u8, records: &[Record]) -> Option<Vec<(usize, u8)>> {
        let at = usize::from(layout.slot_at(slot)?);
        let mut region = Vec::with_capacity(usize::from(layout.stride));
        for (tag, value) in records {
            region.extend(tag.to_le_bytes());
            region.extend(u16::try_from(value.len()).ok()?.to_le_bytes());
            region.extend(value);
        }
        region.extend(END.to_le_bytes());
        if region.len() > usize::from(layout.stride)
            || self.bytes.len() < at + usize::from(layout.stride)
        {
            return None;
        }
        let fixed = usize::from(HEADER_FIXED);
        let mut out = Vec::new();
        if self.bytes[..fixed] != layout.header() {
            out.extend((fixed..usize::from(layout.header_len())).map(|i| (i, 0)));
            out.extend(layout.header().into_iter().enumerate());
        }
        let s = fixed + 2 * usize::from(slot);
        out.extend([(s, 0), (s + 1, 0)]);
        out.extend(region.iter().enumerate().map(|(i, &b)| (at + i, b)));
        let [lo, hi] = checksum(&region).to_le_bytes();
        out.extend([(s, lo), (s + 1, hi)]);
        Some(out)
    }

    /// Slot `slot`'s records and end tag under the header's layout, when
    /// it holds a good save: the header is this format's, the slot within
    /// its count and the image, its records reach an end tag within
    /// its stride, and its checksum is theirs.
    fn good_slot(&self, slot: u8) -> Option<Range<usize>> {
        let l = self.header_layout()?;
        if slot >= l.slots {
            return None;
        }
        let at = u32::from(l.header_len()) + u32::from(slot) * u32::from(l.stride);
        let end = at + u32::from(l.stride);
        if end > self.bytes.len() as u32 {
            return None;
        }
        let (at, end) = (at as usize, end as usize);
        let region = at..at + used(&self.bytes[at..end])?;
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

/// The bytes of a slot's records through the end tag, walking them from
/// the slot's start; None when they reach no end tag within `stride`, the
/// slot's bytes. The ROM's walk is the same (ldh-gb saves.asm ▸ SavFind).
fn used(stride: &[u8]) -> Option<usize> {
    let mut at = 0;
    loop {
        let tag = stride.get(at..at + 2)?;
        if tag == END.to_le_bytes() {
            return Some(at + 2);
        }
        let len = stride.get(at + 2..at + 4)?;
        at += usize::from(RECORD_HEAD) + usize::from(u16::from_le_bytes([len[0], len[1]]));
        if at > stride.len() {
            return None;
        }
    }
}
