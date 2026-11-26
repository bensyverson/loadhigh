//! D-SAVED-TAG-CLASH (review rv165 F3; 05 ▸ Save/SRAM): two `saved` vars,
//! two `saved` canvases, or one of each, whose save tags are the same. A
//! slot's records are found by tag, so the interpreter restored each var
//! of the tag from the last record of it (and a canvas from the first of
//! its length, review rv263 F3), and the ROM build failed (ldh-lower
//! saves.rs); refused here, both executors refuse it. The tags are
//! ldh-ir's own (`sav::tag` over a var's name and `sav::type_form`, and
//! `canvas::save_tag` over a canvas's name and size), read from the typed
//! AST, since a var with no written type has its type only there: so this
//! runs after the elaborator, on its tree, and reports at the second
//! one's name, the files in order and each top to bottom, vars and
//! canvases in one order. A type that holds itself has no form
//! (D-TYPE-HOLDS-ITSELF refuses it), so its var has no tag here, nor does
//! a canvas whose sides are no canvas's (D-CANVAS-SIZE).

use std::collections::HashMap;

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{AssetData, AssetId, Mutability, Program, Type};
use ldh_ir::{canvas, sav};
use ldh_syntax::ast::ItemKind;

use crate::program::CheckedProgram;

/// The first holder of each tag: its name, its file and its line.
type First<'a> = (&'a str, usize, u32);

pub(crate) fn check(program: &CheckedProgram<'_>, typed: &Program) -> Vec<Diagnostic> {
    let vars: HashMap<&str, u16> = typed
        .globals
        .iter()
        .filter(|g| g.saved && g.mutability == Mutability::Var)
        .filter(|g| !holds_itself(typed, &g.ty, &mut Vec::new()))
        .map(|g| {
            (
                g.name.as_str(),
                sav::tag(&g.name, &sav::type_form(typed, &g.ty)),
            )
        })
        .collect();
    let canvases: HashMap<&str, u16> = (typed.assets.iter().enumerate())
        .filter_map(|(i, a)| match a.data {
            AssetData::Canvas { size, saved: true } => {
                let c = canvas::Canvas {
                    asset: AssetId(i as u32),
                    cols: u8::try_from(size.width / 8).ok()?,
                    rows: u8::try_from(size.height / 8).ok()?,
                    saved: true,
                    scene: None,
                };
                Some((a.name.as_str(), canvas::save_tag(&a.name, &c)))
            }
            _ => None,
        })
        .collect();
    let mut out = Vec::new();
    let mut seen: HashMap<u16, First<'_>> = HashMap::new();
    for (i, parse) in program.files.iter().enumerate() {
        for item in parse.file().items() {
            let (tags, what) = match item.kind {
                ItemKind::Var => (&vars, "var"),
                ItemKind::Canvas => (&canvases, "canvas"),
                _ => continue,
            };
            if program.symbols.refused(&item) {
                continue;
            }
            let name = match item.kind {
                ItemKind::Var => item.binding().and_then(|b| b.name()),
                _ => item.name(),
            };
            let Some(name) = name else {
                continue;
            };
            let Some(&tag) = tags.get(name.text) else {
                continue;
            };
            let at = parse.span(name.token.start, name.token.end());
            let Some(&(other, file, line)) = seen.get(&tag) else {
                seen.insert(tag, (name.text, i, at.line));
                continue;
            };
            let place = if file == i {
                format!(":{line}")
            } else {
                format!("{}:{line}", program.files[file].file_name())
            };
            let tag = format!("0x{tag:04X}");
            let args = [
                ("name", name.text),
                ("other", other),
                ("at", place.as_str()),
                ("tag", tag.as_str()),
            ];
            let d = match item.kind {
                ItemKind::Canvas => {
                    Diagnostic::from_catalog_alternative(Code::SavedTagClash, 0, at, &args)
                }
                _ => Diagnostic::from_catalog(Code::SavedTagClash, at, &args),
            }
            .expect("08's template, filled with its holes")
            .with_item(format!("{what} {}", name.text));
            out.push(d);
        }
    }
    out
}

/// Whether `t` holds a record or union that holds itself, through the
/// records, unions, arrays and optionals `sav::type_form` spells out
/// (`path`: the ones being read), so that the form, which follows them,
/// would not end.
fn holds_itself(p: &Program, t: &Type, path: &mut Vec<Type>) -> bool {
    match t {
        Type::Record(_) | Type::Union(_) => {
            if path.contains(t) {
                return true;
            }
            path.push(t.clone());
            let held = match t {
                Type::Record(id) => (p.records.get(id.index()).into_iter())
                    .flat_map(|d| &d.fields)
                    .any(|f| holds_itself(p, &f.ty, path)),
                Type::Union(id) => (p.unions.get(id.index()).into_iter())
                    .flat_map(|d| &d.variants)
                    .flat_map(|v| &v.fields)
                    .any(|f| holds_itself(p, &f.ty, path)),
                _ => false,
            };
            path.pop();
            held
        }
        Type::Array(elem, _) | Type::Optional(elem) => holds_itself(p, elem, path),
        _ => false,
    }
}
