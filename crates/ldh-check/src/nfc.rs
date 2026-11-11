//! A string literal's value normalized to NFC (design part 02 ▸ NFC), through
//! the one composition table gbcli publishes for itself and its consumers,
//! `gbcli_protocol::marks`: each singleton is mapped first, then each table
//! mark is joined to the character before it while the table has the pair,
//! left to right, with no reordering. A combining mark of the table's class
//! that it does not join is [`Unjoined`]: D-UNKNOWN-DECOMPOSED. One pass,
//! constant work per character.

// The only path to gbcli's table: the dependency is one line to change here.
use gbcli_protocol::marks;

/// A combining mark the table did not join to what precedes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unjoined<T> {
    /// The unit before the mark, as composed so far: a character, or `None`
    /// for a unit that is no character (a template hole or a named glyph).
    /// `None` outside means the mark starts the string.
    pub before: Option<(Option<char>, T)>,
    /// The mark, after singletons are mapped.
    pub mark: char,
    /// The mark's tag.
    pub at: T,
}

/// A value after composition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Composed<T> {
    /// The units in order, each composed letter tagged as its base was.
    pub units: Vec<(Option<char>, T)>,
    /// The first unjoined mark of each cluster, in order; the marks after it
    /// in the same run belong to the cluster already refused.
    pub unjoined: Vec<Unjoined<T>>,
}

/// Composes `units`, each a character (or `None` for a unit that is no
/// character, which no mark joins) with a tag the caller places it by.
pub fn compose<T: Copy>(units: impl IntoIterator<Item = (Option<char>, T)>) -> Composed<T> {
    let mut out: Vec<(Option<char>, T)> = Vec::new();
    let mut unjoined = Vec::new();
    // Whether the run of marks being read already has an unjoined one.
    let mut refused = false;
    for (unit, tag) in units {
        let Some(c) = unit.map(|c| marks::singleton(c).unwrap_or(c)) else {
            refused = false;
            out.push((None, tag));
            continue;
        };
        if !marks::is_combining_mark(c) {
            refused = false;
            out.push((Some(c), tag));
            continue;
        }
        let joined = match out.last() {
            Some((Some(base), _)) if !refused => marks::compose(*base, c),
            _ => None,
        };
        match (joined, out.last_mut()) {
            (Some(letter), Some(last)) => last.0 = Some(letter),
            _ => {
                if !refused {
                    unjoined.push(Unjoined {
                        before: out.last().copied(),
                        mark: c,
                        at: tag,
                    });
                }
                refused = true;
                out.push((Some(c), tag));
            }
        }
    }
    Composed {
        units: out,
        unjoined,
    }
}

/// `text` composed, unjoined marks kept as they are.
pub fn normalize(text: &str) -> String {
    compose(text.chars().map(|c| (Some(c), ())))
        .units
        .into_iter()
        .filter_map(|(c, ())| c)
        .collect()
}
