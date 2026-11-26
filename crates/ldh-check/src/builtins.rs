//! The names the language supplies: built-in values, the fields every
//! actor has, and the built-in callables (02 ▸ Lexical rules, 03, 05).

use crate::symbols::FieldSig;
use crate::ty::{AssetKind, IntTy, Ty};

/// Built-in names a declaration may not shadow anywhere (02 ▸ Lexical
/// rules: D-SHADOWS-BUILTIN; rulings ▸ Twenty-ninth round 10).
pub const GLOBAL_GUARDED: &[&str] = &[
    "camera", "held", "pressed", "released", "it", "line", "ticks", "loading",
];

/// Built-in values a program reads and the runtime sets
/// (D-BUILTIN-READONLY).
pub const READ_ONLY: &[&str] = &["loading", "ticks"];

/// An actor's own built-ins, which a declaration may not shadow inside an
/// actor; elsewhere they name nothing for it to hide (Twenty-ninth round
/// 10, open question 45).
pub const OWNER_GUARDED: &[&str] = &["self", "pos", "frame", "flip", "pal", "visible"];

/// The names of the fields of the root protocol `Actor`, [`actor_field`]'s.
pub const ACTOR_FIELDS: &[&str] = &["pos", "frame", "flip", "pal", "visible", "anim"];

/// The built-in types a program may not declare again
/// (D-SHADOWS-BUILTIN; declared_twice.rs).
pub const BUILT_IN_TYPES: [&str; 3] = ["Choice", "Dir", crate::symbols::TILE_PROPS];

/// Whether `word` spells a built-in: one of the global-guarded names, a
/// value [`value`] types, a callable ([`CALLABLES`]), a test observable
/// ([`TEST_ONLY`]) or a built-in type ([`BUILT_IN_TYPES`]).
///
/// D-SHADOWS-BUILTIN refuses a local or a field of such a name; a palette
/// may keep it, but a rename to one plants exactly the spelling a later
/// read takes as itself, so D-PALETTE-NAME withholds a rename to it and
/// W-PALETTE-NAME-BUILTIN warns of a palette that spells one (Ben's
/// ruling of 2026-11-21).
pub fn spelling(word: &str) -> bool {
    GLOBAL_GUARDED.contains(&word)
        || value(word).is_some()
        || CALLABLES.contains(&word)
        || TEST_ONLY.contains(&word)
        || BUILT_IN_TYPES.contains(&word)
}

/// A kind's `fields` and the root `Actor`'s it does not declare itself,
/// which a spawn may set by label (`spawn Ball(pos: (8, 64))`).
pub fn with_actor_fields(mut fields: Vec<FieldSig<'_>>) -> Vec<FieldSig<'_>> {
    for name in ACTOR_FIELDS {
        if !fields.iter().any(|f| f.name == *name) {
            fields.push(FieldSig {
                name,
                ty: actor_field(name).unwrap_or(Ty::Unknown),
                marked: false,
                defaulted: true,
            });
        }
    }
    fields
}

/// The fields of the root protocol `Actor`, which every kind has (03 ▸
/// Protocols), with their types.
pub fn actor_field(name: &str) -> Option<Ty> {
    Some(match name {
        "pos" => Ty::V2,
        "flip" | "visible" => Ty::Bool,
        // `none` is the sprite's own palette (rulings ▸ Sixty-seventh
        // round 4 (4)).
        "pal" => Ty::Optional(Box::new(Ty::Asset(AssetKind::Palette))),
        "frame" | "anim" => Ty::Unknown,
        _ => return None,
    })
}

/// Built-in values usable as bare names, with their types. Unknown where
/// this part does not type them.
pub fn value(name: &str) -> Option<Ty> {
    Some(match name {
        "ticks" => Ty::Int(IntTy::U32),
        // Whether the current scene's tiles and map are still streaming in
        // after a seamless change (03; 04 §7 ▸ Tile data under `seamless`).
        "loading" => Ty::Bool,
        // The camera's position in map pixels, writable (04 §7 ▸ Camera).
        "camera" => Ty::V2,
        // The buttons' states are typed as members ([`member`]); the
        // value itself has no type the design states. `reg` is none: the
        // registers are reached only through `use std.hw.gb.reg` (05 ▸
        // Hardware access, Revision 4; review rv58 F4).
        "held" | "pressed" | "released" | "it" | "line" | "self" | "none" | "screen" | "oam"
        | "bg" | "fixed" => Ty::Unknown,
        // The ROM's tear and lag counters, which tests read (04 ▸ 7, 11).
        "tear" | "lag" => Ty::Unknown,
        _ => return None,
    })
}

/// Built-in callables (05 ▸ the standard library's core and the language's
/// own functions), each typed by [`call_type`].
pub const CALLABLES: &[&str] = &[
    "abs",
    "sign",
    "min",
    "max",
    "clamp",
    "floor",
    "ceil",
    "round",
    "sin",
    "cos",
    "aim",
    "rand",
    "len",
    "any",
    "all",
    "center",
    "shown",
    "played",
    "tile_at",
    "props_at",
    "settile",
    "clear_edits",
    "repaint",
    "blit",
    "clear",
    "save",
    "restore",
    "has_save",
    "fade",
    "dialog",
    "say",
    "menu",
    // Byte angles (05 ▸ Math tables; rulings ▸ Twenty-sixth round 2).
    "rotated",
    "angle_of",
    // A line's scroll, which tests read (07 ▸ Tests).
    "scroll_x_at",
    "scroll_y_at",
    // Whether a line is shown, which tests read (07 ▸ Tests, Revision 1557).
    "show_at",
    // A canvas's pixels (03 ▸ A canvas, Revision 1542).
    "plot",
    "hline",
    "vline",
    "stamp",
    "fill",
    "ink_at",
    "extent",
];

/// The canvas built-ins that draw: a proc-level write of the canvas their
/// first argument names, each a statement with no result (03 ▸ A canvas).
pub const CANVAS_DRAWS: &[&str] = &["plot", "hline", "vline", "stamp", "fill"];

/// The canvas built-ins that only read, `fn`-level (03 ▸ A canvas).
pub const CANVAS_READS: &[&str] = &["ink_at", "extent"];

/// A canvas's read-only fields (03 ▸ A canvas), in 03's order: its size
/// in pixels and whether drawn pixels still wait for the screen
/// (canvas_members.rs types them).
pub const CANVAS_FIELDS: [&str; 3] = ["width", "height", "pending"];

/// The test observables, read only in a `test` block (D-TEST-ONLY; rulings
/// ▸ Fortieth round 7).
pub const TEST_ONLY: &[&str] = &["scroll_x_at", "scroll_y_at", "shown", "played", "show_at"];

/// The parameters and result of a built-in whose signature is fixed (05 ▸
/// Math tables, 07 ▸ Tests), so its arguments are typed and counted as a
/// declared callable's are; None for the rest, whose rules are
/// [`call_type`]'s.
pub fn signature(name: &str) -> Option<(Vec<FieldSig<'static>>, Ty)> {
    let param = |name: &'static str, ty: Ty| FieldSig {
        name,
        ty,
        marked: false,
        defaulted: false,
    };
    let angle = Ty::Int(IntTy::U8);
    let (map, cell) = (Ty::Asset(AssetKind::Map), Ty::Int(IntTy::I16));
    Some(match name {
        // `dirs` is a power of two up to 256, so a u16 (ldh-tables' trig.rs).
        "aim" => (
            vec![
                param("from", Ty::V2),
                param("to", Ty::V2),
                param("speed", Ty::Fx),
                param("dirs", Ty::Int(IntTy::U16)),
            ],
            Ty::Vel2,
        ),
        // One signature (05 ▸ Math tables; rulings ▸ Sixty-seventh round 4
        // (2)): a period is the angle's own scale, `sin((x << 3) as! u8)`.
        "sin" | "cos" => (vec![param("a", angle.clone())], Ty::Fx),
        // A save slot is a u8 (rulings ▸ Sixty-seventh round 4 (3)); `save`
        // and `restore` are procs (05 ▸ Save/SRAM).
        "save" => (vec![param("slot", angle.clone())], Ty::Unit),
        "restore" | "has_save" => (vec![param("slot", angle.clone())], Ty::Bool),
        "rotated" => (vec![param("v", Ty::Vel2), param("by", angle)], Ty::Vel2),
        "angle_of" => (vec![param("v", Ty::Vel2)], angle),
        "scroll_x_at" | "scroll_y_at" => (vec![param("line", angle.clone())], angle),
        "show_at" => (vec![param("line", angle)], Ty::Bool),
        // A map's cell, in cells from its top-left (05 ▸ std.platformer:
        // `props_at(m: map, cx: i16, cy: i16) -> TileProps`, rulings ▸
        // Forty-fourth round 2). tile_at's result is the checker's: the
        // map's tile kind where the call names the map (tiles.rs).
        "tile_at" => (
            vec![
                param("m", map),
                param("cx", cell.clone()),
                param("cy", cell),
            ],
            Ty::Unknown,
        ),
        "props_at" => (
            vec![
                param("m", map),
                param("cx", cell.clone()),
                param("cy", cell),
            ],
            Ty::Record(crate::symbols::TILE_PROPS.to_owned()),
        ),
        // `settile(m, x, y, tile)`, the only form (rulings ▸ Forty-third
        // round 3), with no result (Forty-fourth round 3); the tile is
        // checked against the map's tileset by tiles.rs, so its parameter
        // has no type here.
        "settile" => (
            vec![
                param("m", map),
                param("x", cell.clone()),
                param("y", cell),
                param("tile", Ty::Unknown),
            ],
            Ty::Unit,
        ),
        // `clear_edits(m)`, an `edits` map's log emptied, with no result
        // (question 730 (b)).
        "clear_edits" => (vec![param("m", map)], Ty::Unit),
        // `repaint(m, x, y)`: the cell's own tile put back on the
        // background, as `settile(m, x, y, tile_at(m, x, y))`, so it
        // names no tile kind and needs no tileset in the handle's type.
        "repaint" => (
            vec![param("m", map), param("x", cell.clone()), param("y", cell)],
            Ty::Unit,
        ),
        // `center(t: text, row: u8)`, a background row, with no result
        // (05 ▸ Text and font; rulings ▸ Forty-fourth round 3).
        "center" => (
            vec![param("t", Ty::Text), param("row", Ty::Int(IntTy::U8))],
            Ty::Unit,
        ),
        // `blit(picture, col, row)` (04 ▸ 8), a background tile cell, with
        // no result; col and row are u8 as center's row is (05 ▸ Text and
        // font, Revision 40).
        "blit" => (
            vec![
                param("picture", Ty::Asset(AssetKind::Picture)),
                param("col", Ty::Int(IntTy::U8)),
                param("row", Ty::Int(IntTy::U8)),
            ],
            Ty::Unit,
        ),
        // A canvas's built-ins (03 ▸ A canvas): coordinates in canvas
        // pixels and ink 0 to 3, each a `u8`; `extent`'s step is 1 or -1.
        "plot" => (
            vec![
                param("c", canvas()),
                param("x", u8()),
                param("y", u8()),
                param("ink", u8()),
            ],
            Ty::Unit,
        ),
        "hline" => (
            vec![
                param("c", canvas()),
                param("x0", u8()),
                param("x1", u8()),
                param("y", u8()),
                param("ink", u8()),
            ],
            Ty::Unit,
        ),
        "vline" => (
            vec![
                param("c", canvas()),
                param("x", u8()),
                param("y0", u8()),
                param("y1", u8()),
                param("ink", u8()),
            ],
            Ty::Unit,
        ),
        "stamp" => (
            vec![
                param("c", canvas()),
                param("s", Ty::Asset(AssetKind::Sprite)),
                param("frame", u8()),
                param("x", u8()),
                param("y", u8()),
            ],
            Ty::Unit,
        ),
        "fill" => (vec![param("c", canvas()), param("ink", u8())], Ty::Unit),
        "ink_at" => (
            vec![param("c", canvas()), param("x", u8()), param("y", u8())],
            u8(),
        ),
        "extent" => (
            vec![
                param("c", canvas()),
                param("x", u8()),
                param("y", u8()),
                param("step", Ty::Int(IntTy::I8)),
            ],
            u8(),
        ),
        _ => return None,
    })
}

fn canvas() -> Ty {
    Ty::Asset(AssetKind::Canvas)
}

fn u8() -> Ty {
    Ty::Int(IntTy::U8)
}

/// The buttons, whose states `held`, `pressed` and `released` hold (04 §3:
/// each a `bool`, 03 ▸ Numbers: `held.right as i8`): the parser's list.
pub use ldh_syntax::BUTTONS;

/// The built-in values whose members are the buttons.
pub const INPUTS: &[&str] = &["held", "pressed", "released"];

/// 05's five standard tile properties, the first fields of `TileProps`
/// (rulings ▸ Forty-fourth round 2).
pub const STANDARD_PROPS: &[&str] = &["solid", "oneway", "hazard", "pickup", "exit"];

/// The type of member `field` of built-in value `base`, where the design
/// gives it one: `bg.pal`, the background's palette (04 §7 ▸ The
/// background's palette), and a button's state.
pub fn member(base: &str, field: &str) -> Option<Ty> {
    match (base, field) {
        ("bg", "pal") => Some(Ty::Asset(AssetKind::Palette)),
        (b, f) if INPUTS.contains(&b) && BUTTONS.contains(&f) => Some(Ty::Bool),
        _ => None,
    }
}
