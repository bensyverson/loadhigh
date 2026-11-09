//! The nearest names to a mistyped word: what "did you mean" offers.

/// The candidates closest to `word`, nearest first, at most three. Close
/// means an edit distance of at most a third of the word's length (at least
/// 1), or a shared prefix of three letters or more. Ties keep candidate order.
pub(crate) fn near<'a>(word: &str, candidates: &[&'a str]) -> Vec<&'a str> {
    let limit = (word.chars().count() / 3).max(1);
    let mut scored: Vec<(usize, usize, &'a str)> = candidates
        .iter()
        .enumerate()
        .filter_map(|(i, &c)| {
            let d = distance(word, c);
            let prefix = word.len() >= 3 && (c.starts_with(word) || word.starts_with(c));
            (d <= limit || prefix).then_some((d, i, c))
        })
        .collect();
    scored.sort();
    let mut out: Vec<&'a str> = Vec::new();
    for (_, _, c) in scored {
        if !out.contains(&c) {
            out.push(c);
        }
    }
    out.truncate(3);
    out
}

/// Levenshtein distance over chars.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = (diagonal + usize::from(ca != *cb))
                .min(row[j] + 1)
                .min(above + 1);
            diagonal = above;
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typos_and_prefixes_are_near_nearest_first() {
        let names = ["traps", "types", "tests", "text", "raster"];
        assert_eq!(near("trap", &names), ["traps"]);
        assert_eq!(near("tex", &names), ["text"]);
        assert_eq!(near("rast", &names), ["raster"]);
        assert_eq!(near("zzzz", &names), Vec::<&str>::new());
    }

    #[test]
    fn distance_counts_edits() {
        assert_eq!(distance("kitten", "sitting"), 3);
        assert_eq!(distance("", "abc"), 3);
        assert_eq!(distance("same", "same"), 0);
    }
}
