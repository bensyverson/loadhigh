//! The typed results of `ldh help`: what `--json` prints and what
//! [`crate::render`] turns into text.

use ldh_diag::{Code, Fixability, Severity};
use serde::Serialize;

use crate::verb::VerbPage;

/// One answer of `ldh help`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Page {
    /// `ldh help`: the topics, one row each.
    Topics { topics: Vec<Row> },
    /// `ldh help <topic>`.
    Topic(Doc),
    /// `ldh help recipes`: the goals, one row each.
    Recipes { recipes: Vec<Row> },
    /// `ldh help recipes <word>`: every recipe the word matches, in full.
    RecipeMatches { word: String, recipes: Vec<Doc> },
    /// `ldh help <CODE>`.
    Code(CodePage),
    /// `ldh help exit-codes`: the house table.
    ExitCodes { rows: Vec<ExitCodeRow> },
    /// `ldh help codes`: every code in the catalog, one row each.
    Codes { codes: Vec<CodeRow> },
    /// `ldh help <verb>`, the same as `ldh <verb> --help`.
    Verb(VerbPage),
    /// `ldh help std`: every embedded std module, one row each.
    Std { modules: Vec<Row> },
    /// `ldh help std <module>`.
    StdModule(StdModulePage),
}

/// `ldh help std <module>`: one embedded module's members, read from its
/// source, with a written summary and a checked example.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StdModulePage {
    /// The dotted path a `use` names, as `std.platformer`.
    pub path: &'static str,
    /// What the module is for, on one line.
    pub summary: &'static str,
    /// Prose after the summary: how a game uses the module.
    pub body: String,
    pub members: Vec<StdMember>,
    pub example: Example,
}

/// One declaration of a std module.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StdMember {
    pub kind: StdKind,
    pub name: String,
    /// The declaration up to its body, comments dropped, on one line.
    pub signature: String,
    /// The comment on the declaration: trailing on its first line, else the
    /// first sentence of the comment lines directly above it.
    pub doc: Option<String>,
}

/// What a std declaration is, in the order a page groups them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum StdKind {
    Type,
    Const,
    Var,
    Fn,
    Proc,
    Task,
    Other,
}

/// One line of `ldh help codes`: a code, its severity and its message
/// template, the columns a reader picks a code page by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct CodeRow {
    pub code: Code,
    pub severity: Severity,
    pub message: &'static str,
}

/// One line of a list: the name to type after `ldh help` and what it holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Row {
    pub name: &'static str,
    pub title: &'static str,
}

/// A topic or a recipe, read from its embedded text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Doc {
    pub name: &'static str,
    pub title: &'static str,
    /// The prose, paragraphs separated by a blank line.
    pub body: String,
    pub examples: Vec<Example>,
    /// The diagnostic codes the text cites.
    pub codes: Vec<&'static str>,
    /// Topics or recipes to read next.
    pub see_also: Vec<&'static str>,
    /// A recipe's command that shows it working.
    pub run: Option<&'static str>,
}

/// One code block of a help text: a program in the language.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Example {
    pub role: Role,
    pub source: &'static str,
}

/// What a code block must do when checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "role", rename_all = "kebab-case")]
pub enum Role {
    /// Checks with no errors.
    Clean,
    /// A code page's failing program: it gets exactly the page's code, at
    /// `line:col` when the page states them.
    Failing { line: Option<u32>, col: Option<u32> },
    /// A code page's fixed program: it checks with no errors.
    Fixed,
}

/// `ldh help <CODE>`: one diagnostic, from `ldh-diag`'s catalog, with the
/// failing and fixed programs where one is written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CodePage {
    pub code: Code,
    pub severity: Severity,
    pub fix: FixKind,
    /// The catalog's message template, `{name}` holes unfilled.
    pub message: &'static str,
    /// The catalog's remedy template.
    pub remedy: &'static str,
    pub examples: Vec<Example>,
}

/// Whether `ldh fix` applies a code's fix: [`Fixability`] as `--json` names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum FixKind {
    Always,
    Sometimes,
    Never,
}

impl From<Fixability> for FixKind {
    fn from(f: Fixability) -> Self {
        match f {
            Fixability::Always => FixKind::Always,
            Fixability::Sometimes => FixKind::Sometimes,
            Fixability::Never => FixKind::Never,
        }
    }
}

/// One row of the house exit-code table: on `ldh help exit-codes`, with the
/// CLI error codes that end with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExitCodeRow {
    pub code: u8,
    pub meaning: &'static str,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub errors: Vec<ErrorCodeRow>,
}

/// A CLI error code under its exit, and what it covers when the name alone
/// does not say.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ErrorCodeRow {
    pub code: &'static str,
    pub gloss: Option<&'static str>,
}
