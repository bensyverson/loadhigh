//! A name a rename suggestion invents (rulings ▸ Hundred-twenty-first
//! round 3: a rename that keeps meaning but invents a name is a
//! suggestion), and where a written word is a name that a rename reaches.

/// Whether `word` stands in `src` as a whole word: not inside a longer
/// name, wherever it stands (a comment or a string counts, so a name
/// picked from what this says is free is free everywhere).
pub(crate) fn has_word(src: &str, word: &str) -> bool {
    let is_name = |c: char| c.is_ascii_alphanumeric() || c == '_';
    src.match_indices(word).any(|(i, _)| {
        !src[..i].chars().next_back().is_some_and(is_name)
            && !src[i + word.len()..].chars().next().is_some_and(is_name)
    })
}

/// `base` followed by the first number from 2 that makes a word no file
/// of `srcs` holds: `cpu2`, else `cpu3`.
pub(crate) fn numbered<'s>(srcs: impl Iterator<Item = &'s str> + Clone, base: &str) -> String {
    (2..)
        .map(|n| format!("{base}{n}"))
        .find(|w| !srcs.clone().any(|s| has_word(s, w)))
        .expect("some number is free")
}

/// How the word at `start..end` of `src` stands, read from the text
/// around it: a member (`.word`), a label (`word:`), or a name read or
/// written.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Stands {
    /// After `.` or `?.`: another value's member, never the name.
    Member,
    /// Before a single `:`: an argument's or a field's label.
    Label,
    /// Assigned (`word = …`, `word += …`) or lent (`&word`).
    Written,
    /// Any other use: the name read.
    Read,
}

/// How the word at `start..end` of `src` stands.
pub(crate) fn stands(src: &str, start: usize, end: usize) -> Stands {
    let before = src[..start].trim_end();
    let after = src[end..].trim_start();
    // `0..word` and `0..=word` end a range, not a member.
    if before.ends_with('.') && !before.ends_with("..") {
        return Stands::Member;
    }
    if after.starts_with(':') && !after.starts_with("::") {
        return Stands::Label;
    }
    if assigns(after) || before.ends_with('&') {
        Stands::Written
    } else {
        Stands::Read
    }
}

/// Whether `after`, the source following a place with its blanks trimmed,
/// begins an assignment to it.
fn assigns(after: &str) -> bool {
    let ops = [
        "=", "+=", "-=", "*=", "/=", "%=", "|=", "&=", "^=", "+|=", "-|=",
    ];
    ops.iter()
        .any(|op| after.strip_prefix(op).is_some_and(|r| !r.starts_with('=')))
}

/// Whether the member word at `start..end` is `self.NAME` written or lent
/// (`self.target = none`, `&self.target`): a write of the field a bare
/// `NAME` reads in an actor.
pub(crate) fn self_written(src: &str, start: usize, end: usize) -> bool {
    let Some(head) = src[..start].trim_end().strip_suffix('.') else {
        return false;
    };
    let head = head.trim_end();
    let Some(before_self) = head.strip_suffix("self") else {
        return false;
    };
    if before_self.ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '.') {
        return false;
    }
    assigns(src[end..].trim_start()) || before_self.trim_end().ends_with('&')
}
