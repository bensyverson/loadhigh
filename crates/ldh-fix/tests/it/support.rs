//! Games in memory, and `ldh fix` run on them.

use ldh_check::SourceFile;
use ldh_fix::{FixOptions, FixReport};

/// One source called `name`, holding `text`.
pub fn file(name: &str, text: &str) -> SourceFile {
    SourceFile {
        name: name.to_owned(),
        text: text.to_owned(),
    }
}

/// The fixes of the one-file game `a.ldh`, with `options`.
pub fn fix_one(text: &str, options: &FixOptions) -> FixReport {
    ldh_fix::fix(&[file("a.ldh", text)], options).expect("the target settles")
}

/// The text of the report's file `name` after the fixes.
pub fn after<'a>(report: &'a FixReport, name: &str) -> &'a str {
    &report
        .files
        .iter()
        .find(|f| f.name == name)
        .expect("a file of the game")
        .after
}

/// The `--all` options.
pub fn all() -> FixOptions {
    FixOptions {
        all: true,
        ..FixOptions::default()
    }
}
