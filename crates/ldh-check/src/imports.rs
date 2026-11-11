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

use ldh_diag::Code;
use ldh_syntax::ast::{Item, Name};

use crate::check::Checker;
use crate::symbols::{Def, Symbols};
use crate::ty::Ty;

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
