//! The built-in wait forms that are not calls: `await say t` and `await
//! menu …` (04 §8, §9). `say` shows a text and a menu's items are texts
//! (03 ▸ Templates: a text is shown by `say`, `text … at` and `menu`
//! items); a menu's one result type is the built-in union `Choice`; and
//! `menu targets arr` needs an array of records with `name: text` and
//! `hp: u8` (D-TARGETS-SHAPE).

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Expr, Node};

use crate::check::Checker;
use crate::ty::{IntTy, Ty};

/// The fields `menu targets` reads, with their types (04 §9).
const TARGET_FIELDS: [(&str, Ty); 2] = [("name", Ty::Text), ("hp", Ty::Int(IntTy::U8))];

impl<'a> Checker<'a, '_> {
    /// Types wait form `w`, which has no callee: `say`'s text and `menu`'s
    /// items as texts, a menu's result as `Choice`; the other forms
    /// (`fade`, `dialog`) through their parts, Unknown.
    #[inline(never)]
    pub(crate) fn wait_form(&mut self, w: Node<'a>) -> Ty {
        let first = w.tokens().next().map(|t| t.text(w.source));
        match first {
            Some("say") => {
                let mut text = true;
                for c in w.children() {
                    match Expr::cast(c) {
                        Some(e) if text => {
                            text = false;
                            self.shown_text(e);
                        }
                        Some(e) => {
                            self.expr(e);
                        }
                        None => self.descend(c),
                    }
                }
                Ty::Unknown
            }
            Some("menu") => {
                for c in w.children() {
                    if c.kind() == NodeKind::MenuSrc {
                        self.menu_source(c);
                    } else {
                        self.descend(c);
                    }
                }
                Ty::Union("Choice".to_owned())
            }
            _ => {
                self.descend(w);
                Ty::Unknown
            }
        }
    }

    /// Types `e`, which is shown as a text, in place `place`.
    fn shown_text(&mut self, e: Expr<'a>) {
        let got = self.expr(e);
        self.refused_value(&Ty::Text, &got, e);
    }

    /// A menu's items, `["A", "B"]`, or `targets arr`.
    fn menu_source(&mut self, src: Node<'a>) {
        let targets = src.words().next().is_some_and(|w| w.text == "targets");
        for c in src.children() {
            let Some(e) = Expr::cast(c) else {
                self.descend(c);
                continue;
            };
            if !targets {
                self.shown_text(e);
                continue;
            }
            self.expr(e);
        }
    }
}

/// Each field `menu targets` reads that the records of `list` lack, with
/// its type, and the record's name (D-TARGETS-SHAPE, reported by the
/// elaborator: elab/moved_forms.rs). A list that is not an array of
/// records is not judged.
pub(crate) fn missing_target_fields<'r>(
    list: &'r Ty,
    syms: &crate::symbols::Symbols<'_>,
) -> Option<(&'r str, Vec<(&'static str, String)>)> {
    let Ty::Array(elem, _) = list else {
        return None;
    };
    let Ty::Record(record) = &**elem else {
        return None;
    };
    let fields = syms.records.get(record.as_str())?;
    let missing = TARGET_FIELDS
        .iter()
        .filter(|(name, ty)| !fields.iter().any(|f| f.name == *name && f.ty == *ty))
        .map(|(name, ty)| (*name, ty.to_string()))
        .collect();
    Some((record, missing))
}
