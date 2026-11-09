//! What every body's walk needs to know about the whole program: the
//! fonts whose `text` waits, the vars `save` and `restore` copy, and what
//! spawning each kind reads.

use std::collections::{HashMap, HashSet};

use ldh_syntax::NodeKind;
use ldh_syntax::ast::ItemKind;

use super::scope::Scope;
use super::storage::Storage;
use super::walk::preorder;
use crate::program::CheckedProgram;

pub(crate) struct Env<'a> {
    /// The fonts declared `variable` (02 ▸ Fonts), whose `text` is a
    /// primitive wait (04 §7 ▸ Fonts in text).
    pub variable_fonts: HashSet<&'a str>,
    /// The vars declared `saved` (04 ▸ Power-on).
    pub saved: Vec<String>,
    /// What spawning each actor kind reads: its field defaults' reads,
    /// evaluated as the spawn sets the new actor's fields (04 ▸ 3).
    pub spawn_reads: HashMap<&'a str, Vec<Storage>>,
}

impl<'a> Env<'a> {
    pub fn of(program: &CheckedProgram<'a>) -> Self {
        let mut env = Env {
            variable_fonts: HashSet::new(),
            saved: Vec::new(),
            spawn_reads: HashMap::new(),
        };
        for (file, parse) in program.files.iter().enumerate() {
            for item in parse.file().items() {
                let words = item.item_words();
                let Some(name) = item.name().map(|n| n.text) else {
                    continue;
                };
                match item.kind {
                    ItemKind::Font if words.iter().any(|w| w.text == "variable") => {
                        env.variable_fonts.insert(name);
                    }
                    ItemKind::Var if words.iter().any(|w| w.text == "saved") => {
                        env.saved.push(name.to_owned());
                    }
                    ItemKind::Actor => {
                        let scope = Scope::bare(program, file, Some(name), None);
                        let mut reads = Vec::new();
                        for f in item.fields() {
                            if let Some(d) = f.default() {
                                reads.extend(default_reads(&scope, d.syntax()));
                            }
                        }
                        env.spawn_reads.insert(name, reads);
                    }
                    _ => {}
                }
            }
        }
        env
    }
}

/// What a field default `n` reads. A call in a default is Unknown: its
/// callee's facts are not closed yet when the walk needs these.
fn default_reads(scope: &Scope<'_, '_>, n: ldh_syntax::ast::Node<'_>) -> Vec<Storage> {
    let mut out = Vec::new();
    for d in preorder(n, |_| true) {
        match d.kind() {
            NodeKind::NameRef => {
                let name = d.words().next().map_or("", |w| w.text);
                out.extend(scope.name_read(scope.resolution(d), name));
            }
            NodeKind::FieldExpr => out.extend(scope.field_read(d)),
            NodeKind::Literal if d.text().starts_with('"') => {
                out.extend(scope.template_reads(d.text()));
            }
            NodeKind::CallExpr | NodeKind::SpawnExpr | NodeKind::AwaitExpr => {
                out.push(Storage::Unknown);
            }
            _ => {}
        }
    }
    out
}
