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

/// One `await say`, `dialog` or `menu` site (one per lowering of it, so a
/// task inlined twice has two).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextWait {
    /// Its state's first byte, [`TEXT_WAIT_STATE`] bytes.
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
    /// ▶'s literal and a blank glyph's, one glyph each, when the cursor is
    /// drawn (no `cursor NAME`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<(usize, usize)>,
    /// The first drawing's writes, in order, each from a cell; empty for
    /// a `dialog`'s choice, whose say draws its row.
    pub writes: Vec<(u16, usize)>,
}
