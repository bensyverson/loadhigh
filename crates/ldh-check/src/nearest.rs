//! The nearest-name suggestion of D-UNKNOWN-NAME, and its report.

use ldh_diag::{Code, Diagnostic};

use crate::check::Checker;

impl Checker<'_, '_> {
    /// The declared names closest to `name` in spelling, for D-UNKNOWN-NAME,
    /// joined by `, `; empty when none is near.
    pub fn nearest(&self, name: &str) -> String {
        let names = self
            .syms
            .defs
            .keys()
            .copied()
            .chain(self.scopes.iter().flatten().map(|(n, _)| *n));
        closest(name, names).join(", ")
    }

    /// D-UNKNOWN-NAME for `name` over `start..end`, with the nearest names
    /// when `nearest` is not empty and 08's wording without them when it is
    /// (rulings ▸ Twenty-fourth round 1, open question 18).
    pub fn report_unknown(&mut self, name: &str, nearest: &str, start: usize, end: usize) {
        if !nearest.is_empty() {
            self.report(
                Code::UnknownName,
                start,
                end,
                &[("name", name), ("nearest", nearest)],
            );
            return;
        }
        let d = Diagnostic::from_catalog_also(
            Code::UnknownName,
            self.parse.span(start, end),
            &[("name", name)],
        )
        .expect("08's second wording for D-UNKNOWN-NAME");
        let d = if self.label.is_empty() {
            d
        } else {
            d.with_item(self.label.clone())
        };
        self.out.diags.push(d);
    }

    /// D-UNKNOWN-NAME for a name not declared, suggesting the nearest.
    pub fn report_undeclared(&mut self, name: &str, start: usize, end: usize) {
        let nearest = self.nearest(name);
        self.report_unknown(name, &nearest, start, end);
    }
}

/// The candidates within two edits of `name`, the closest ones only, sorted.
pub(crate) fn closest<'n>(name: &str, candidates: impl Iterator<Item = &'n str>) -> Vec<&'n str> {
    let mut best: Vec<(usize, &str)> = candidates
        .map(|n| (distance(name, n), n))
        .filter(|(d, _)| *d <= 2)
        .collect();
    best.sort();
    best.dedup();
    let Some(&(top, _)) = best.first() else {
        return Vec::new();
    };
    best.into_iter()
        .filter(|(d, _)| *d == top)
        .map(|(_, n)| n)
        .collect()
}

/// Levenshtein distance, for the nearest-name suggestion.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = (prev + usize::from(ca != *cb)).min(row[j] + 1).min(cur + 1);
            prev = cur;
        }
    }
    row[b.len()]
}
