//! Text rendering: the same bytes in a pipe and a terminal, no color.

use std::fmt::Write;

use crate::error::{HelpError, Layer};
use crate::page::{CodePage, Doc, Example, FixKind, Page, Role, Row};

/// Where a wrapped list breaks.
const WIDTH: usize = 80;

impl Page {
    /// The page as `ldh help` prints it, ending in a newline.
    pub fn text(&self) -> String {
        let mut out = String::new();
        match self {
            Page::Topics { topics } => {
                out.push_str("ldh help <topic> shows one area of the language:\n\n");
                rows(&mut out, topics);
                out.push_str(
                    "\nAlso: ldh help recipes, ldh help <CODE> (as ldh help D-LOOP-UNBOUNDED)\n",
                );
            }
            Page::Topic(doc) => {
                let _ = writeln!(out, "ldh help {}: {}", doc.name, doc.title);
                doc_body(&mut out, doc);
            }
            Page::Recipes { recipes } => {
                out.push_str("ldh help recipes <word> shows the matching recipes in full:\n\n");
                rows(&mut out, recipes);
            }
            Page::RecipeMatches { recipes, .. } => {
                for (i, doc) in recipes.iter().enumerate() {
                    if i > 0 {
                        out.push('\n');
                    }
                    let _ = writeln!(out, "ldh help recipes {}: {}", doc.name, doc.title);
                    doc_body(&mut out, doc);
                }
            }
            Page::Code(page) => code_page(&mut out, page),
            Page::ExitCodes { rows } => {
                out.push_str("ldh exit codes:\n\n");
                for row in rows {
                    let _ = writeln!(out, "  {}  {}", row.code, row.meaning);
                }
            }
        }
        out
    }
}

/// Name and title, one per line, the titles in one column.
fn rows(out: &mut String, rows: &[Row]) {
    let width = rows.iter().map(|r| r.name.len()).max().unwrap_or(0);
    for row in rows {
        let _ = writeln!(out, "  {:width$}  {}", row.name, row.title);
    }
}

fn doc_body(out: &mut String, doc: &Doc) {
    if !doc.body.is_empty() {
        let _ = writeln!(out, "\n{}", doc.body);
    }
    for ex in &doc.examples {
        out.push('\n');
        source(out, ex);
    }
    if !doc.codes.is_empty() || !doc.see_also.is_empty() || doc.run.is_some() {
        out.push('\n');
    }
    if let Some(run) = doc.run {
        let _ = writeln!(out, "Run: {run}");
    }
    if !doc.codes.is_empty() {
        let _ = writeln!(out, "Codes: {}", doc.codes.join(", "));
    }
    if !doc.see_also.is_empty() {
        let cmds: Vec<String> = doc
            .see_also
            .iter()
            .map(|s| format!("ldh help {s}"))
            .collect();
        let _ = writeln!(out, "See also: {}", cmds.join(", "));
    }
}

/// A program indented two spaces, blank lines left empty.
fn source(out: &mut String, ex: &Example) {
    for line in ex.source.lines() {
        if line.is_empty() {
            out.push('\n');
        } else {
            let _ = writeln!(out, "  {line}");
        }
    }
}

fn code_page(out: &mut String, page: &CodePage) {
    let name = page.code.name();
    let severity = page.severity.word();
    let fix = match page.fix {
        FixKind::Always => "ldh fix applies it",
        FixKind::Sometimes => "ldh fix applies it where it can",
        FixKind::Never => "no automatic fix",
    };
    let _ = writeln!(out, "{name}: {severity}; {fix}");
    let _ = writeln!(out, "message: {}", page.message);
    let _ = writeln!(out, "remedy: {}", page.remedy);
    for ex in &page.examples {
        out.push('\n');
        match ex.role {
            Role::Failing {
                line: Some(l),
                col: Some(c),
            } => {
                let _ = writeln!(out, "Fails with {name} at {l}:{c}:");
            }
            Role::Failing { .. } => {
                let _ = writeln!(out, "Fails with {name}:");
            }
            Role::Fixed => out.push_str("Fixed:\n"),
            Role::Clean => {}
        }
        source(out, ex);
    }
}

impl HelpError {
    /// The error as `ldh help` prints it, ending in a newline.
    pub fn text(&self) -> String {
        let mut out = String::new();
        match self {
            HelpError::UnknownTopic { word, near, topics } => {
                let _ = writeln!(
                    out,
                    "unknown help topic `{word}`{}",
                    did_you_mean(near, "ldh help ")
                );
                wrapped(&mut out, "topics: ", topics);
                out.push_str("also: ldh help recipes, ldh help <CODE>\n");
            }
            HelpError::UnknownRecipeWord { word, near, goals } => {
                let near: Vec<&str> = near.iter().map(String::as_str).collect();
                let _ = writeln!(
                    out,
                    "no recipe matches `{word}`{}",
                    did_you_mean(&near, "ldh help recipes ")
                );
                out.push_str("recipes:\n");
                rows(&mut out, goals);
            }
            HelpError::UnknownCode { word, near, .. } => {
                let _ = writeln!(
                    out,
                    "unknown code `{word}`{}",
                    did_you_mean(near, "ldh help ")
                );
                // The catalog grows with every round, so the text names where
                // the list is rather than printing it; --json carries it.
                let _ = writeln!(
                    out,
                    "codes start D- (errors), W- (warnings) or L- (lints);\n\
                     ldh help --json {word} lists them all"
                );
            }
            HelpError::NotBuilt { layer } => not_built(&mut out, layer),
            HelpError::ExtraWords { extra, usage } => {
                let _ = writeln!(out, "too many words: `{}`", extra.join(" "));
                let _ = writeln!(out, "usage: {usage}");
            }
        }
        out
    }
}

fn not_built(out: &mut String, layer: &Layer) {
    match layer {
        Layer::Std => {
            out.push_str("ldh help std is not built yet: it comes with the standard library\n")
        }
        Layer::Schema => out.push_str(
            "ldh help schema is not built yet: the schemas come with the verbs that print them\n",
        ),
        Layer::Verb { verb } => {
            let _ = writeln!(
                out,
                "ldh help {verb} (the same as ldh {verb} --help) is not built yet"
            );
        }
    }
    out.push_str("for now: ldh help lists the topics; ldh help recipes the recipes\n");
}

/// `; did you mean `a` or `b`?` when there are near names, else nothing.
fn did_you_mean(near: &[&str], prefix: &str) -> String {
    if near.is_empty() {
        return String::new();
    }
    let quoted: Vec<String> = near.iter().map(|n| format!("`{prefix}{n}`")).collect();
    format!("; did you mean {}?", quoted.join(" or "))
}

/// `label` then `items` comma-separated, wrapped at [`WIDTH`] with the
/// continuation lines indented two spaces.
fn wrapped(out: &mut String, label: &str, items: &[&str]) {
    let mut line = label.to_owned();
    for (i, item) in items.iter().enumerate() {
        let piece = if i + 1 < items.len() {
            format!("{item},")
        } else {
            (*item).to_owned()
        };
        let fresh = line.len() == label.len() || line == "  ";
        if !fresh && line.len() + 1 + piece.len() > WIDTH {
            let _ = writeln!(out, "{line}");
            line = "  ".to_owned();
        } else if !fresh {
            line.push(' ');
        }
        line.push_str(&piece);
    }
    let _ = writeln!(out, "{line}");
}
