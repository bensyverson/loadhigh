//! A parted sprite's look on the ROM (04 §7 ▸ Sprite parts; leaf
//! 1gx7cK). Built: the slots, placed as the sprite's sheet with each
//! slot's unit under the power-on look (ldh-assets' sheets), so the
//! cartridge shows the look the interpreter starts in. Not built, and
//! refused by these names: the look's bytes in WRAM, a part's read and
//! assignment, the slots streamed on an assignment and loaded at a scene
//! start, and `pending` (patterns.md Errata 141).

/// A part's assignment, `lead.hat = .wide`.
pub(crate) const PART_WRITE: &str = "a sprite part's assignment (`lead.hat = …`: the look's bytes and its slots' stream are not lowered yet)";

/// A part's read, `lead.hat`.
pub(crate) const PART_READ: &str =
    "a sprite part's read (`lead.hat`: the look's bytes are not lowered yet)";

/// `lead.pending`.
pub(crate) const PENDING: &str =
    "a parted sprite's `pending` (its slots' stream is not lowered yet)";
