//! `use` is per file (rulings ▸ Seventieth round 1; 05 ▸ Hardware access,
//! "a file reaches them with `use`"): a std module's name, and a name a
//! `use m { x }` brings, are declared in the files that write the `use`
//! and in no other. The symbols are collected program-wide, since a module
//! is one instance however many files reach it; a file that lacks a `use`
//! another file has is checked against its own view of them, those names
//! taken out, so naming one there is D-UNKNOWN-NAME as with no `use` at
//! all, and the fix adds the `use` (nearest.rs ▸ report_unknown; the
//! resolver's twin in core_lang/resolve).

use std::collections::HashSet;

use ldh_syntax::Parse;
use ldh_syntax::ast::ItemKind;

use crate::symbols::{Def, Symbols, use_path};

/// The names file `file`'s own `use` lines declare: each module's reach
/// (`reg`) and each name brought in braces (`scx`).
fn declared_by_uses(parse: &Parse) -> HashSet<&str> {
    let mut names = HashSet::new();
    for item in parse.file().items() {
        if item.kind != ItemKind::Use {
            continue;
        }
        if let Some(reach) = use_path(&item).last() {
            names.insert(*reach);
        }
        for w in item.item_words().iter().skip(1) {
            names.insert(w.text);
        }
    }
    names
}

/// The symbols file `file` of `files` sees: `syms` itself, None, when it
/// writes every `use` that matters to it; else a copy without the module
/// reaches and brought names only other files' `use` lines declare. A
/// name the program itself declares stays, in every file.
pub(crate) fn file_symbols<'a>(
    syms: &Symbols<'a>,
    files: &'a [Parse],
    file: usize,
) -> Option<Box<Symbols<'a>>> {
    if files.len() < 2 {
        return None;
    }
    let own = declared_by_uses(&files[file]);
    let mut hidden: Vec<&'a str> = Vec::new();
    for (i, parse) in files.iter().enumerate() {
        if i == file {
            continue;
        }
        for name in declared_by_uses(parse) {
            let from_use = matches!(syms.def(name), Some(Def::Module | Def::Imported));
            if from_use && !own.contains(name) && !hidden.contains(&name) {
                hidden.push(name);
            }
        }
    }
    if hidden.is_empty() {
        return None;
    }
    let mut mine = syms.clone();
    for name in hidden {
        mine.defs.remove(name);
        mine.modules.remove(name);
    }
    Some(Box::new(mine))
}

impl Symbols<'_> {
    /// The `use` line that would declare `name`, undeclared here: an
    /// embedded std module's reach (`use std.hw.gb.reg`), or a name
    /// another file's `use` brings in braces, from the one module that
    /// brings it (`use std.hw.gb.reg { scx }`); None for any other name.
    pub(crate) fn missing_use(&self, name: &str) -> Option<String> {
        if self.defs.contains_key(name) {
            return None;
        }
        if let Some(m) = ldh_std::Module::ALL.iter().find(|m| m.name() == name) {
            return Some(format!("use {}", m.path()));
        }
        match self.imports.get(name)?.as_slice() {
            [(path, _)] => Some(format!("use {path} {{ {name} }}")),
            _ => None,
        }
    }
}

/// D-UNKNOWN-NAME's remedy where `line`, a `use`, would declare the name.
pub(crate) fn missing_use_remedy(line: &str) -> String {
    format!("add {line} to this file: a use reaches only its own file")
}
