//! A string literal's template holes (03 ▸ Templates; rulings ▸
//! Forty-second round 5): each hole's expression, from the tree, is checked
//! as any expression is, so every rule applies inside it at its place in
//! the string, and its format is checked against 03's list and the value's
//! type (D-HOLE-FORMAT). A proc call in a hole is the effect pass's
//! D-PROC-IN-EXPRESSION, as anywhere (effects/hoist.rs withholds its fix).

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::Hole;
use ldh_tables::MAX_DECIMALS;

use crate::ty::Ty;

/// A format 03 defines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    /// `{n:3}`: right-aligned in a width.
    Width,
    /// `{n:03}`: zero-padded to a width.
    ZeroPadded,
    /// `{n:+}`: with its sign.
    Signed,
    /// `{x:.2}`: a fixed-point value to N decimals, N from 0 to
    /// [`MAX_DECIMALS`] (question 789).
    Places,
}

/// `fx`, which `.1` replaced (question 789): refused, with a fix where the
/// value takes `.1`.
const RETIRED: &str = "fx";

/// The format that replaced [`RETIRED`].
const ONE_PLACE: &str = ".1";

/// The most a width or a zero-padded width may be: the ROM's hole
/// descriptors spell a width in a byte (ldh-lower text_store.rs ▸
/// `fixed_show`), so a wider one's program fails at its build, and the
/// interpreter would build the columns it names at the draw
/// (text_format.rs ▸ `number`; review rv218 F2). A width past this is no
/// width a text can show, so the length checks (`text_bounds.rs`,
/// `text_overflows/bounds.rs`) leave it out until it is fixed (rv225 F3).
pub(crate) const MOST: u32 = 255;

/// Whether `text` spells a width past [`MOST`] (a zero-padded width's
/// digits after its `0`).
fn past_most(text: &str, format: Format) -> bool {
    let digits = match format {
        Format::Width => text,
        Format::ZeroPadded => &text[1..],
        _ => return false,
    };
    digits.parse::<u32>().map_or(true, |w| w > MOST)
}

impl Format {
    /// The format `text` spells, alone; None for any other (`02x`, `+3`,
    /// `.9`, `fx`, and `0`, a width of nothing).
    fn of(text: &str) -> Option<Format> {
        let digits = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
        match text {
            "+" => Some(Format::Signed),
            t if t.len() == 2 && t.starts_with('.') && digits(&t[1..]) => {
                let n = u32::from(t.as_bytes()[1] - b'0');
                (n <= MAX_DECIMALS).then_some(Format::Places)
            }
            t if digits(t) => {
                if t.bytes().all(|b| b == b'0') {
                    None
                } else if t.starts_with('0') {
                    Some(Format::ZeroPadded)
                } else {
                    Some(Format::Width)
                }
            }
            _ => None,
        }
    }

    /// What the format takes, where a value of type `ty` is not that; None
    /// where it fits, or where the type is not known.
    fn misfit(self, ty: &Ty) -> Option<&'static str> {
        let fits = match self {
            Format::Places => fixed(ty),
            _ => number(ty),
        };
        match (fits || !ty.is_known(), self) {
            (true, _) => None,
            (false, Format::Places) => Some("an fx or px value"),
            (false, _) => Some("a number"),
        }
    }
}

fn fixed(ty: &Ty) -> bool {
    matches!(ty, Ty::Fx | Ty::Px | Ty::FixedLit)
}

/// A row shows its name, so no format that takes a number fits it (rulings
/// ▸ Hundred-fourteenth round 1); the integer a cast makes does.
fn number(ty: &Ty) -> bool {
    fixed(ty) || matches!(ty, Ty::Int(_) | Ty::IntLit(_) | Ty::Index(..))
}

/// `e` cast to the integer `int`, parenthesized where it is more than a name
/// or a field path.
fn cast_of(e: &str, int: &str) -> String {
    let plain = e
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.');
    if plain {
        format!("{e} as {int}")
    } else {
        format!("({e}) as {int}")
    }
}

/// The holes that would fit a value of type `ty`, written with its
/// expression `e`, the hole without a format last: the remedy's list.
fn choices(e: &str, ty: &Ty) -> String {
    let mut formats: Vec<&str> = Vec::new();
    if fixed(ty) {
        formats.push(ONE_PLACE);
    }
    if number(ty) || !ty.is_known() {
        formats.extend(["3", "03", "+"]);
    }
    if !ty.is_known() {
        formats.push(ONE_PLACE);
    }
    let bare = format!("{{{e}}}");
    if let Ty::Row(_, int) = ty {
        let cast = cast_of(e, &int.to_string());
        let list: Vec<String> = ["3", "03", "+"]
            .iter()
            .map(|f| format!("{{{cast}:{f}}}"))
            .collect();
        return format!("{} or {bare}", list.join(", "));
    }
    if formats.is_empty() {
        return bare;
    }
    let list: Vec<String> = formats.iter().map(|f| format!("{{{e}:{f}}}")).collect();
    format!("{} or {bare}", list.join(", "))
}

/// D-HOLE-FORMAT for the format of hole `h` in `parse`, whose value is of
/// type `ty` (Unknown where it is not known), when 03 does not define it
/// or `ty` does not take it; None for a hole with no format or one that
/// fits. Not yet naming the item.
pub(crate) fn hole_format(parse: &ldh_syntax::Parse, h: Hole<'_>, ty: &Ty) -> Option<Diagnostic> {
    let (e, f) = (h.expr()?, h.format()?);
    let ty = ty.clone().defaulted();
    let hole = h.syntax().text();
    let choices = choices(e.syntax().text(), &ty);
    let span = parse.span(f.token.start, f.token.end());
    let args = [("hole", hole), ("format", f.text), ("choices", &choices)];
    let d = match Format::of(f.text) {
        None if f.text == RETIRED => {
            let args = [("hole", hole), ("choices", &choices)];
            let d = Diagnostic::from_catalog_alternative(Code::HoleFormat, 1, span.clone(), &args)
                .expect("08's retired wording for D-HOLE-FORMAT");
            // The old wording named no rounding, but `fx` never ran on
            // either executor, so the fix changes no program's output.
            return Some(if fixed(&ty) {
                d.with_fix(span, RETIRED, ONE_PLACE)
                    .expect("D-HOLE-FORMAT is fixable when the format is fx")
            } else {
                d
            });
        }
        None => Diagnostic::from_catalog(Code::HoleFormat, span, &args),
        Some(format) => {
            // A width past the most a width may be is refused whatever the
            // value's type, as a format 03 does not define is (rv218 F2),
            // before whether the type takes a width at all.
            if past_most(f.text, format) {
                return Some(
                    Diagnostic::from_catalog_alternative(Code::HoleFormat, 2, span, &args)
                        .expect("08's wording for a width past the most a width may be"),
                );
            }
            let takes = format.misfit(&ty)?;
            let shown = ty.to_string();
            Diagnostic::from_catalog_also(
                Code::HoleFormat,
                span,
                &[
                    ("hole", hole),
                    ("ty", &shown),
                    ("format", f.text),
                    ("takes", takes),
                    ("choices", &choices),
                ],
            )
        }
    };
    Some(d.expect("08's template for D-HOLE-FORMAT"))
}
