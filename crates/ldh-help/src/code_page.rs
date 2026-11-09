//! Code pages: the catalog row from `ldh-diag` (one source, never copied
//! here) plus the failing and fixed programs written under `text/codes/`.

use ldh_diag::Code;

use crate::page::CodePage;
use crate::text;

/// The codes with written examples, as `(code, text)`. Each text holds an
/// `ldh failing` block, at the position the code is reported when it says
/// one, then an `ldh fixed` block.
const EXAMPLES: &[(&str, &str)] = &[
    (
        "D-TASK-NEVER-WAITS",
        include_str!("../text/codes/D-TASK-NEVER-WAITS.md"),
    ),
    (
        "D-LOOP-UNBOUNDED",
        include_str!("../text/codes/D-LOOP-UNBOUNDED.md"),
    ),
    ("D-NARROWING", include_str!("../text/codes/D-NARROWING.md")),
    (
        "D-REF-ACROSS-WAIT",
        include_str!("../text/codes/D-REF-ACROSS-WAIT.md"),
    ),
];

/// The page of `code`.
pub(crate) fn page(code: Code) -> CodePage {
    let examples = EXAMPLES
        .iter()
        .find(|(name, _)| *name == code.name())
        .map(|&(name, source)| text::parse(name, source).examples)
        .unwrap_or_default();
    CodePage {
        code,
        severity: code.severity(),
        fix: code.fixability().into(),
        message: code.message_template(),
        remedy: code.remedy_template(),
        examples,
    }
}

/// The code a word names, read without case (`d-wait-zero` is
/// `D-WAIT-ZERO`), or `None` when the word is not shaped like a code.
pub(crate) fn code_word(word: &str) -> Option<String> {
    let b = word.as_bytes();
    let shaped =
        b.len() > 2 && matches!(b[0], b'D' | b'W' | b'L' | b'd' | b'w' | b'l') && b[1] == b'-';
    shaped.then(|| word.to_ascii_uppercase())
}

/// Every code's name, in the catalog's order.
pub(crate) fn names() -> Vec<&'static str> {
    Code::ALL.iter().map(|c| c.name()).collect()
}
