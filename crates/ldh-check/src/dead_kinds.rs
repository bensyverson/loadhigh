//! W-KIND-NEVER-SPAWNED (question 810 (b); 08 Revision 795): an actor kind
//! no scene can spawn never runs. Liveness is ldh-ir spawns.rs ▸
//! `spawnable_kinds`, the walk ldh-lower's slot groups read, so a kind
//! warned here is one the ROM leaves out.
//!
//! Whether a kind is spawned is a fact of the whole game, so this is the
//! game check's ([`crate::ParsedGame::check`], what `ldh check`, `ldh
//! build` and an editor run), not [`crate::check`]'s, whose callers check
//! fragments (every test of the checker declares actors no scene spawns).
//! It reads the typed AST of an accepted program only: a refused one's
//! tree may lack the part that spawns a kind. Only the program's own
//! files' actors are judged: a std module's kinds are a library's, for
//! the games that spawn them, and are never in `program.files`.

use std::collections::HashMap;

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::ItemKind;

use crate::Checked;

/// W-KIND-NEVER-SPAWNED for each of the program's own actor kinds no
/// scene can spawn, in file order, then source order; none for a program
/// the checker refused.
pub(crate) fn check(checked: &Checked<'_>) -> Vec<Diagnostic> {
    let Some(typed) = checked.runnable() else {
        return Vec::new();
    };
    let program = &checked.program;
    let live = ldh_ir::spawns::spawnable_kinds(typed);
    let by_name: HashMap<&str, bool> = typed
        .kinds
        .iter()
        .zip(&live)
        .map(|(k, &l)| (k.name.as_str(), l))
        .collect();
    let no_scene = typed.scenes.is_empty();
    let mut out = Vec::new();
    for parse in program.files {
        for item in parse.file().items() {
            if item.kind != ItemKind::Actor || program.symbols.refused(&item) {
                continue;
            }
            let Some(name) = item.name() else {
                continue;
            };
            if by_name.get(name.text) != Some(&false) {
                continue;
            }
            let at = parse.span(name.token.start, name.token.end());
            let args = [("kind", name.text)];
            let d = if no_scene {
                Diagnostic::from_catalog_also(Code::KindNeverSpawned, at, &args)
            } else {
                Diagnostic::from_catalog(Code::KindNeverSpawned, at, &args)
            };
            out.push(
                d.expect("08's template, filled with its holes")
                    .with_item(format!("actor {}", name.text)),
            );
        }
    }
    out
}
