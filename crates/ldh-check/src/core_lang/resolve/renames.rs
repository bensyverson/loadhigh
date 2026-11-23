//! The rename suggestion of a local that hides a field, a local or a
//! built-in (diagnostics audit ▸ Part 1 §6; rulings ▸ Hundred-twenty-first
//! round 3: a rename that invents a name is a suggestion).

use ldh_diag::Code;

use super::{Res, Resolver};

impl Resolver<'_, '_> {
    /// Gives each D-SHADOWS-FIELD, D-SHADOWS-LOCAL and D-SHADOWS-BUILTIN
    /// at a local's binder among the item's diagnostics from index `diags`
    /// the suggestion that renames the binder and every name resolved to
    /// its slot (those from index `names`) to a name no word of the file
    /// and no declaration holds, `cpu2`. A parameter has no binder slot,
    /// so it takes none: a call may label its argument with its name.
    pub fn rename_shadows(&mut self, diags: usize, names: usize) {
        let src = self.parse.source();
        for i in diags..self.out.diags.len() {
            let d = &self.out.diags[i];
            let shadows = matches!(
                d.code,
                Code::ShadowsField | Code::ShadowsLocal | Code::ShadowsBuiltin
            );
            if !shadows || !d.suggestions.is_empty() {
                continue;
            }
            let (start, end) = (d.primary.start, d.primary.end);
            let key = (self.file, start as u32, end as u32);
            let Some(&slot) = self.out.binders.get(&key) else {
                continue;
            };
            let name = &src[start..end];
            // A use's node may span more than the name, a place through
            // it (`cpu.x = 2`) its whole path: the name is its head. A use
            // that does not start with the name leaves the rename out,
            // since a partial one would change what the rest names.
            let head = |s: usize, e: usize| {
                let text = src.get(s..e)?;
                let rest = text.strip_prefix(name)?;
                let next = rest.chars().next();
                (!next.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_'))
                    .then_some((s, s + name.len()))
            };
            let uses: Option<Vec<(usize, usize)>> = self.out.names[names..]
                .iter()
                .filter(|n| n.res == Res::Local(slot) && n.origin.file.0 == self.file)
                .map(|n| (n.origin.span.start as usize, n.origin.span.end as usize))
                .filter(|&(s, _)| s != start)
                .map(|(s, e)| head(s, e))
                .collect();
            let Some(mut uses) = uses else {
                continue;
            };
            uses.sort_unstable();
            uses.dedup();
            let new = (2..)
                .map(|n| format!("{name}{n}"))
                .find(|w| {
                    !crate::renames::has_word(src, w) && !self.syms.defs.contains_key(w.as_str())
                })
                .expect("some number is free");
            let mut with = Some(d.clone());
            for (s, e) in std::iter::once((start, end)).chain(uses) {
                with = with.and_then(|d| d.with_suggestion(self.parse.span(s, e), name, &new).ok());
            }
            if let Some(with) = with {
                self.out.diags[i] = with;
            }
        }
    }
}
