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
//! qualified form, `platformer.step`, stays legal beside it. The fix leaves
//! the name out of the braces, which changes nothing a use means (Ben,
//! 2026-11-11).

use std::collections::{HashMap, HashSet};

use ldh_diag::{Code, Diagnostic, Span};
use ldh_syntax::Parse;
use ldh_syntax::ast::{Item, ItemKind, Name};

use crate::check::Checker;
use crate::symbols::{Def, Symbols, declared_names, use_path};
use crate::ty::Ty;

/// One name a `use` brings in: its file, the name, the path written, the
/// module's reach (the path's last word), its `use` (an index into the
/// braces read) and its place among that `use`'s names.
struct Brought<'a> {
    file: usize,
    name: Name<'a>,
    path: String,
    reach: &'a str,
    braces: usize,
    i: usize,
}

/// The braces of one `use m { … }`: its file, the names in them, and the
/// bytes leaving them all out deletes.
struct Braces<'a> {
    file: usize,
    names: Vec<Name<'a>>,
    whole: (usize, usize),
}

/// D-MEMBER-TWICE for each name of `files` both declared and brought in by
/// `use m { x }`, at the later of the two in source order (file, then
/// offset): at each such `use` after the declaration, and once at the
/// declaration when a `use` comes before it.
pub(crate) fn declared_and_imported(files: &[Parse], syms: &Symbols<'_>) -> Vec<Diagnostic> {
    let mut declared: HashMap<&str, (usize, Name<'_>)> = HashMap::new();
    let mut brought: Vec<Brought<'_>> = Vec::new();
    let mut braces: Vec<Braces<'_>> = Vec::new();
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
            let words = item.item_words();
            let names = words.get(1..).unwrap_or_default();
            for (i, &name) in names.iter().enumerate() {
                brought.push(Brought {
                    file,
                    name,
                    path: path.join("."),
                    reach,
                    braces: braces.len(),
                    i,
                });
            }
            braces.push(Braces {
                file,
                names: names.to_vec(),
                whole: whole_braces(&item, names),
            });
        }
    }
    let mut out = Vec::new();
    // Each diagnostic's `use`, and for each `use` its names refused.
    let mut of_use: Vec<usize> = Vec::new();
    let mut refused: Vec<Vec<bool>> = braces.iter().map(|b| vec![false; b.names.len()]).collect();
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
        // A name the embedded module lacks has no qualified form to offer
        // (review rv18 F7); D-UNKNOWN-NAME is at the `use` already.
        let lacks =
            syms.std_module(b.reach).is_some() && syms.std_member(b.reach, b.name.text).is_none();
        out.push(twice(files, b, at, other, later, lacks));
        of_use.push(b.braces);
        refused[b.braces][b.i] = true;
    }
    with_fixes(files, &braces, &refused, &of_use, &mut out);
    out
}

/// Gives the first diagnostic of each `use` the edits that leave every
/// name of it refused out of its braces, and the others of that `use`
/// none: one name's edit alone would share a comma with its neighbor's,
/// and edits applied together must not overlap (review rv19 L1).
fn with_fixes(
    files: &[Parse],
    braces: &[Braces<'_>],
    refused: &[Vec<bool>],
    of_use: &[usize],
    out: &mut [Diagnostic],
) {
    let mut fixed = vec![false; braces.len()];
    for (d, &u) in out.iter_mut().zip(of_use) {
        if std::mem::replace(&mut fixed[u], true) {
            continue;
        }
        let file = braces[u].file;
        for (start, end) in leave_out(&braces[u], &refused[u]) {
            if let Some(old) = files[file].source().get(start..end)
                && start < end
                && let Ok(with) = d.clone().with_fix(files[file].span(start, end), old, "")
            {
                *d = with;
            }
        }
    }
}

/// The bytes from the end of `use` item `item`'s path to the end of its
/// closing brace: what leaving every name of its braces out deletes (`use
/// std.m` stands without them).
fn whole_braces(item: &Item<'_>, names: &[Name<'_>]) -> (usize, usize) {
    let first = names.first().map_or(0, |n| n.token.start);
    let last = names.last().map_or(first, |n| n.token.end());
    let path_end = item
        .syntax()
        .nodes()
        .find(|n| n.kind == ldh_syntax::NodeKind::Path)
        .and_then(|p| p.last_token())
        .map_or(first, |t| t.end());
    let close = item
        .syntax()
        .significant_tokens()
        .find(|t| t.kind == ldh_syntax::TokenKind::RBrace)
        .map_or(last, |t| t.end());
    (path_end, close)
}

/// The byte ranges that leaving the names `refused` marks out of braces
/// `b` deletes, none overlapping: the braces whole when every name goes;
/// else each run of refused names with the comma after it, or before it
/// for a run that ends the list.
fn leave_out(b: &Braces<'_>, refused: &[bool]) -> Vec<(usize, usize)> {
    if refused.iter().all(|&r| r) {
        return vec![b.whole];
    }
    let n = b.names.len();
    let mut out = Vec::new();
    let mut i = 0;
    while i < n {
        if !refused[i] {
            i += 1;
            continue;
        }
        let run = i;
        while i < n && refused[i] {
            i += 1;
        }
        out.push(if i < n {
            (b.names[run].token.start, b.names[i].token.start)
        } else {
            (b.names[run - 1].token.end(), b.names[i - 1].token.end())
        });
    }
    out
}

/// The diagnostic at `at` for the name `b` brings in and a declaration
/// also binds, with no fix yet ([`with_fixes`]); `other` is the earlier of
/// the two, `import_later` says which `at` is, and `lacks` that the module
/// has no such member.
fn twice(
    files: &[Parse],
    b: &Brought<'_>,
    (file, at): (usize, Name<'_>),
    (other_file, other): (usize, Name<'_>),
    import_later: bool,
    lacks: bool,
) -> Diagnostic {
    let here = name_span(files, file, at);
    let place = place(&here, &name_span(files, other_file, other));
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
    d.with_remedy(if lacks {
        format!(
            "leave {name} out of the braces of use {}, which has no {name}",
            b.path
        )
    } else {
        format!(
            "leave {name} out of the braces of use {} and write it qualified, {}.{name}, or rename the declaration",
            b.path, b.reach
        )
    })
}

/// Where name `n` of file `f` is.
pub(crate) fn name_span(files: &[Parse], f: usize, n: Name<'_>) -> Span {
    files[f].span(n.token.start, n.token.end())
}

/// How a message at `here` names the place `there`: `:3` in the same file,
/// `a.ldh:3` in another.
pub(crate) fn place(here: &Span, there: &Span) -> String {
    if there.file == here.file {
        format!(":{}", there.line)
    } else {
        format!("{}:{}", there.file, there.line)
    }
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
    pub(crate) fn ambiguity(&self, name: &str) -> Option<[&(String, &'a str); 2]> {
        match self.imports.get(name)?.as_slice() {
            [a, b, ..] => Some([a, b]),
            _ => None,
        }
    }

    /// D-AMBIGUOUS-NAME at `span`, a use of `name`, when two modules bring
    /// it in and nothing declares it (03 Revision 38): reported by the Core
    /// resolver at a value, a callee or a place, by the elaborator at a
    /// written type, and by the declarations' post-pass at a conformance
    /// (question 428 (c); part 12 ▸ Where the checks no judge owns live).
    pub(crate) fn ambiguous_use(&self, name: &str, span: Span) -> Option<Diagnostic> {
        if self.def(name) != Some(Def::Imported) {
            return None;
        }
        let [(first, a), (second, b)] = self.ambiguity(name)?;
        let args = [
            ("name", name),
            ("first", &format!("{first}.{name}")),
            ("second", &format!("{second}.{name}")),
            ("first_short", &format!("{a}.{name}")),
            ("second_short", &format!("{b}.{name}")),
        ];
        Some(
            Diagnostic::from_catalog(Code::AmbiguousName, span, &args)
                .expect("08's template for D-AMBIGUOUS-NAME"),
        )
    }
}

impl<'a> Checker<'a, '_> {
    /// The use of imported `name`: None where two modules bring it in
    /// (its D-AMBIGUOUS-NAME is reported after the walk:
    /// Symbols::ambiguous_use); else the qualified member
    /// (`platformer.step`) and what it declares, when its module is
    /// embedded and has it.
    pub fn imported(&mut self, name: Name<'a>) -> Option<(&'a str, Def)> {
        if self.syms.ambiguity(name.text).is_some() {
            return None;
        }
        let module = self.syms.imports.get(name.text)?.first()?.1;
        self.syms.std_module(module)?;
        self.syms.std_member(module, name.text)
    }

    /// Imported `name` as a value: a constant's or `var`'s type, or a
    /// protocol's live conformers, as a program's protocol is (expr.rs ▸
    /// def_value; 03 Revision 107: an imported type is the module's).
    pub fn imported_value(&mut self, name: Name<'a>) -> Ty {
        self.imported_typed(name)
    }

    /// Imported `name`'s type, as a value or as a place
    /// written (std_members.rs ▸ imported_place).
    pub fn imported_typed(&mut self, name: Name<'a>) -> Ty {
        match self.imported(name) {
            // `nr13` brought from std.hw.gb.reg reads back $FF: the
            // elaborator's D-REGISTER-WRITE-ONLY.
            Some((q, Def::Var | Def::Const)) => self.syms.global(q).cloned().unwrap_or(Ty::Unknown),
            Some((q, Def::Protocol)) => Ty::Array(Box::new(Ty::Protocol(q.to_owned())), None),
            _ => Ty::Unknown,
        }
    }
}

/// `use P`'s D-UNKNOWN-NAME, in `parse`'s file: at the path when P is
/// neither a module ldh-std embeds nor one the design names that it does
/// not embed yet, else at each name `use P { x, y }` brings that the
/// embedded module lacks, with the nearest declared names. A declaration
/// check (decl_checks.rs), moved from the walk (question 428 (c)); it
/// names no item.
pub(crate) fn use_names(syms: &Symbols<'_>, parse: &Parse, item: &Item<'_>) -> Vec<Diagnostic> {
    let Some(path) = item
        .syntax()
        .nodes()
        .find(|n| n.kind == ldh_syntax::NodeKind::Path)
    else {
        return Vec::new();
    };
    let source = item.source_text();
    let words: Vec<&str> = path
        .significant_tokens()
        .filter(|t| t.kind == ldh_syntax::TokenKind::Ident)
        .map(|t| t.text(source))
        .collect();
    let written = words.join(".");
    let unknown = |name: &str, nearest: &str, at: (usize, usize)| {
        crate::nearest::unknown_name(syms, parse, name, nearest, at)
    };
    if ldh_std::Module::from_path(&written).is_some() {
        let Some(reach) = words.last().filter(|r| syms.std_module(r).is_some()) else {
            return Vec::new();
        };
        return item
            .item_words()
            .iter()
            .skip(1)
            .filter(|w| syms.std_member(reach, w.text).is_none())
            .map(|w| {
                let qualified = format!("{reach}.{}", w.text);
                let nearest =
                    crate::nearest::closest(&qualified, syms.defs.keys().copied()).join(", ");
                unknown(&qualified, &nearest, (w.token.start, w.token.end()))
            })
            .collect();
    }
    if ldh_std::UNEMBEDDED.contains(&written.as_str()) {
        return Vec::new();
    }
    let (Some(first), Some(last)) = (path.first_token(), path.last_token()) else {
        return Vec::new();
    };
    let known = ldh_std::Module::ALL
        .iter()
        .map(|m| m.path())
        .chain(ldh_std::UNEMBEDDED);
    let nearest = crate::nearest::closest(&written, known).join(", ");
    vec![unknown(&written, &nearest, (first.start, last.end()))]
}
