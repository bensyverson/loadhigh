//! The names the language supplies: built-in values, the fields every
//! actor has, and the built-in callables (02 ▸ Lexical rules, 03, 05).

use crate::symbols::FieldSig;
use crate::ty::{Arith, AssetKind, IntTy, Ty, arith};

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
];

/// The test observables, read only in a `test` block (D-TEST-ONLY; rulings
/// ▸ Fortieth round 7). `show_at` lands with the `show` raster target
/// (05-kernel-rogue.md) and is no callable until then.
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
        _ => return None,
    })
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

/// The type of a call to a built-in, from its arguments' types (03 ▸
/// Inference, rule 1: one rule each, no candidates). `abs`, `floor`,
/// `ceil` and `round` keep their operand's type; `min`, `max` and `clamp`
/// take their arguments' common type by 04 §6, as `+` does (rulings ▸
/// Twenty-ninth round 3). On integer literals alone each folds to its
/// exact value. `rand` with a typed bound takes the bounds' common type
/// (Twenty-ninth round 11); on two literals the checker types it with
/// its expected type ([`Checker::rand_type`]). The rest are Unknown here.
///
/// [`Checker::rand_type`]: crate::check::Checker::rand_type
pub fn call_type(name: &str, args: &[Ty]) -> Ty {
    let lits: Option<Vec<i64>> = args
        .iter()
        .map(|t| match t {
            Ty::IntLit(v) => Some(*v),
            _ => None,
        })
        .collect();
    if let Some(v) = lits.filter(|v| !v.is_empty())
        && NUMERIC.contains(&name)
    {
        return fold_literals(name, &v).map_or(Ty::Unknown, Ty::IntLit);
    }
    match name {
        // Its values are -1, 0 and 1, so i8, which mixes with fx (04 ▸ 6;
        // rulings ▸ Twenty-fourth round 1, open question 20).
        "sign" => Ty::Int(IntTy::I8),
        "abs" | "floor" | "ceil" | "round" if args.len() == 1 => args[0].clone(),
        // Two or more arguments, one type for all (rulings ▸ Fifty-second
        // round 4 (6); review rv55 F10).
        "min" | "max" if args.len() >= 2 => common(args),
        "clamp" if args.len() == 3 => common(args),
        "rand" if args.len() == 2 => common(args),
        "any" | "all" | "shown" | "played" => Ty::Bool,
        _ => Ty::Unknown,
    }
}

/// The built-ins [`fold_literals`] folds.
const NUMERIC: &[&str] = &["abs", "floor", "ceil", "round", "min", "max", "clamp"];

/// The exact value of a numeric built-in on integer literals; None where
/// it has none (a wrong argument count, `abs` of the most negative value,
/// a `clamp` whose bounds are crossed).
fn fold_literals(name: &str, v: &[i64]) -> Option<i64> {
    match (name, v) {
        ("abs", [x]) => x.checked_abs(),
        ("floor" | "ceil" | "round", [x]) => Some(*x),
        ("min", [_, _, ..]) => v.iter().min().copied(),
        ("max", [_, _, ..]) => v.iter().max().copied(),
        ("clamp", [x, lo, hi]) if lo <= hi => Some(*x.clamp(lo, hi)),
        _ => None,
    }
}

/// The common type of several arguments, at least one of them typed: the
/// typed ones first, then each literal against them, so the result holds
/// every argument (04 §6). A combination 04 §6 does not type, or refuses,
/// is Unknown.
fn common(args: &[Ty]) -> Ty {
    let (lits, typed): (Vec<&Ty>, Vec<&Ty>) = args.iter().partition(|t| matches!(t, Ty::IntLit(_)));
    let Some((first, rest)) = typed.split_first() else {
        return Ty::Unknown;
    };
    let mut acc = (*first).clone();
    for t in rest.iter().chain(&lits) {
        acc = arith(Arith::Add, &acc, t).unwrap_or(Ty::Unknown);
    }
    acc
}

impl<'a> crate::check::Checker<'a, '_> {
    /// Built-in value `name` named bare as a value: its type, where the
    /// design states one. `held`, `pressed` and `released` alone are a set
    /// of buttons, no value (rulings ▸ Forty-fourth round 4): D-TYPE-AS-
    /// VALUE in its third wording, carried here since the catalog holds
    /// two. Out of line, so the walk's frames stay small (tests/depth.rs).
    #[inline(never)]
    pub fn builtin_value(&mut self, name: ldh_syntax::ast::Name<'a>) -> Ty {
        if INPUTS.contains(&name.text) {
            let set = name.text;
            let span = self.parse.span(name.token.start, name.token.end());
            let d = ldh_diag::Diagnostic::new(
                ldh_diag::Code::TypeAsValue,
                span,
                format!("{set} is a set of buttons, not a value"),
            )
            .with_remedy(format!("read one button of it, {set}.left"));
            let d = if self.label.is_empty() {
                d
            } else {
                d.with_item(self.label.clone())
            };
            self.out.diags.push(d);
            return Ty::Unknown;
        }
        // `it` in one `any`/`all` predicate is its pool's element (args.rs
        // ▸ open_it); nested in another it could name either, and is
        // refused (rulings ▸ the untyped built-ins 1), as the elaborator
        // words it (elab/builtin_names.rs ▸ it_value).
        if name.text == "it" {
            match self.it_elems.as_slice() {
                [elem] => return elem.clone(),
                [_, _, ..] => {
                    self.nested_it(name);
                    return Ty::Unknown;
                }
                [] => {}
            }
        }
        value(name.text)
            .or_else(|| self.own_look_type(name.text))
            .unwrap_or(Ty::Unknown)
    }

    /// D-AMBIGUOUS-NAME for `it` inside an `any`/`all` nested in another.
    #[inline(never)]
    fn nested_it(&mut self, name: ldh_syntax::ast::Name<'a>) {
        let span = self.parse.span(name.token.start, name.token.end());
        let d = ldh_diag::Diagnostic::new(
            ldh_diag::Code::AmbiguousName,
            span,
            "it inside an any or all nested in another could name either pool".to_owned(),
        )
        .with_remedy("name the element with a loop: for e in pool { … }".to_owned());
        let d = if self.label.is_empty() {
            d
        } else {
            d.with_item(self.label.clone())
        };
        self.out.diags.push(d);
    }

    /// `held.left`: a button of set `n` (`held`, `pressed`, `released`),
    /// whose base is no value alone but is here; D-UNKNOWN-NAME with the
    /// nearest button for one the pad lacks.
    #[inline(never)]
    pub fn button(
        &mut self,
        n: ldh_syntax::ast::NameRef<'a>,
        set: &'a str,
        button: ldh_syntax::ast::Name<'a>,
    ) -> Ty {
        let key = self.key(n.0);
        self.out
            .resolutions
            .insert(key, crate::program::Resolution::Builtin);
        self.out.expr_types.insert(key, Ty::Unknown);
        if let Some(m) = member(set, button.text) {
            return m;
        }
        self.unknown_field(set, BUTTONS, button);
        Ty::Unknown
    }

    /// The type of `rand(a, b)` at `node` (rulings ▸ Twenty-ninth round 11,
    /// Thirty-third round 2): as a literal, two literal bounds take an
    /// integer expected type `want`, each bound checked against it
    /// (D-LITERAL-RANGE). Where a literal could not stand in `want` (a
    /// `bool`, an enum) it is the bounds' default type, so the place
    /// reports D-TYPE-MISMATCH as it would for a literal. With no expected
    /// type, or one a literal may stand in without taking it (`fx`), two
    /// literal bounds are Unknown. A typed bound gives the bounds' common
    /// type.
    pub fn rand_type(
        &mut self,
        node: ldh_syntax::ast::Node<'a>,
        args: &[ldh_syntax::ast::Arg<'a>],
        arg_types: &[Ty],
        want: Option<Ty>,
    ) -> Ty {
        let literal = |t: &Ty| matches!(t, Ty::IntLit(_));
        if arg_types.len() != 2 || !arg_types.iter().all(literal) {
            self.one_type_args(node, "rand", args, arg_types);
            return call_type("rand", arg_types);
        }
        let ty = match want {
            Some(t @ Ty::Int(_)) => t,
            Some(t) if self.mismatch(&t, &arg_types[0]).is_some() => {
                let defaulted: Vec<Ty> = arg_types.iter().map(|t| t.clone().defaulted()).collect();
                return common(&defaulted);
            }
            // No expected type: typed by first use (03 ▸ let), which is not
            // built, so Unknown, as a literal-only `let`'s initializer is
            // (check.rs ▸ local_type).
            _ => return Ty::Unknown,
        };
        for (a, t) in args.iter().zip(arg_types) {
            if let Some(e) = a.value() {
                self.check_value(&ty, t, e, "argument", "rand", node);
            }
        }
        ty
    }
}
