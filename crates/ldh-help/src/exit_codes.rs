//! `ldh help exit-codes`: the house exit-code table, verbatim (07 ▸ Verbs ▸
//! Exit codes).

use crate::page::ExitCodeRow;

/// The table. When the executable gains its typed exit code (leaf 7v99iF),
/// this page should render from that type rather than restate it.
pub(crate) const ROWS: &[ExitCodeRow] = &[
    ExitCodeRow {
        code: 0,
        meaning: "success",
    },
    ExitCodeRow {
        code: 1,
        meaning: "clean negative",
    },
    ExitCodeRow {
        code: 2,
        meaning: "usage",
    },
    ExitCodeRow {
        code: 3,
        meaning: "conflict or budget",
    },
    ExitCodeRow {
        code: 4,
        meaning: "target unreadable or unbuildable",
    },
    ExitCodeRow {
        code: 5,
        meaning: "environment",
    },
];
