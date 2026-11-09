//! The names the language supplies: built-in values, the fields every
//! actor has, and the built-in callables (02 ▸ Lexical rules, 03, 05).

use crate::ty::{IntTy, Ty};

/// Built-in names a declaration may not shadow (02 ▸ Lexical rules:
/// D-SHADOWS-BUILTIN).
pub const SHADOW_GUARDED: &[&str] = &[
    "self", "camera", "held", "pressed", "released", "it", "line", "ticks", "pos", "frame", "flip",
    "pal", "visible",
];

/// The fields of the root protocol `Actor`, which every kind has (03 ▸
/// Protocols), with their types.
pub fn actor_field(name: &str) -> Option<Ty> {
    Some(match name {
        "pos" => Ty::V2,
        "flip" | "visible" => Ty::Bool,
        "frame" | "pal" | "anim" => Ty::Unknown,
        _ => return None,
    })
}

/// Built-in values usable as bare names, with their types. Unknown where
/// this part does not type them.
pub fn value(name: &str) -> Option<Ty> {
    Some(match name {
        "ticks" => Ty::Int(IntTy::U32),
        "camera" | "held" | "pressed" | "released" | "it" | "line" | "self" | "none" | "screen"
        | "reg" | "oam" | "bg" | "fixed" => Ty::Unknown,
        // The ROM's tear and lag counters, which tests read (04 ▸ 7, 11).
        "tear" | "lag" => Ty::Unknown,
        // Provisional (open question 19): S4's names for gaps the design
        // has not ruled on, accepted so the corpus checks; GAP G49.
        "stat" => Ty::Unknown,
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
    "blit",
    "clear",
    "save",
    "restore",
    "has_save",
    "fade",
    "dialog",
    "say",
    "menu",
    // Provisional (open question 19): S4's GAP G51, G49, G4 and G43.
    "use_raster",
    "scx_on_line",
    "set_bgp",
    "rotate",
    "angle_between",
];

/// The type of a call to a built-in, from its arguments' types: the
/// arithmetic helpers keep their operands' type; the rest are Unknown here.
pub fn call_type(name: &str, args: &[Ty]) -> Ty {
    match name {
        // Provisional (open question 20): 05 gives sign no type; its values
        // are -1, 0 and 1, so i8, which mixes with fx (04 ▸ 6).
        "sign" => Ty::Int(IntTy::I8),
        "abs" | "floor" | "ceil" | "round" => args.first().cloned().unwrap_or(Ty::Unknown),
        "min" | "max" | "clamp" => {
            let mut known = args.iter().filter(|t| !matches!(t, Ty::IntLit(_)));
            let first = known.next().cloned();
            match first {
                Some(t) if known.all(|u| *u == t) => t,
                Some(_) => Ty::Unknown,
                None => args.first().cloned().unwrap_or(Ty::Unknown),
            }
        }
        "any" | "all" | "shown" | "played" | "has_save" => Ty::Bool,
        "sin" | "cos" => Ty::Fx,
        _ => Ty::Unknown,
    }
}
