//! A string literal's template holes (03 ▸ Templates; rulings ▸
//! Forty-second round 5): each hole's expression, from the tree, is checked
//! as any expression is, so every rule applies inside it at its place in
//! the string, and its format is checked against 03's list and the value's
//! type (D-HOLE-FORMAT). A proc call in a hole is the effect pass's
//! D-PROC-IN-EXPRESSION, as anywhere (effects/hoist.rs withholds its fix).

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{Expr, Hole, Literal, Name};

use crate::check::Checker;
use crate::ty::Ty;

/// A format 03 ▸ Templates defines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    /// `{n:3}`: right-aligned in a width.
    Width,
    /// `{n:03}`: zero-padded to a width.
    ZeroPadded,
    /// `{n:+}`: with its sign.
    Signed,
    /// `{x:fx}`: one decimal of a fixed-point value.
    Fixed,
}

impl Format {
    /// The format `text` spells, alone; None for any other (`02x`, `+3`,
    /// and `0`, a width of nothing).
    fn of(text: &str) -> Option<Format> {
        match text {
            "+" => Some(Format::Signed),
            "fx" => Some(Format::Fixed),
            t if !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()) => {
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
            Format::Fixed => fixed(ty),
            _ => number(ty),
        };
        match (fits || !ty.is_known(), self) {
            (true, _) => None,
            (false, Format::Fixed) => Some("an fx or px value"),
            (false, _) => Some("a number"),
        }
    }
}

fn fixed(ty: &Ty) -> bool {
    matches!(ty, Ty::Fx | Ty::Px | Ty::FixedLit)
}

fn number(ty: &Ty) -> bool {
    fixed(ty) || matches!(ty, Ty::Int(_) | Ty::IntLit(_) | Ty::Index(..) | Ty::Row(..))
}

/// The holes that would fit a value of type `ty`, written with its
/// expression `e`, the hole without a format last: the remedy's list.
fn choices(e: &str, ty: &Ty) -> String {
    let mut formats: Vec<&str> = Vec::new();
    if fixed(ty) {
        formats.push("fx");
    }
    if number(ty) || !ty.is_known() {
        formats.extend(["3", "03", "+"]);
    }
    if !ty.is_known() {
        formats.push("fx");
    }
    let bare = format!("{{{e}}}");
    if formats.is_empty() {
        return bare;
    }
    let list: Vec<String> = formats.iter().map(|f| format!("{{{e}:{f}}}")).collect();
    format!("{} or {bare}", list.join(", "))
}

impl<'a> Checker<'a, '_> {
    /// Checks each hole of string literal `l`: its expression, then its
    /// format. An empty or unclosed hole is the parser's D-SYNTAX already.
    pub(crate) fn template(&mut self, l: Literal<'a>) {
        for h in l.holes() {
            let Some(e) = h.expr() else {
                continue;
            };
            let ty = self.expr(e);
            // `"{b?.hp}"`: no text is defined for none (review rv31 F3).
            if self.optional_result(&ty, e, crate::chain_misuse::Misuse::Printed) {
                continue;
            }
            if let Some(f) = h.format() {
                self.hole_format(h, e, f, &ty);
            }
        }
    }

    /// D-HOLE-FORMAT for format `f` of hole `h`, whose expression `e` is a
    /// value of type `ty`, when 03 does not define it or `ty` does not take
    /// it.
    fn hole_format(&mut self, h: Hole<'a>, e: Expr<'a>, f: Name<'a>, ty: &Ty) {
        let ty = ty.clone().defaulted();
        let hole = h.syntax().text();
        let choices = choices(e.syntax().text(), &ty);
        let span = self.parse.span(f.token.start, f.token.end());
        let d = match Format::of(f.text) {
            None => Diagnostic::from_catalog(
                Code::HoleFormat,
                span,
                &[("hole", hole), ("format", f.text), ("choices", &choices)],
            ),
            Some(format) => {
                let Some(takes) = format.misfit(&ty) else {
                    return;
                };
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
        let d = d.expect("08's template for D-HOLE-FORMAT");
        let d = if self.label.is_empty() {
            d
        } else {
            d.with_item(self.label.clone())
        };
        self.out.diags.push(d);
    }
}
