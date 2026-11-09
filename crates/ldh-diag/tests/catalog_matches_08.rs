//! Holds the code catalog to design part 08 in both directions: every code
//! 08 lists is a variant, every variant is a code 08 lists, and each agrees
//! with 08's row on fixability, message and remedy (08 ▸ Style guide 4: a
//! test enumerates the catalog, and each example message renders
//! byte-for-byte).
//!
//! 08 lists codes in three places: the first cell of each row in the
//! diagnostics table and the lint table, and the `**Warnings**` paragraph,
//! which names warnings that have no row yet. Codes 08 mentions elsewhere
//! (withdrawn or backlog ones, such as D-DOUBLE-WITH-WINDOW) are not codes.

use std::collections::BTreeSet;
use std::fs;

use ldh_diag::{Code, Fixability, Severity, fill};

/// One code as design part 08 writes it.
#[derive(Debug)]
struct Row {
    name: String,
    line: usize,
    /// 08 marks it `fixable`, in any column.
    fixable: bool,
    /// The mark is `fixable` when …, a per-site condition.
    conditional: bool,
    /// The example message: the first code span of the message cell (or the
    /// lint table's "finds" cell), or the span after the name in the
    /// warnings paragraph.
    message: Option<String>,
    /// The first code span of the remedy cell (the diagnostics table only).
    remedy: Option<String>,
    /// From the diagnostics table, which gives every row a message and a
    /// remedy.
    full_row: bool,
}

fn design_08() -> String {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../project/design/08-diagnostics.md"
    );
    fs::read_to_string(path).expect("project/design/08-diagnostics.md is readable")
}

/// The cells of a Markdown table row, split on `|` outside code spans.
fn cells(line: &str) -> Vec<String> {
    let inner = line.trim().trim_start_matches('|').trim_end_matches('|');
    let mut cells = vec![String::new()];
    let mut in_code = false;
    for c in inner.chars() {
        match c {
            '`' => {
                in_code = !in_code;
                cells.last_mut().unwrap().push(c);
            }
            '|' if !in_code => cells.push(String::new()),
            _ => cells.last_mut().unwrap().push(c),
        }
    }
    cells.into_iter().map(|c| c.trim().to_string()).collect()
}

/// The text of the first code span in `text`.
fn first_span(text: &str) -> Option<String> {
    let open = text.find('`')?;
    let rest = &text[open + 1..];
    let close = rest.find('`')?;
    Some(rest[..close].to_string())
}

fn is_code_name(word: &str) -> bool {
    let mut chars = word.chars();
    matches!(chars.next(), Some('D' | 'W' | 'L'))
        && chars.next() == Some('-')
        && word.len() > 2
        && word[2..]
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-')
}

fn table_row(line_no: usize, line: &str) -> Option<Row> {
    let cells = cells(line);
    let name = cells.first()?.split_whitespace().next()?.to_string();
    if !is_code_name(&name) {
        return None;
    }
    let lint = name.starts_with("L-");
    let mark = &cells[0];
    let rest = cells[1..].join(" | ");
    Some(Row {
        line: line_no,
        fixable: mark.contains("`fixable`") || rest.contains("(fixable"),
        conditional: mark.contains("`fixable` when"),
        message: cells.get(1).and_then(|c| first_span(c)),
        remedy: if lint {
            None
        } else {
            cells.get(2).and_then(|c| first_span(c))
        },
        full_row: !lint,
        name,
    })
}

/// The codes the `**Warnings**` paragraph names.
fn warnings_paragraph(line_no: usize, line: &str) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut at = 0;
    while let Some(found) = line[at..].find("W-") {
        let start = at + found;
        let end = line[start..]
            .find(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-'))
            .map_or(line.len(), |n| start + n);
        let name = line[start..end].trim_end_matches('-');
        at = end.max(start + 2);
        if !is_code_name(name) {
            continue;
        }
        let after = &line[end..];
        let (fixable, after) = match after.strip_prefix(" `fixable`") {
            Some(rest) => (true, rest),
            None => (false, after),
        };
        let message = after.strip_prefix(" (`").and_then(|_| first_span(after));
        rows.push(Row {
            name: name.to_string(),
            line: line_no,
            fixable,
            conditional: false,
            message,
            remedy: None,
            full_row: false,
        });
    }
    rows
}

fn rows_of_08() -> Vec<Row> {
    let text = design_08();
    let mut rows = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if line.starts_with('|') {
            rows.extend(table_row(i + 1, line));
        } else if line.starts_with("**Warnings**") {
            rows.extend(warnings_paragraph(i + 1, line));
        }
    }
    assert!(
        rows.len() > 100,
        "found only {} codes in 08; is the parser lost?",
        rows.len()
    );
    rows
}

#[test]
fn every_code_in_08_is_in_the_enum() {
    let missing: Vec<String> = rows_of_08()
        .iter()
        .filter(|r| Code::from_name(&r.name).is_none())
        .map(|r| format!("{} (08 line {})", r.name, r.line))
        .collect();
    assert!(
        missing.is_empty(),
        "codes in 08 with no Code variant: {missing:#?}"
    );
}

#[test]
fn every_enum_code_has_a_row_in_08() {
    let in_08: BTreeSet<String> = rows_of_08().into_iter().map(|r| r.name).collect();
    let orphans: Vec<&str> = Code::ALL
        .iter()
        .map(|c| c.name())
        .filter(|n| !in_08.contains(*n))
        .collect();
    assert!(
        orphans.is_empty(),
        "Code variants with no row in 08: {orphans:?}"
    );
}

#[test]
fn design_08_lists_each_code_once() {
    let mut seen = BTreeSet::new();
    let twice: Vec<String> = rows_of_08()
        .into_iter()
        .filter(|r| !seen.insert(r.name.clone()))
        .map(|r| format!("{} (08 line {})", r.name, r.line))
        .collect();
    assert!(twice.is_empty(), "codes 08 lists twice: {twice:?}");
}

#[test]
fn every_variant_names_one_code() {
    let names: BTreeSet<&str> = Code::ALL.iter().map(|c| c.name()).collect();
    assert_eq!(names.len(), Code::ALL.len(), "two variants share a name");
    for &code in Code::ALL {
        assert_eq!(Code::from_name(code.name()), Some(code));
    }
}

#[test]
fn each_code_has_the_severity_of_its_prefix() {
    for &code in Code::ALL {
        let expected = match &code.name()[..2] {
            "D-" => Severity::Error,
            "W-" => Severity::Warning,
            "L-" => Severity::Lint,
            other => panic!("{} has prefix {other:?}, not D-, W- or L-", code.name()),
        };
        assert_eq!(code.severity(), expected, "{}", code.name());
    }
}

#[test]
fn fixability_matches_08() {
    for row in rows_of_08() {
        let Some(code) = Code::from_name(&row.name) else {
            continue;
        };
        let expected = match (row.fixable, row.conditional) {
            (true, true) => Fixability::Sometimes,
            (true, false) => Fixability::Always,
            (false, _) => Fixability::Never,
        };
        assert_eq!(
            code.fixability(),
            expected,
            "{} (08 line {})",
            row.name,
            row.line
        );
    }
}

#[test]
fn templates_render_08_examples_byte_for_byte() {
    for row in rows_of_08() {
        let Some(code) = Code::from_name(&row.name) else {
            continue;
        };
        let at = format!("{} (08 line {})", row.name, row.line);
        let args = code.example_args();
        let rendered = |template: Option<&str>| {
            template.map(|t| fill(t, args).unwrap_or_else(|e| panic!("{at}: unfilled hole {e:?}")))
        };
        let message = rendered(code.message_template());
        let remedy = rendered(code.remedy_template());
        if row.full_row {
            assert!(
                row.message.is_some() && row.remedy.is_some(),
                "{at}: 08's row lacks a code span"
            );
            assert_eq!(message, row.message, "{at}: message");
            assert_eq!(remedy, row.remedy, "{at}: remedy");
        } else {
            // A lint's "finds" cell or a bare warning may describe rather than
            // word a message; only a template the enum gives is held to it.
            if message.is_some() || row.name.starts_with("W-") {
                assert_eq!(message, row.message, "{at}: message");
            }
            assert_eq!(remedy, None, "{at}: 08 gives no remedy");
        }
    }
}

#[test]
fn every_example_argument_fills_a_hole() {
    for &code in Code::ALL {
        let templates = [code.message_template(), code.remedy_template()];
        for (key, _) in code.example_args() {
            let hole = format!("{{{key}}}");
            assert!(
                templates.iter().flatten().any(|t| t.contains(&hole)),
                "{}: example argument {key} fills no hole",
                code.name()
            );
        }
    }
}
