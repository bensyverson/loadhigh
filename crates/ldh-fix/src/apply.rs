//! Edits on text: which overlap, and the text with a set of them made.

use ldh_check::SourceFile;
use ldh_diag::Edit;

use crate::Change;

/// Whether `a` and `b` cannot both be made: their ranges share a byte, or
/// both insert at one place, where which goes first would be a guess. An
/// insertion at a replacement's edge is made beside it. Equal edits never
/// conflict: two diagnostics may ask for one edit, and it is made once.
pub(crate) fn conflict(a: &Edit, b: &Edit) -> bool {
    if a.span.file != b.span.file || same(a, b) {
        return false;
    }
    let (a0, a1, b0, b1) = (a.span.start, a.span.end, b.span.start, b.span.end);
    let both_insert_here = a0 == a1 && b0 == b1 && a0 == b0;
    both_insert_here || (a0 < b1 && b0 < a1)
}

/// The same edit, whichever diagnostic carries it.
fn same(a: &Edit, b: &Edit) -> bool {
    a.span.file == b.span.file
        && a.span.start == b.span.start
        && a.span.end == b.span.end
        && a.replacement == b.replacement
}

/// Whether every edit of `change` replaces text `sources` hold where it
/// says.
pub(crate) fn fits(change: &Change, sources: &[SourceFile]) -> bool {
    change.edits.iter().all(|e| {
        sources
            .iter()
            .find(|s| s.name == e.span.file)
            .and_then(|s| s.text.get(e.span.start..e.span.end))
            == Some(e.old.as_str())
    })
}

/// The edits of `changes` in file `name`, each once, in source order: by
/// start, and an insertion before a replacement that starts where it does.
pub(crate) fn edits_in<'a>(name: &str, changes: &[&'a Change]) -> Vec<&'a Edit> {
    let mut edits: Vec<&Edit> = Vec::new();
    for e in changes.iter().flat_map(|c| &c.edits) {
        if e.span.file == name && !edits.iter().any(|f| same(e, f)) {
            edits.push(e);
        }
    }
    edits.sort_by_key(|e| (e.span.start, e.span.end));
    edits
}

/// `text` with `edits`, which conflict nowhere and are in [`edits_in`]'s
/// order, made.
pub(crate) fn apply(text: &str, edits: &[&Edit]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for e in edits {
        out.push_str(&text[at..e.span.start]);
        out.push_str(&e.replacement);
        at = e.span.end;
    }
    out.push_str(&text[at..]);
    out
}

/// `sources` with `changes` made.
pub(crate) fn apply_all(sources: &[SourceFile], changes: &[&Change]) -> Vec<SourceFile> {
    sources
        .iter()
        .map(|s| SourceFile {
            name: s.name.clone(),
            text: apply(&s.text, &edits_in(&s.name, changes)),
        })
        .collect()
}
