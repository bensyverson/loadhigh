//! Question 603's interim bound on a stored text's copies (review rv115
//! F1): a stored template copies a local's or a parameter's value, and a
//! `text` local's value is itself a template, so `s = "{s}"` in a loop
//! nested one template in the next at every store, without bound, until
//! the interpreter overflowed its stack. Until question 603 rules what
//! copying a `text` hole means, a store past these bounds stops by name.

use crate::error::{R, Unsupported};
use crate::text::{Source, Step, Text, TextPart};
use crate::value::Val;

/// A stored text that would copy texts more than [`MAX_COPIES`] deep, or
/// hold more than [`MAX_PARTS`] pieces, which the interpreter stops by name
/// until question 603 rules what copying a `text` hole means.
const COPIES_TOO_DEEP: &str =
    "a stored text nesting copied texts more than 8 deep or past 4,096 pieces (open question 603)";
/// How many texts a stored text may nest through holes copied from a local
/// or a parameter (question 603's interim bound): `s = "{s}"` in a loop
/// nests one more at every store, without bound otherwise.
const MAX_COPIES: usize = 8;
/// How many pieces (glyph runs and holes) a stored text may hold through
/// its copies: a template of 16 copies of a local grows 16 times a store.
const MAX_PARTS: usize = 4_096;

/// Stops the store of `text` at `at`, by name, when it is past the bounds.
pub(crate) fn within_bounds(text: &Text, at: &str) -> R<()> {
    if within_copy_bounds(text) {
        Ok(())
    } else {
        Err(Unsupported::new(COPIES_TOO_DEEP, at).into())
    }
}

/// Whether this text, as stored, nests copied texts at most
/// [`MAX_COPIES`] deep and holds at most [`MAX_PARTS`] pieces through
/// them. A worklist: what it walks is the copies' values, records and
/// arrays included, whose nesting the stored bound and `MAX_NESTING`
/// limit, not the stack.
fn within_copy_bounds(text: &Text) -> bool {
    let mut parts = 0usize;
    let mut texts: Vec<(&Text, usize)> = vec![(text, 0)];
    let mut sources: Vec<(&Source, usize)> = Vec::new();
    let mut vals: Vec<(&Val, usize)> = Vec::new();
    while let Some((t, depth)) = texts.pop() {
        if depth > MAX_COPIES {
            return false;
        }
        parts += t.0.len();
        if parts > MAX_PARTS {
            return false;
        }
        for p in &t.0 {
            if let TextPart::Hole { source, .. } = p {
                sources.push((source, depth));
            }
        }
        while let Some((s, d)) = sources.pop() {
            match s {
                Source::Fixed(v) => vals.push((v, d)),
                Source::Place { .. } | Source::Single(_) => {}
                Source::ActorField { actor, .. } => sources.push((actor, d)),
                Source::Row { index, .. } => sources.push((index, d)),
                Source::Convert { value, .. } => sources.push((value, d)),
                Source::Step { base, step } => {
                    sources.push((base, d));
                    if let Step::Index(i) = step {
                        sources.push((i, d));
                    }
                }
            }
        }
        while let Some((v, d)) = vals.pop() {
            match v {
                Val::Text(inner) => texts.push((inner, d + 1)),
                Val::Array(items) | Val::Ring(items) | Val::Record(items) => {
                    vals.extend(items.iter().map(|i| (i, d)));
                }
                Val::Variant(_, items) => vals.extend(items.iter().map(|i| (i, d))),
                _ => {}
            }
        }
    }
    true
}
