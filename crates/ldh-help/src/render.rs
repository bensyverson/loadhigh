//! Text rendering: the same bytes in a pipe and a terminal, no color.

use std::fmt::Write;

use crate::error::{HelpError, Layer};
use crate::error_code::ErrorCode;
use crate::page::{
    CodePage, Doc, Example, ExitCodeRow, FixKind, Page, Role, Row, StdKind, StdMember,
    StdModulePage,
};
use crate::verb::{Verb, VerbPage};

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
                    "\nAlso: ldh help recipes, ldh help codes, ldh help std, ldh help <CODE> (as ldh help D-LOOP-UNBOUNDED)\n",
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
            Page::Codes { codes } => {
                out.push_str("ldh help <CODE> shows one code's page:\n\n");
                let width = codes.iter().map(|r| r.code.name().len()).max().unwrap_or(0);
                let sev = codes
                    .iter()
                    .map(|r| r.severity.word().len())
                    .max()
                    .unwrap_or(0);
                for row in codes {
                    let (code, severity) = (row.code.name(), row.severity.word());
                    let _ = writeln!(out, "  {code:width$}  {severity:sev$}  {}", row.message);
                }
            }
            Page::Verb(page) => verb_page(&mut out, page),
            Page::Std { modules } => {
                out.push_str("ldh help std <module> shows one module's members:\n\n");
                rows(&mut out, modules);
            }
            Page::StdModule(page) => std_module_page(&mut out, page),
            Page::ExitCodes { rows } => {
                out.push_str(
                    "Exit codes, one table for every verb; errors print to stderr as\n\
                     `ldh: CODE: message` and `remedy: next command`, and with --json also as\n\
                     {\"ok\":false,\"error\":{code,exit,message,remedy}} on stdout.\n\n",
                );
                for row in rows {
                    exit_row(&mut out, row);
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
        let _ = writeln!(out, "Run: {run}{}", not_built_note(run));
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

/// A module's page: summary, how to reach it, prose, the example, then the
/// members grouped by kind, each a signature and its doc line beneath.
fn std_module_page(out: &mut String, page: &StdModulePage) {
    let name = page.path.strip_prefix("std.").unwrap_or(page.path);
    let _ = writeln!(out, "ldh help std {name}: {}", page.summary);
    let _ = writeln!(out, "\n  use {}", page.path);
    if !page.body.is_empty() {
        let _ = writeln!(out, "\n{}", page.body);
    }
    out.push('\n');
    source(out, &page.example);
    for kind in STD_KINDS {
        let members: Vec<&StdMember> = page.members.iter().filter(|m| m.kind == kind).collect();
        if members.is_empty() {
            continue;
        }
        let _ = writeln!(out, "\n{}:", std_heading(kind));
        for m in members {
            wrap(out, "  ", "      ", &m.signature);
            if let Some(doc) = &m.doc {
                wrap(out, "    ", "    ", doc);
            }
        }
    }
}

/// The order a page lists the kinds in.
const STD_KINDS: [StdKind; 7] = [
    StdKind::Type,
    StdKind::Const,
    StdKind::Var,
    StdKind::Fn,
    StdKind::Proc,
    StdKind::Task,
    StdKind::Other,
];

const fn std_heading(kind: StdKind) -> &'static str {
    match kind {
        StdKind::Type => "Types",
        StdKind::Const => "Constants",
        StdKind::Var => "Variables",
        StdKind::Fn => "Fns",
        StdKind::Proc => "Procs",
        StdKind::Task => "Tasks",
        StdKind::Other => "Other",
    }
}

/// `text` wrapped at [`WIDTH`] on spaces, the first line led by `first`,
/// the rest by `rest`. A word too long to fit stands alone.
fn wrap(out: &mut String, first: &str, rest: &str, text: &str) {
    let mut line = first.to_owned();
    let mut blank = true;
    for word in text.split(' ') {
        if !blank && line.len() + 1 + word.len() > WIDTH {
            out.push_str(&line);
            out.push('\n');
            line = rest.to_owned();
            blank = true;
        }
        if !blank {
            line.push(' ');
        }
        line.push_str(word);
        blank = false;
    }
    out.push_str(&line);
    out.push('\n');
}

/// gbcli's verb page: a title line, then labeled sections.
fn verb_page(out: &mut String, page: &VerbPage) {
    let _ = writeln!(out, "ldh {}: {}", page.verb, page.summary);
    let _ = writeln!(out, "\nUSAGE\n  {}", page.usage);
    let _ = writeln!(out, "\n{}", page.body);
    let _ = writeln!(out, "\nCLASS\n  {}: {}", page.class.word(), page.needs);
    if !page.flags.is_empty() {
        out.push_str("\nFLAGS\n");
        let width = page.flags.iter().map(|f| f.name.len()).max().unwrap_or(0);
        for flag in &page.flags {
            let _ = writeln!(out, "  {:width$}  {}", flag.name, flag.help);
        }
    }
    out.push_str("\nEXIT\n");
    for row in &page.exits {
        exit_row(out, row);
    }
    let _ = writeln!(
        out,
        "\nEXAMPLE\n  {}\n    {}",
        page.example.command, page.example.shows
    );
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

/// What every help layer's not-built remedy offers instead.
const FOR_NOW: &str = "`ldh help` lists the topics; `ldh help recipes` the recipes";

impl HelpError {
    /// The CLI error code: every help error is a usage error.
    pub const fn code(&self) -> ErrorCode {
        match self {
            HelpError::NotBuilt { .. } => ErrorCode::NotBuilt,
            _ => ErrorCode::BadRequest,
        }
    }

    /// What happened, on one line.
    pub fn message(&self) -> String {
        match self {
            HelpError::UnknownTopic { word, .. } => format!("no help topic `{}`", shown(word)),
            HelpError::UnknownRecipeWord { word, .. } => {
                format!("no recipe matches `{}`", shown(word))
            }
            HelpError::UnknownCode { word, .. } => format!("no code `{word}`"),
            HelpError::UnknownStdModule { word, .. } => {
                format!("no std module `{}`", shown(word))
            }
            HelpError::NotBuilt { layer } => match layer {
                Layer::Schema => "ldh help schema is not built yet: the schemas come with the \
                                  verbs that print them"
                    .into(),
                Layer::Verb { verb } => {
                    format!("ldh {verb} is not built yet, so neither is its page")
                }
            },
            HelpError::ExtraWords { extra, .. } => {
                let extra: Vec<&str> = extra.iter().map(|w| shown(w)).collect();
                format!("too many words: `{}`", extra.join(" "))
            }
        }
    }

    /// The next command, on one line: the nearest names first, then the
    /// full list, as gbcli's remedies give them.
    pub fn remedy(&self) -> String {
        match self {
            HelpError::UnknownTopic { near, topics, .. } => format!(
                "{}topics: {}; also `ldh help recipes`, `ldh help codes`, `ldh help std`, `ldh help CODE`",
                did_you_mean(near, "ldh help "),
                topics.join(", ")
            ),
            HelpError::UnknownRecipeWord { near, goals, .. } => {
                let near: Vec<&str> = near.iter().map(String::as_str).collect();
                let names: Vec<&str> = goals.iter().map(|g| g.name).collect();
                format!(
                    "{}recipes: {}; `ldh help recipes` lists their goals",
                    did_you_mean(&near, "ldh help recipes "),
                    names.join(", ")
                )
            }
            HelpError::UnknownStdModule { near, modules, .. } => format!(
                "{}modules: {}; `ldh help std` lists them",
                did_you_mean(near, "ldh help std "),
                modules.join(", ")
            ),
            // The catalog grows with every round, so the remedy names the
            // page that lists it rather than printing it.
            HelpError::UnknownCode { near, .. } => format!(
                "{}codes start D- (errors), W- (warnings) or L- (lints); `ldh help codes` \
                 lists them all",
                did_you_mean(near, "ldh help ")
            ),
            HelpError::NotBuilt {
                layer: Layer::Verb { .. },
            } => format!("built verbs: {}; {FOR_NOW}", Verb::built().join(", ")),
            HelpError::NotBuilt { .. } => FOR_NOW.into(),
            HelpError::ExtraWords { usage, .. } => format!("usage: {usage}"),
        }
    }

    /// The error as `ldh` prints it: `ldh: CODE: message`, then `remedy:`.
    pub fn text(&self) -> String {
        format!(
            "ldh: {}: {}\nremedy: {}\n",
            self.code().name(),
            self.message(),
            self.remedy()
        )
    }
}

/// A word as an error echoes it: an empty one as `""`, so it stays visible.
fn shown(word: &str) -> &str {
    if word.is_empty() { "\"\"" } else { word }
}

/// `did you mean `a` or `b`? ` when there are near names, else nothing.
fn did_you_mean(near: &[&str], prefix: &str) -> String {
    if near.is_empty() {
        return String::new();
    }
    let quoted: Vec<String> = near.iter().map(|n| format!("`{prefix}{n}`")).collect();
    format!("did you mean {}? ", quoted.join(" or "))
}

/// `first` then `text` word-wrapped at [`WIDTH`], continuation lines
/// indented by `indent` spaces: an exit row of a page.
fn wrapped_row(out: &mut String, first: &str, text: &str, indent: usize) {
    let mut line = first.to_owned();
    let mut fresh = true;
    for word in text.split_whitespace() {
        if !fresh && line.chars().count() + 1 + word.chars().count() > WIDTH {
            let _ = writeln!(out, "{line}");
            line = " ".repeat(indent);
            fresh = true;
        }
        if !fresh {
            line.push(' ');
        }
        line.push_str(word);
        fresh = false;
    }
    let _ = writeln!(out, "{line}");
}

/// One exit row: the code, its meaning, and the CLI error codes it has.
fn exit_row(out: &mut String, row: &ExitCodeRow) {
    let mut text = row.meaning.to_owned();
    if !row.errors.is_empty() {
        text.push(':');
        for e in &row.errors {
            text.push(' ');
            text.push_str(e.code);
            if let Some(gloss) = e.gloss {
                text.push_str(&format!(" ({gloss})"));
            }
        }
    }
    wrapped_row(out, &format!("  {}  ", row.code), &text, 5);
}

/// The end of a recipe's `Run:` line when its verb, or a flag it passes, is
/// not built yet, so the command is not mistaken for one that works today;
/// on the same line, to keep the recipe within its line budget.
fn not_built_note(run: &str) -> String {
    let words: Vec<&str> = run.split_whitespace().collect();
    let Some(verb) = words.get(1).and_then(|w| Verb::from_name(w)) else {
        return String::new();
    };
    if !verb.is_built() {
        return format!(
            "  (ldh {} is not built yet; ldh check checks the code for now)",
            verb.name()
        );
    }
    let spaced = format!(" {} ", words.join(" "));
    match verb
        .flags_not_built()
        .iter()
        .find(|f| spaced.contains(&format!(" {f} ")))
    {
        Some(flag) => format!(
            "  (ldh {} {flag} is not built yet; ldh {} runs without it)",
            verb.name(),
            verb.name()
        ),
        None => String::new(),
    }
}

/// `label` then `items`, each but the last followed by `sep` trimmed of
/// spaces, wrapped at `width` with continuation lines indented to the
/// label's width: gbcli's primer lists.
pub(crate) fn wrapped_words(
    out: &mut String,
    label: &str,
    items: &[&str],
    sep: &str,
    width: usize,
) {
    let indent = " ".repeat(label.chars().count());
    let mut line = label.to_owned();
    let mut fresh = true;
    for (i, item) in items.iter().enumerate() {
        let piece = if i + 1 < items.len() {
            format!("{item}{}", sep.trim_end())
        } else {
            (*item).to_owned()
        };
        if !fresh && line.chars().count() + 1 + piece.chars().count() > width {
            let _ = writeln!(out, "{line}");
            line = indent.clone();
            fresh = true;
        }
        if !fresh {
            line.push(' ');
        }
        line.push_str(&piece);
        fresh = false;
    }
    let _ = writeln!(out, "{line}");
}
