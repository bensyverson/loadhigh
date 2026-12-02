//! Code pages: the catalog row from `ldh-diag` (one source, never copied
//! here) plus the failing and fixed programs written under `text/codes/`.

use ldh_diag::Code;

use crate::page::{CodePage, CodeRow, Example};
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
        "D-MIXED-TYPES",
        include_str!("../text/codes/D-MIXED-TYPES.md"),
    ),
    ("D-ARG-ORDER", include_str!("../text/codes/D-ARG-ORDER.md")),
    ("D-ARG-TWICE", include_str!("../text/codes/D-ARG-TWICE.md")),
    (
        "D-ARRAY-RULE-NOT-FILL",
        include_str!("../text/codes/D-ARRAY-RULE-NOT-FILL.md"),
    ),
    (
        "D-LET-NOT-CONSTANT",
        include_str!("../text/codes/D-LET-NOT-CONSTANT.md"),
    ),
    (
        "D-LET-FAULTS",
        include_str!("../text/codes/D-LET-FAULTS.md"),
    ),
    (
        "D-RECORD-SPELLING",
        include_str!("../text/codes/D-RECORD-SPELLING.md"),
    ),
    (
        "D-VAR-IN-CONDITION",
        include_str!("../text/codes/D-VAR-IN-CONDITION.md"),
    ),
    (
        "D-LET-REFUTABLE",
        include_str!("../text/codes/D-LET-REFUTABLE.md"),
    ),
    (
        "D-ELSE-MUST-LEAVE",
        include_str!("../text/codes/D-ELSE-MUST-LEAVE.md"),
    ),
    (
        "D-NEVER-NONE",
        include_str!("../text/codes/D-NEVER-NONE.md"),
    ),
    (
        "D-REF-ACROSS-WAIT",
        include_str!("../text/codes/D-REF-ACROSS-WAIT.md"),
    ),
    (
        "D-UNKNOWN-TARGET",
        include_str!("../text/codes/D-UNKNOWN-TARGET.md"),
    ),
    (
        "D-UNKNOWN-EDITION",
        include_str!("../text/codes/D-UNKNOWN-EDITION.md"),
    ),
    (
        "D-TEXT-OUTSIDE-MAP",
        include_str!("../text/codes/D-TEXT-OUTSIDE-MAP.md"),
    ),
    (
        "D-CHOICE-TOO-WIDE",
        include_str!("../text/codes/D-CHOICE-TOO-WIDE.md"),
    ),
    (
        "D-STATEMENT-IN-ARM",
        include_str!("../text/codes/D-STATEMENT-IN-ARM.md"),
    ),
    (
        "D-BUILTIN-READONLY",
        include_str!("../text/codes/D-BUILTIN-READONLY.md"),
    ),
    (
        "D-CYCLE-ACTOR-TOO-BIG",
        include_str!("../text/codes/D-CYCLE-ACTOR-TOO-BIG.md"),
    ),
    (
        "D-PART-SHIFT",
        include_str!("../text/codes/D-PART-SHIFT.md"),
    ),
    (
        "D-PART-NAME-TAKEN",
        include_str!("../text/codes/D-PART-NAME-TAKEN.md"),
    ),
    (
        "D-COUNT-RANGE",
        include_str!("../text/codes/D-COUNT-RANGE.md"),
    ),
    (
        "D-MEMBER-TWICE",
        include_str!("../text/codes/D-MEMBER-TWICE.md"),
    ),
    (
        "D-VOICE-UNKNOWN",
        include_str!("../text/codes/D-VOICE-UNKNOWN.md"),
    ),
    (
        "D-VOICES-UNDECLARED",
        include_str!("../text/codes/D-VOICES-UNDECLARED.md"),
    ),
    (
        "D-UNION-EQUALITY",
        include_str!("../text/codes/D-UNION-EQUALITY.md"),
    ),
    (
        "D-TEXT-EQUALITY",
        include_str!("../text/codes/D-TEXT-EQUALITY.md"),
    ),
    ("D-TEST-ONLY", include_str!("../text/codes/D-TEST-ONLY.md")),
    (
        "D-TABLE-PAYLOAD-UNION",
        include_str!("../text/codes/D-TABLE-PAYLOAD-UNION.md"),
    ),
    (
        "D-SETTING-TWICE",
        include_str!("../text/codes/D-SETTING-TWICE.md"),
    ),
    (
        "D-TYPE-AS-VALUE",
        include_str!("../text/codes/D-TYPE-AS-VALUE.md"),
    ),
    (
        "W-PARTS-SHARED",
        include_str!("../text/codes/W-PARTS-SHARED.md"),
    ),
    (
        "W-TEXT-WRAPS",
        include_str!("../text/codes/W-TEXT-WRAPS.md"),
    ),
    (
        "W-CHOICE-WIDTH",
        include_str!("../text/codes/W-CHOICE-WIDTH.md"),
    ),
    (
        "W-TASK-COPIES-ARG",
        include_str!("../text/codes/W-TASK-COPIES-ARG.md"),
    ),
    ("D-SRAM-SIZE", include_str!("../text/codes/D-SRAM-SIZE.md")),
    ("D-TITLE", include_str!("../text/codes/D-TITLE.md")),
    (
        "D-ROM-LAYOUT",
        include_str!("../text/codes/D-ROM-LAYOUT.md"),
    ),
    (
        "D-NO-SAVE-RAM",
        include_str!("../text/codes/D-NO-SAVE-RAM.md"),
    ),
    (
        "D-SAVE-NEEDS-SRAM",
        include_str!("../text/codes/D-SAVE-NEEDS-SRAM.md"),
    ),
    (
        "D-EMIT-MISMATCH",
        include_str!("../text/codes/D-EMIT-MISMATCH.md"),
    ),
    (
        "L-SHADOWS-FRAME",
        include_str!("../text/codes/L-SHADOWS-FRAME.md"),
    ),
    (
        "L-SFX-VOICE-OWNED",
        include_str!("../text/codes/L-SFX-VOICE-OWNED.md"),
    ),
    (
        "D-HOLE-FORMAT",
        include_str!("../text/codes/D-HOLE-FORMAT.md"),
    ),
    (
        "D-HOLE-ROW-UNNAMED",
        include_str!("../text/codes/D-HOLE-ROW-UNNAMED.md"),
    ),
    (
        "D-RNG-UNSEEDED",
        include_str!("../text/codes/D-RNG-UNSEEDED.md"),
    ),
    (
        "D-UNKNOWN-FRAME",
        include_str!("../text/codes/D-UNKNOWN-FRAME.md"),
    ),
    (
        "D-RASTER-TARGET",
        include_str!("../text/codes/D-RASTER-TARGET.md"),
    ),
    (
        "D-SHADOWS-BUILTIN",
        include_str!("../text/codes/D-SHADOWS-BUILTIN.md"),
    ),
    (
        "D-LITERAL-RANGE",
        include_str!("../text/codes/D-LITERAL-RANGE.md"),
    ),
    ("D-NO-RESULT", include_str!("../text/codes/D-NO-RESULT.md")),
    (
        "D-TILE-AT-TILESETS",
        include_str!("../text/codes/D-TILE-AT-TILESETS.md"),
    ),
    (
        "D-TEMPLATE-HOLE-NOT-ADDRESSABLE",
        include_str!("../text/codes/D-TEMPLATE-HOLE-NOT-ADDRESSABLE.md"),
    ),
    (
        "D-SCENE-NOT-CURRENT",
        include_str!("../text/codes/D-SCENE-NOT-CURRENT.md"),
    ),
    (
        "D-OPTIONAL-UNCHECKED",
        include_str!("../text/codes/D-OPTIONAL-UNCHECKED.md"),
    ),
    (
        "D-OPTIONAL-RESULT",
        include_str!("../text/codes/D-OPTIONAL-RESULT.md"),
    ),
    (
        "D-TYPE-HOLDS-ITSELF",
        include_str!("../text/codes/D-TYPE-HOLDS-ITSELF.md"),
    ),
    (
        "D-TYPE-TOO-BIG",
        include_str!("../text/codes/D-TYPE-TOO-BIG.md"),
    ),
    (
        "D-INDEX-OF-EMPTY",
        include_str!("../text/codes/D-INDEX-OF-EMPTY.md"),
    ),
    (
        "D-SAVED-REFERENCE",
        include_str!("../text/codes/D-SAVED-REFERENCE.md"),
    ),
    (
        "D-SAVED-TAG-CLASH",
        include_str!("../text/codes/D-SAVED-TAG-CLASH.md"),
    ),
    (
        "D-BLIT-CANVAS-HANDLE",
        include_str!("../text/codes/D-BLIT-CANVAS-HANDLE.md"),
    ),
    (
        "D-STAMP-SPRITE-HANDLE",
        include_str!("../text/codes/D-STAMP-SPRITE-HANDLE.md"),
    ),
    (
        "D-SAVE-SLOTS",
        include_str!("../text/codes/D-SAVE-SLOTS.md"),
    ),
    (
        "D-LEGEND-SPAWN-SINGLE",
        include_str!("../text/codes/D-LEGEND-SPAWN-SINGLE.md"),
    ),
    (
        "D-MAP-NO-TILESET",
        include_str!("../text/codes/D-MAP-NO-TILESET.md"),
    ),
    (
        "D-MAP-ROW-WIDTH",
        include_str!("../text/codes/D-MAP-ROW-WIDTH.md"),
    ),
    (
        "D-MAP-CELL-CHARACTER",
        include_str!("../text/codes/D-MAP-CELL-CHARACTER.md"),
    ),
    (
        "D-DEFAULT-SPAWNS-OWN-KIND",
        include_str!("../text/codes/D-DEFAULT-SPAWNS-OWN-KIND.md"),
    ),
    (
        "D-DEFAULT-NEEDS-TRAIL",
        include_str!("../text/codes/D-DEFAULT-NEEDS-TRAIL.md"),
    ),
    (
        "W-KIND-NEVER-SPAWNED",
        include_str!("../text/codes/W-KIND-NEVER-SPAWNED.md"),
    ),
    (
        "D-UNKNOWN-NAME",
        include_str!("../text/codes/D-UNKNOWN-NAME.md"),
    ),
    (
        "D-TYPE-MISMATCH",
        include_str!("../text/codes/D-TYPE-MISMATCH.md"),
    ),
    (
        "D-MATCH-NOT-EXHAUSTIVE",
        include_str!("../text/codes/D-MATCH-NOT-EXHAUSTIVE.md"),
    ),
    (
        "D-LOOP-WITHOUT-WAIT",
        include_str!("../text/codes/D-LOOP-WITHOUT-WAIT.md"),
    ),
    (
        "D-PROC-WAITS",
        include_str!("../text/codes/D-PROC-WAITS.md"),
    ),
    (
        "D-TASK-WITHOUT-AWAIT",
        include_str!("../text/codes/D-TASK-WITHOUT-AWAIT.md"),
    ),
    (
        "D-PROC-IN-EXPRESSION",
        include_str!("../text/codes/D-PROC-IN-EXPRESSION.md"),
    ),
    ("D-FN-IMPURE", include_str!("../text/codes/D-FN-IMPURE.md")),
    (
        "D-LET-REASSIGNED",
        include_str!("../text/codes/D-LET-REASSIGNED.md"),
    ),
    (
        "D-SINGLE-KIND-UNGUARDED",
        include_str!("../text/codes/D-SINGLE-KIND-UNGUARDED.md"),
    ),
    (
        "D-NOT-SINGLE-KIND",
        include_str!("../text/codes/D-NOT-SINGLE-KIND.md"),
    ),
    (
        "D-INOUT-UNMARKED",
        include_str!("../text/codes/D-INOUT-UNMARKED.md"),
    ),
    (
        "D-PARAM-READONLY",
        include_str!("../text/codes/D-PARAM-READONLY.md"),
    ),
    (
        "D-ANNOTATION-NEEDED",
        include_str!("../text/codes/D-ANNOTATION-NEEDED.md"),
    ),
    (
        "D-PATTERN-MISSING-PAYLOAD",
        include_str!("../text/codes/D-PATTERN-MISSING-PAYLOAD.md"),
    ),
    (
        "D-UNWRAP-NOT-LOCAL",
        include_str!("../text/codes/D-UNWRAP-NOT-LOCAL.md"),
    ),
    ("D-ARG-COUNT", include_str!("../text/codes/D-ARG-COUNT.md")),
    (
        "D-EXCLUSIVITY",
        include_str!("../text/codes/D-EXCLUSIVITY.md"),
    ),
    ("D-RECURSION", include_str!("../text/codes/D-RECURSION.md")),
    (
        "D-WRITES-EXCEED-BUDGET",
        include_str!("../text/codes/D-WRITES-EXCEED-BUDGET.md"),
    ),
];

/// The page of `code`.
pub(crate) fn page(code: Code) -> CodePage {
    let examples = EXAMPLES
        .iter()
        .find(|(name, _)| *name == code.name())
        .map(|&(name, source)| examples(name, source))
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

/// The blocks of the code text `source`, which `name` names in a panic.
/// A code page renders only the catalog row and the blocks, so a text with
/// anything else would lose it silently: it is refused.
fn examples(name: &str, source: &'static str) -> Vec<Example> {
    let p = text::parse(name, source);
    let extra = p.title.is_some()
        || !p.body.is_empty()
        || !p.codes.is_empty()
        || !p.see_also.is_empty()
        || p.run.is_some()
        || !p.words.is_empty();
    assert!(!extra, "{name}: a code text holds only blocks");
    p.examples
}

/// The code a word names, read without case (`d-wait-zero` is
/// `D-WAIT-ZERO`), or `None` when the word is not shaped like a code.
pub(crate) fn code_word(word: &str) -> Option<String> {
    let b = word.as_bytes();
    let shaped =
        b.len() > 2 && matches!(b[0], b'D' | b'W' | b'L' | b'd' | b'w' | b'l') && b[1] == b'-';
    shaped.then(|| word.to_ascii_uppercase())
}

/// The rows of `ldh help codes`, in the catalog's order.
pub(crate) fn rows() -> Vec<CodeRow> {
    Code::ALL
        .iter()
        .map(|&code| CodeRow {
            code,
            severity: code.severity(),
            message: code.message_template(),
        })
        .collect()
}

/// Every code's name, in the catalog's order.
pub(crate) fn names() -> Vec<&'static str> {
    Code::ALL.iter().map(|c| c.name()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_text_gives_its_blocks() {
        let ex = examples("D-X", "```ldh failing\na\n```\n\n```ldh fixed\nb\n```\n");
        assert_eq!(ex.len(), 2);
    }

    #[test]
    #[should_panic(expected = "only blocks")]
    fn a_code_text_with_prose_is_refused() {
        examples("D-X", "Why it fails.\n\n```ldh failing\na\n```\n");
    }

    #[test]
    #[should_panic(expected = "only blocks")]
    fn a_code_text_with_a_label_is_refused() {
        examples("D-X", "```ldh failing\na\n```\nSee also: types\n");
    }
}
