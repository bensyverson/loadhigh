//! The built-in text waits on the ROM, `await say`, `await dialog` and
//! `await menu` (04 §7 ▸ Fonts in text, §9; patterns.md Errata 111): each
//! site's state and what it draws, every glyph run a literal of
//! [`super::Program::texts`] and every cell a video-memory address, so the
//! backend's step (ldh-gb textwait.asm) reads them as data. What the
//! interpreter decides at the `await` (the wrap into pages, a menu's first
//! cursor and its disabled items) is decided here, at compile time.

use serde::{Deserialize, Serialize};

/// The bytes of one site's state in work RAM (ldh-gb textwait.asm ▸ the
/// state's layout).
pub const TEXT_WAIT_STATE: u16 = 20;

/// A `menu`'s cursor glyph, drawn in the cell before the item the cursor is
/// on (ldh-interp menu.rs; the lowering numbers it, text_menus.rs).
pub const CURSOR_GLYPH: char = '\u{25B6}';

/// A `say`'s more glyph, drawn on the box's last row while pages remain
/// (ldh-interp say.rs; the lowering numbers it, say_waits.rs).
pub const MORE_GLYPH: char = '\u{25BC}';

/// A message box row's cells, from column 0 (question 495 (a); 04 §7 ▸
/// Fonts in text): the fixed layer's window, 20 columns.
pub const BOX_COLS: usize = 20;

/// The column a box's text starts in: column 1, past the row's first
/// cell.
pub const BOX_TEXT_COL: i64 = 1;

/// The column a `say`'s more glyph takes on the box's last row: column 19.
pub const BOX_MORE_COL: i64 = 19;

/// The glyphs a box row holds from [`BOX_TEXT_COL`]: 18, its 20 cells
/// less the first and the more glyph's. One source for the interpreter,
/// the lowering, the checker and the lint.
pub const BOX_ROW_GLYPHS: u32 = BOX_COLS as u32 - BOX_TEXT_COL as u32 - 1;

/// The fixed font's advance in pixels: 8.
pub const FIXED_GLYPH_PX: u32 = 8;

/// A box row's room in pixels at the fixed font's advance: 144.
pub const BOX_ROW_PX: u32 = BOX_ROW_GLYPHS * FIXED_GLYPH_PX;

/// The bytes of the variable-font typer's block in work RAM, `wVarType`:
/// its line buffer and its scratch (ldh-gb textvar.asm ▸ VB_*).
pub const VAR_TYPE_BYTES: u16 = 195;

/// Where `wVarType` lies in the symbol `wTextWaits`: its last
/// [`VAR_TYPE_BYTES`] bytes. The lowering places every other part of the
/// block before them (ldh-lower wait_slots.rs ▸ place) and the backend
/// reads the address here (ldh-gb text_waits.rs ▸ constants).
pub fn var_type_address(text_waits_address: u16, text_waits_bytes: u16) -> u16 {
    text_waits_address + text_waits_bytes - VAR_TYPE_BYTES
}

/// The most letters a variable-font say types in one step (04 §7 ▸ Speed,
/// Revision 1300; ldh-interp vartype.rs ▸ Typer::step, ldh-gb textvar.asm
/// ▸ VtType), unless the display-off flush lands in the tick, which bounds
/// nothing. The share bounds the letters that reach a new tile, not the
/// ones that end inside the last tile the step touched, which cost no
/// share but still cost the CPU; this bounds every letter.
///
/// Derived from textvar.asm's cycles, in M-cycles counted from the code
/// with the costliest branch at each test (a builder's reading, for Ben to
/// confirm). A step's letters may take half the 17,556 M frame, 8,778 M,
/// leaving the other half to the step's fixed work (VtBegin's clear, about
/// 1,050 a line), the tick's other trails and the VBlank handler.
///
/// - A letter that reaches a new tile costs at most C_slow = 1,113:
///   VtType's loop, the cap's test and clamp, VtRun stopping at it and the
///   return (206), VtCost (138), the share's test (21), VtDraw spilling
///   into a second tile with a 3-instruction turn (17 + 329), the
///   bookkeeping to `.typed` with the cap's count (117), and the tile's
///   record at the flush, VtTile with VtFlush's loop (285). A letter that
///   touches two new tiles costs less a tile, and the step's first letter,
///   through VtGlyph, less than through VtRun.
/// - The share holds at most 7 of those a step: B − H = 170 − 8 = 162,
///   each new tile 16 + E = 21 and its map cell 1, the line's first cell
///   E = 5 more: 7 × 22 + 5 = 159 fits, 8 do not.
/// - A letter VtRun types costs at most C_run = 170: 63 to its drawer, 100
///   in the drawer (8 rows of 11 with a 3-instruction turn, 12 around
///   them), 7 back.
///
/// The worst step of K letters is 7 slow ones and K − 7 cheap ones, so
/// 7 × 1,113 + (K − 7) × 170 ≤ 8,778 gives K = 7 + ⌊987 ÷ 170⌋ = 12
/// (7,791 + 850 = 8,641). Fixed-font text needs no cap: each of its
/// letters is a byte of a cell write, charged to the share.
pub const VAR_STEP_LETTERS: u8 = 12;

/// One `await say`, `dialog` or `menu` site (one per lowering of it, so a
/// task inlined twice has two).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextWait {
    /// Its state's first byte, [`TEXT_WAIT_STATE`] bytes, which the other
    /// sites of its trail share (ldh-lower wait_slots.rs).
    pub state: u16,
    /// Its writes opt their tick's group in to tearing (the running
    /// scene's `allow tear`).
    #[serde(default, skip_serializing_if = "is_false")]
    pub allow_tear: bool,
    pub run: TextWaitRun,
}

fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextWaitRun {
    Say(SayWait),
    Menu(MenuWait),
    /// A `say` (or a `dialog` with no choice) in a message box declared
    /// in a variable font.
    VarSay(VarSayWait),
}

/// A `say` in a message box in a variable font (ldh-interp say.rs,
/// vartype.rs; 05 ▸ Variable fonts): its text wrapped by its glyphs'
/// widths and paged at compile time, each letter a glyph of
/// [`super::Program::var_fonts`], typed on the ROM into the box's owned
/// tiles ([`super::OwnedTiles`]) by ldh-gb textvar.asm.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VarSayWait {
    /// Ticks a letter; 0 for `max`.
    pub every: u8,
    /// Each box row's first cell (column 0), top first: blanked to the
    /// blank tile as a page starts, and the row line i types on.
    pub rows: Vec<u16>,
    /// The font's index in [`super::Program::var_fonts`].
    pub font: usize,
    /// Each page's lines, each line its letters as glyph indexes of the
    /// font's table.
    pub pages: Vec<Vec<Vec<u8>>>,
    /// ▼'s glyph index (0, which draws nothing, when the font lacks it).
    pub more: u8,
}

/// A `say` or `dialog` (ldh-interp say.rs): its text wrapped and paged.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SayWait {
    /// Ticks a letter; 0 for `max`.
    pub every: u8,
    /// Each box row's first cell (column 0), top first, blanked in turn as
    /// a page starts.
    pub rows: Vec<u16>,
    /// The blanking's glyphs: a literal of a box row's spaces.
    pub blank: usize,
    /// ▼'s cell and its literal.
    pub more: (u16, usize),
    /// Each page's lines, each its first cell and its literal.
    pub pages: Vec<Vec<(u16, usize)>>,
    /// A `dialog`'s choice: its row's cell and literal, drawn once the
    /// last page is typed, and the menu it then is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choice: Option<(u16, usize, MenuWait)>,
    /// A `say` of a stored text: its pages by the text's descriptor, the
    /// one the text holds at the `await` chosen then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stored: Option<StoredSay>,
    /// A `say` whose text is known only at the `await`: wrapped into
    /// pages there, not at compile time ([`DynSay`]); `pages` is empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dynamic: Option<Box<DynSay>>,
}

/// The bytes before a [`DynSay`] block's lines in work RAM: the text's
/// glyphs, where the next page starts, the lines on the current page,
/// and whether it is the last (ldh-gb textwait.asm ▸ DY_LEN).
pub const DYN_HEAD: u16 = 4;

/// A `say` or `dialog` wrapped on the ROM at its `await` (question 863
/// (a); ldh-gb textwait.asm ▸ TwNextLine): the formatted text kept in a
/// buffer of its own, and each page's lines found, as ldh-tables'
/// line breaker finds them, when the page starts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DynSay {
    /// The script and trail the say awaits in: a trail awaits one wait at
    /// a time, so the says of one trail share a block and a buffer
    /// (sized for the widest), and two trails' say apart.
    pub owner: super::ScriptOwner,
    pub trail: usize,
    /// The most glyphs the text shows (at most 128): its buffer's bytes.
    pub cap: u16,
    /// Each box row's first text cell (column 1), top first, as many as
    /// a page holds lines.
    pub lines: Vec<u16>,
    /// The page block (`DYN_HEAD` bytes, then a start and a length for
    /// each of the most lines a page of the trail's says holds) and the
    /// glyph buffer after it, in work RAM; set when the sites are placed.
    pub block: u16,
    pub buf: u16,
}

/// A `say` of a stored text (patterns.md Errata 213): every descriptor a
/// text place may hold is wrapped and paged at compile time, `pages[d]`
/// standing in for [`SayWait::pages`] when the text holds descriptor `d`
/// (0 the empty text).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredSay {
    /// The text value's first byte at the `await`.
    pub text: u16,
    /// Two bytes keeping the chosen pages' descriptor while the say runs.
    pub latch: u16,
    /// Each box row's first text cell (column 1), top first.
    pub lines: Vec<u16>,
    pub pages: Vec<Vec<Vec<(u16, usize)>>>,
}

/// A `menu`, or a `dialog`'s choice (ldh-interp menu.rs).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MenuWait {
    /// Each item's cursor cell.
    pub cells: Vec<u16>,
    pub enabled: Vec<bool>,
    /// The item the cursor starts on, if any is enabled.
    pub start: Option<u8>,
    pub wrap: bool,
    /// Right and Left move it (`axis horizontal`, a `dialog`'s choice);
    /// else Down and Up.
    pub across: bool,
    /// [`CURSOR_GLYPH`]'s literal and a blank glyph's, one glyph each, when
    /// the cursor is drawn (no `cursor NAME`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<(usize, usize)>,
    /// The first drawing's writes, in order, each from a cell; empty for
    /// a `dialog`'s choice, whose say draws its row.
    pub writes: Vec<(u16, usize)>,
    /// A `menu targets arr`'s array, whose items are read at the
    /// `await`: the cells, enabled items and writes above are then empty,
    /// built in work RAM when it opens (ldh-gb targets.asm).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub targets: Option<Targets>,
}

/// A `menu targets arr` (ldh-interp menu.rs ▸ targets): an item for each
/// entry of `arr` whose `hp` is above 0, its `name` shown, the down ones
/// left out, in index order; `.Pick(i)` gives the entry's index in `arr`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Targets {
    /// The first entry's address, the entries' stride, and how many.
    pub base: u16,
    pub stride: u16,
    pub count: u8,
    /// Each entry's `hp` byte's offset, and its `name` text value's.
    pub hp: u16,
    pub name: u16,
    /// A blank glyph's literal (the box rows' padding, the cell of an
    /// item the cursor is not on).
    pub blank: usize,
    /// Whether its writes are box rows written whole from column 0 (04
    /// §9: rulings ▸ Eighty-seventh round 3), the items from `col`.
    pub whole: bool,
    pub col: u8,
    /// Where the items go: down the screen, item k's write's first cell
    /// and cursor cell; across it, item 0's, the others' cells after it.
    pub places: Vec<(u16, u16)>,
    /// The descriptor's block in work RAM ([`Targets::bytes`]), shared by
    /// the targets sites of its trail; set when the sites are placed.
    pub block: u16,
}

/// A targets menu's literal room: its length and 130 glyphs, so a write
/// of up to 128 (the queue's) and the cell it may pad past.
pub const TARGET_LIT: u16 = 131;

impl Targets {
    /// The menu descriptor's bytes (textwait.asm ▸ MD_WRITES and its
    /// word), then the builder's scratch (ldh-gb targets.asm ▸ TB_*).
    pub const HEAD: u16 = 28;

    /// The most items the menu builds: down the screen one for each
    /// place, so a list with more living entries than the box has rows
    /// leaves the ones past the last row undrawn; across it, every entry.
    pub fn shown(&self, across: bool) -> u8 {
        if across {
            self.count
        } else {
            u8::try_from(self.places.len()).map_or(self.count, |n| n.min(self.count))
        }
    }

    /// Its block's bytes: the descriptor and scratch, then the cells (a word an
    /// item), the enabled bytes, each item's entry index, the writes (two
    /// words each), and the literals (one a write).
    pub fn bytes(&self, across: bool) -> u16 {
        let n = u16::from(self.count);
        let lits = if across && self.whole { 1 } else { n };
        Self::HEAD + 2 * n + n + n + 4 * n + TARGET_LIT * lits
    }
}
