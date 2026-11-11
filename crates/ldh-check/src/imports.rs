//! Names a selective import brings in, `use std.m { x }` (checker gap audit,
//! unit 2): each is the embedded module's typed member, so `step()` is
//! checked as `platformer.step()` is; a name the module lacks is
//! D-UNKNOWN-NAME at the `use`; and a name two `use` lines bring in from
//! different modules is D-AMBIGUOUS-NAME at each use (question 153), never
//! at the imports, so two imports of a name nothing uses are harmless.
//!
//! An imported type (`use std.platformer { Body }`) is still Unknown as a
//! written type: a kind conforming to an imported protocol records it by
//! its bare name, which a qualified type would not match.
//!
//! A name both declared and brought in by `use m { x }` is D-MEMBER-TWICE
//! at the later of the two (rulings ▸ Forty-third round 6, question 155),
//! and means the declaration either way (symbols.rs `declare`); the
//! qualified form, `platformer.step`, stays legal beside it.

use std::collections::{HashMap, HashSet};

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::Parse;
use ldh_syntax::ast::{Item, ItemKind, Name};

use crate::check::Checker;
use crate::symbols::{Def, Symbols, declared_names, use_path};
use crate::ty::Ty;

/// One name a `use` brings in: its file, the name, the path written and
/// the module's reach (the path's last word).
struct Brought<'a> {
    file: usize,
    name: Name<'a>,
    path: String,
    reach: &'a str,
}

/// D-MEMBER-TWICE for each name of `files` both declared and brought in by
/// `use m { x }`, at the later of the two in source order (file, then
/// offset): at each such `use` after the declaration, and once at the
/// declaration when a `use` comes before it.
pub(crate) fn declared_and_imported(files: &[Parse]) -> Vec<Diagnostic> {
    let mut declared: HashMap<&str, (usize, Name<'_>)> = HashMap::new();
    let mut brought: Vec<Brought<'_>> = Vec::new();
    for (file, parse) in files.iter().enumerate() {
        for item in parse.file().items() {
            if item.kind != ItemKind::Use {
                for name in declared_names(&item) {
                    declared.entry(name.text).or_insert((file, name));
                }
                continue;
            }
            let path = use_path(&item);
            let Some(&reach) = path.last() else { continue };
            for &name in item.item_words().iter().skip(1) {
                let path = path.join(".");
                brought.push(Brought {
                    file,
                    name,
                    path,
                    reach,
                });
            }
        }
    }
    let mut out = Vec::new();
    let mut at_declaration: HashSet<&str> = HashSet::new();
    for b in &brought {
        let Some(&(file, decl)) = declared.get(b.name.text) else {
            continue;
        };
        let later = (b.file, b.name.token.start) > (file, decl.token.start);
        if !later && !at_declaration.insert(decl.text) {
            continue;
        }
        let (at, other) = if later {
            ((b.file, b.name), (file, decl))
        } else {
            ((file, decl), (b.file, b.name))
        };
        out.push(twice(files, b, at, other, later));
    }
    out
}

/// The diagnostic at `at` for the name `b` brings in and a declaration
/// also binds; `other` is the earlier of the two, and `import_later` says
/// which `at` is.
fn twice(
    files: &[Parse],
    b: &Brought<'_>,
    (file, at): (usize, Name<'_>),
    (other_file, other): (usize, Name<'_>),
    import_later: bool,
) -> Diagnostic {
    let span = |f: usize, n: Name<'_>| files[f].span(n.token.start, n.token.end());
    let here = span(file, at);
    let there = span(other_file, other);
    let place = if there.file == here.file {
        format!(":{}", there.line)
    } else {
        format!("{}:{}", there.file, there.line)
    };
    let name = b.name.text;
    let mut d = Diagnostic::from_catalog(
        Code::MemberTwice,
        here,
        &[("member", name), ("owner", "the program")],
    )
    .expect("08's template for D-MEMBER-TWICE");
    d.message.push_str(&if import_later {
        format!(
            "; it is declared at {place}, and use {} brings it in here",
            b.path
        )
    } else {
        format!(
            "; use {} brings it in at {place}, and it is declared here",
            b.path
        )
    });
    d.with_remedy(format!(
        "leave {name} out of the braces of use {} and write it qualified, {}.{name}, or rename the declaration",
        b.path, b.reach
    ))
}

impl<'a> Symbols<'a> {
    /// Records that `use PATH { name }` brings `name` from the module reached
    /// as `reach` (PATH's last word).
    pub(crate) fn note_import(&mut self, name: &'a str, path: String, reach: &'a str) {
        let from = self.imports.entry(name).or_default();
        if !from.iter().any(|(p, _)| *p == path) {
            from.push((path, reach));
            from.sort();
        }
    }

    /// The first two modules, by path, that bring `name` in, when more than
    /// one does: `(path, reach)` each.
    fn ambiguity(&self, name: &str) -> Option<[&(String, &'a str); 2]> {
        match self.imports.get(name)?.as_slice() {
            [a, b, ..] => Some([a, b]),
            _ => None,
        }
    }
}

impl<'a> Checker<'a, '_> {
    /// The use of imported `name`: after D-AMBIGUOUS-NAME, None; else the
    /// qualified member (`platformer.step`) and what it declares, when its
    /// module is embedded and has it.
    pub fn imported(&mut self, name: Name<'a>) -> Option<(&'a str, Def)> {
        if let Some([(first, a), (second, b)]) = self.syms.ambiguity(name.text) {
            let n = name.text;
            let args = [
                ("name", n),
                ("first", &format!("{first}.{n}")),
                ("second", &format!("{second}.{n}")),
                ("first_short", &format!("{a}.{n}")),
                ("second_short", &format!("{b}.{n}")),
            ];
            let (start, end) = (name.token.start, name.token.end());
            self.report(Code::AmbiguousName, start, end, &args);
            return None;
        }
        let module = self.syms.imports.get(name.text)?.first()?.1;
        self.syms.std_module(module)?;
        self.syms.std_member(module, name.text)
    }

    /// Imported `name` as a value: a constant's or `var`'s type.
    pub fn imported_value(&mut self, name: Name<'a>) -> Ty {
        match self.imported(name) {
            Some((q, Def::Var | Def::Const)) => self.syms.global(q).cloned().unwrap_or(Ty::Unknown),
            _ => Ty::Unknown,
        }
    }

    /// `use PATH { x, y }` for an embedded module reached as `reach`:
    /// D-UNKNOWN-NAME at each name the module lacks.
    pub fn selective_names(&mut self, item: &Item<'a>, reach: &str) {
        if self.syms.std_module(reach).is_none() {
            return;
        }
        for w in item.item_words().iter().skip(1) {
            if self.syms.std_member(reach, w.text).is_none() {
                self.unknown_std_member(reach, w.token.start, *w);
            }
        }
    }
}
