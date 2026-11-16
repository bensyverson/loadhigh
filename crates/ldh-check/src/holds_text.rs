//! Whether a read can show a stored template: only a value whose type can
//! hold text (03 ▸ Naming a scene's field, Revision 213; review rv108 F5),
//! for D-SCENE-NOT-CURRENT (scene_current_steps.rs) and
//! D-LET-NOT-CONSTANT (const_let/reads/walk.rs), and for the parameters
//! a `fn` shows (shown_params.rs).

use std::collections::HashSet;

use ldh_syntax::ast::Node;

use crate::program::{CheckedProgram, NodeKey};
use crate::ty::Ty;

/// Whether expression `n` in `file` has a type no text can be part of
/// (a number, a flag, an enum), so reading it shows no template. A type
/// the checker did not record may.
pub(crate) fn holds_no_text(program: &CheckedProgram<'_>, file: usize, n: Node<'_>) -> bool {
    program
        .expr_types
        .get(&NodeKey::of(file, n))
        .is_some_and(|ty| type_holds_no_text(program, ty))
}

/// Whether no text can be part of a value of type `ty`.
pub(crate) fn type_holds_no_text(program: &CheckedProgram<'_>, ty: &Ty) -> bool {
    let syms = &program.symbols;
    let mut seen: HashSet<&str> = HashSet::new();
    let mut todo = vec![ty];
    while let Some(ty) = todo.pop() {
        match ty {
            Ty::Unit
            | Ty::Bool
            | Ty::Int(_)
            | Ty::IntLit(_)
            | Ty::FixedLit
            | Ty::Fx
            | Ty::Px
            | Ty::V2
            | Ty::Vel2
            | Ty::Enum(_)
            | Ty::Tile(_)
            | Ty::Index(..)
            | Ty::Frame(_)
            | Ty::Anim(_) => {}
            Ty::Optional(t) | Ty::Array(t, _) | Ty::Ring(t, _) => todo.push(t),
            Ty::Record(r) => {
                if seen.insert(r) {
                    todo.extend(
                        syms.records
                            .get(r.as_str())
                            .into_iter()
                            .flatten()
                            .map(|f| &f.ty),
                    );
                }
            }
            Ty::Union(u) => {
                if seen.insert(u) {
                    let variants = syms.unions.get(u.as_str()).into_iter().flatten();
                    todo.extend(variants.flat_map(|v| v.fields.iter().map(|f| &f.ty)));
                }
            }
            // A row stands for its record (03 ▸ Tables).
            Ty::Row(t, _) => match syms.tables.get(t.as_str()) {
                Some(sig) if seen.insert(sig.row) => {
                    todo.extend(
                        syms.records
                            .get(sig.row)
                            .into_iter()
                            .flatten()
                            .map(|f| &f.ty),
                    );
                }
                Some(_) => {}
                None => return false,
            },
            _ => return false,
        }
    }
    true
}
