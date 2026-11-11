//! A top-level name declared twice (rulings ▸ Forty-fourth round 1,
//! question 170): two declarations of one name, of any kinds, in one file
//! or two, are D-MEMBER-TWICE at the later in source order (files in
//! order, each top to bottom), and so is a declaration named like a
//! module's reach, `proc platformer` beside `use std.platformer`, at
//! whichever of the two comes later. The bare name means the first
//! (symbols.rs `declare`), so what a use resolves to never depends on
//! which item comes later. No fix: no edit keeps every use's meaning.
//!
//! A program's own `Choice` (the menu's result union, question 174), `Dir`
//! or `TileProps` (question 181) is D-SHADOWS-BUILTIN at its declaration,
//! and that is the one diagnostic: the program's uses of the name go quiet
//! (rulings ▸ Forty-seventh round 2; symbols.rs ▸ quiet_built_in_type),
//! while a built-in's own value keeps the built-in type. A name both
//! declared and brought in by `use m { x }` is imports.rs's.

use std::collections::HashMap;

use ldh_diag::{Code, Diagnostic, Span};
use ldh_syntax::Parse;
use ldh_syntax::ast::ItemKind;

use crate::imports::{name_span, place};
use crate::symbols::declared_names;

/// The first holder of a top-level name: a declaration, or a `use`'s reach
/// with its written path.
enum First {
    Declared(Span),
    Reach(Span, String),
}

/// The built-in types a program may not declare again.
pub(crate) const BUILT_IN_TYPES: [&str; 3] = ["Choice", "Dir", crate::symbols::TILE_PROPS];

/// The diagnostics for `files`' top-level names declared twice.
pub(crate) fn declared_twice(files: &[Parse]) -> Vec<Diagnostic> {
    let mut first: HashMap<&str, First> = HashMap::new();
    let mut out = Vec::new();
    for (f, parse) in files.iter().enumerate() {
        for item in parse.file().items() {
            if item.kind == ItemKind::Use {
                let Some(reach) = reach_token(&item) else {
                    continue;
                };
                let (text, here) = (reach.0, parse.span(reach.1, reach.2));
                let path = crate::symbols::use_path(&item).join(".");
                match first.get(text) {
                    Some(First::Declared(there)) => {
                        let tail = format!(
                            "; it is declared at {}, and use {path} brings it in here",
                            place(&here, there)
                        );
                        out.push(twice(here, text, &tail, &reach_remedy(&path, text)));
                    }
                    Some(First::Reach(..)) => {}
                    None => {
                        first.insert(text, First::Reach(here, path));
                    }
                }
                continue;
            }
            for name in declared_names(&item) {
                let here = name_span(files, f, name);
                if BUILT_IN_TYPES.contains(&name.text) {
                    let keyword = item.item_words().first().map_or("", |w| w.text);
                    let decl = format!("{keyword} {}", name.text);
                    out.push(
                        Diagnostic::from_catalog(
                            Code::ShadowsBuiltin,
                            here,
                            &[("decl", &decl), ("name", name.text)],
                        )
                        .expect("08's template for D-SHADOWS-BUILTIN"),
                    );
                    continue;
                }
                match first.get(name.text) {
                    Some(First::Declared(there)) => {
                        let tail = format!(
                            "; it is declared at {}, and again here",
                            place(&here, there)
                        );
                        out.push(twice(here, name.text, &tail, "delete one, or rename it"));
                    }
                    Some(First::Reach(there, path)) => {
                        let tail = format!(
                            "; use {path} brings it in at {}, and it is declared here",
                            place(&here, there)
                        );
                        let remedy = reach_remedy(path, name.text);
                        out.push(twice(here, name.text, &tail, &remedy));
                    }
                    None => {
                        first.insert(name.text, First::Declared(here));
                    }
                }
            }
        }
    }
    out
}

/// The text and range of the last word of `use` item `item`'s path, the
/// name the module is reached by.
fn reach_token<'a>(item: &ldh_syntax::ast::Item<'a>) -> Option<(&'a str, usize, usize)> {
    let path = item
        .syntax()
        .nodes()
        .find(|n| n.kind == ldh_syntax::NodeKind::Path)?;
    let t = path
        .significant_tokens()
        .filter(|t| t.kind == ldh_syntax::TokenKind::Ident)
        .last()?;
    Some((t.text(item.source_text()), t.start, t.end()))
}

/// The remedy for a declaration named like the reach of `use PATH`.
fn reach_remedy(path: &str, name: &str) -> String {
    format!("rename the declaration: use {path} reaches the module's members as {name}.x")
}

/// D-MEMBER-TWICE at `here` for `name`, with `tail` after the catalog's
/// message and `remedy`.
fn twice(here: Span, name: &str, tail: &str, remedy: &str) -> Diagnostic {
    let mut d = Diagnostic::from_catalog(
        Code::MemberTwice,
        here,
        &[("member", name), ("owner", "the program")],
    )
    .expect("08's template for D-MEMBER-TWICE");
    d.message.push_str(tail);
    d.with_remedy(remedy)
}
