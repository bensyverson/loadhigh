//! D-SAVED-TAG-CLASH (review rv165 F3; 05 ▸ Save/SRAM): two `saved` vars
//! whose save tags are the same. A slot's records are found by tag, so
//! the interpreter restored each var of the tag from the last record of
//! it, and the ROM build failed (ldh-lower saves.rs); refused here, both
//! executors refuse it. The tag is ldh-ir's own (`sav::tag` over the
//! name and `sav::type_form`), read from the typed AST, since a var with
//! no written type has its type only there: so this runs after the
//! elaborator, on its tree, and reports at the second var's name, the
//! files in order and each top to bottom. A type that holds itself has
//! no form (D-TYPE-HOLDS-ITSELF refuses it), so its var has no tag here.

use std::collections::HashMap;

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{Mutability, Program, RecordId, Type};
use ldh_ir::sav;
use ldh_syntax::ast::ItemKind;

use crate::program::CheckedProgram;

/// The first var of each tag: its name, its file and its line.
type First<'a> = (&'a str, usize, u32);

pub(crate) fn check(program: &CheckedProgram<'_>, typed: &Program) -> Vec<Diagnostic> {
    let tags: HashMap<&str, u16> = typed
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
    let mut out = Vec::new();
    let mut seen: HashMap<u16, First<'_>> = HashMap::new();
    for (i, parse) in program.files.iter().enumerate() {
        for item in parse.file().items() {
            if item.kind != ItemKind::Var || program.symbols.refused(&item) {
                continue;
            }
            let Some(binding) = item.binding() else {
                continue;
            };
            let Some(name) = binding.name() else {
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
            let d = Diagnostic::from_catalog(
                Code::SavedTagClash,
                at,
                &[
                    ("name", name.text),
                    ("other", other),
                    ("at", &place),
                    ("tag", &tag),
                ],
            )
            .expect("08's template, filled with its holes")
            .with_item(format!("var {}", name.text));
            out.push(d);
        }
    }
    out
}

/// Whether `t` holds a record that holds itself, through the records,
/// arrays and optionals `sav::type_form` spells out (`path`: the records
/// being read), so that the form, which follows them, would not end.
fn holds_itself(p: &Program, t: &Type, path: &mut Vec<RecordId>) -> bool {
    match t {
        Type::Record(id) => {
            if path.contains(id) {
                return true;
            }
            path.push(*id);
            let held = (p.records.get(id.index()).into_iter())
                .flat_map(|d| &d.fields)
                .any(|f| holds_itself(p, &f.ty, path));
            path.pop();
            held
        }
        Type::Array(elem, _) | Type::Optional(elem) => holds_itself(p, elem, path),
        _ => false,
    }
}
