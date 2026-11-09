//! The nearest-name suggestion of D-UNKNOWN-NAME.

use crate::check::Checker;

impl Checker<'_, '_> {
    /// The declared names closest to `name` in spelling, for D-UNKNOWN-NAME.
    pub fn nearest(&self, name: &str) -> String {
        let mut names: Vec<&str> = self.syms.defs.keys().copied().collect();
        names.extend(self.scopes.iter().flatten().map(|(n, _)| *n));
        let mut best: Vec<(usize, &str)> = names
            .into_iter()
            .map(|n| (distance(name, n), n))
            .filter(|(d, _)| *d <= 2)
            .collect();
        best.sort();
        best.dedup();
        if best.is_empty() {
            return "none".to_owned();
        }
        let top = best[0].0;
        best.iter()
            .filter(|(d, _)| *d == top)
            .map(|(_, n)| *n)
            .collect::<Vec<_>>()
            .join(", ")
    }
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
