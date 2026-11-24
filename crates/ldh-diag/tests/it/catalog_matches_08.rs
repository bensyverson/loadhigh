//! Holds the code catalog to design part 08 in both directions: every code
//! 08 lists is a variant, every variant is a code 08 lists, and each agrees
//! with 08's row on fixability, message and remedy (08 ▸ Style guide 4: a
//! test enumerates the catalog, and each example message renders
//! byte-for-byte).
//!
//! 08 lists codes in three tables, diagnostics, warnings and lints, as the
//! first cell of each row, and every row gives a message and a remedy as its
//! second and third cells. Codes 08 mentions elsewhere (withdrawn or backlog
//! ones, such as D-DOUBLE-WITH-WINDOW) are not codes.

use std::collections::BTreeSet;
use std::fs;

use ldh_diag::{Code, Diagnostic, Fixability, Severity, Span};

/// One code as design part 08 writes it.
#[derive(Debug)]
struct Row {
    name: String,
    line: usize,
    /// 08 marks it `fixable` in the code column.
    fixable: bool,
    /// The mark is `fixable` when …, a per-site condition.
    conditional: bool,
    /// Another column says `(fixable`, which 08 ▸ Style guide 5 forbids:
    /// the mark has one place.
    marked_elsewhere: bool,
    /// The example message: the first code span of the message cell.
    message: Option<String>,
    /// The first code span of the remedy cell.
    remedy: Option<String>,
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
    let mark = &cells[0];
    Some(Row {
        line: line_no,
        fixable: mark.contains("`fixable`"),
        conditional: mark.contains("`fixable` when"),
        marked_elsewhere: cells[1..].iter().any(|c| c.contains("(fixable")),
        message: cells.get(1).and_then(|c| first_span(c)),
        remedy: cells.get(2).and_then(|c| first_span(c)),
        name,
    })
}

fn rows_of_08() -> Vec<Row> {
    let text = design_08();
    let rows: Vec<Row> = text
        .lines()
        .enumerate()
        .filter(|(_, line)| line.starts_with('|'))
        .filter_map(|(i, line)| table_row(i + 1, line))
        .collect();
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
fn fixable_is_marked_only_in_the_code_column() {
    let elsewhere: Vec<String> = rows_of_08()
        .into_iter()
        .filter(|r| r.marked_elsewhere)
        .map(|r| format!("{} (08 line {})", r.name, r.line))
        .collect();
    assert!(
        elsewhere.is_empty(),
        "rows marking fixable outside the code column: {elsewhere:?}"
    );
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
fn every_code_has_a_message_and_a_remedy() {
    for &code in Code::ALL {
        assert!(
            !code.message_template().is_empty(),
            "{}: no message",
            code.name()
        );
        assert!(
            !code.remedy_template().is_empty(),
            "{}: no remedy",
            code.name()
        );
    }
}

fn example_span() -> Span {
    Span {
        file: "example.ldh".to_string(),
        start: 0,
        end: 0,
        line: 1,
        col: 1,
    }
}

#[test]
fn templates_render_08_examples_byte_for_byte() {
    for row in rows_of_08() {
        let Some(code) = Code::from_name(&row.name) else {
            continue;
        };
        let at = format!("{} (08 line {})", row.name, row.line);
        // The example arguments serve both templates, so they go through
        // from_catalog, which checks each argument against the pair.
        let d = Diagnostic::from_catalog(code, example_span(), code.example_args())
            .unwrap_or_else(|e| panic!("{at}: {e:?}"));
        assert!(
            row.message.is_some() && row.remedy.is_some(),
            "{at}: 08's row lacks a code span"
        );
        assert_eq!(Some(d.message), row.message, "{at}: message");
        assert_eq!(d.remedy, row.remedy, "{at}: remedy");
    }
}

/// The code span after `also ` in a message cell: a row's second wording
/// (open question 18).
fn also_span(line: &str) -> Option<String> {
    let cells = cells(line);
    let message = cells.get(1)?;
    let after_first = &message[message.find('`')? + 1..];
    let rest = &after_first[after_first.find('`')? + 1..];
    let also = rest.find("also `")?;
    first_span(&rest[also..])
}

#[test]
fn second_templates_render_08_also_examples() {
    let text = design_08();
    let mut seen = 0;
    for &code in Code::ALL {
        if code.also_template().is_none() {
            continue;
        }
        seen += 1;
        let line = text
            .lines()
            .find(|l| l.starts_with(&format!("| {} ", code.name())))
            .unwrap_or_else(|| panic!("{}: no row in 08", code.name()));
        let d = Diagnostic::from_catalog_also(code, example_span(), code.also_example_args())
            .unwrap_or_else(|e| panic!("{}: {e:?}", code.name()));
        assert_eq!(
            Some(d.message),
            also_span(line),
            "{}: also wording",
            code.name()
        );
    }
    assert!(seen >= 2, "D-EXCLUSIVITY and D-UNKNOWN-NAME carry one");
}

/// Every code span after `also ` in a message cell, in order: a row's
/// further wordings (question 272 (1): more than one).
fn also_spans(line: &str) -> Vec<String> {
    let Some(message) = cells(line).get(1).cloned() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut rest = message.as_str();
    while let Some(at) = rest.find("also `") {
        rest = &rest[at..];
        if let Some(span) = first_span(rest) {
            out.push(span);
        }
        rest = &rest["also `".len()..];
    }
    out
}

#[test]
fn every_alternative_renders_its_08_also_example() {
    let text = design_08();
    let mut more_than_one = 0;
    for &code in Code::ALL {
        let templates = code.also_templates();
        if templates.is_empty() {
            continue;
        }
        more_than_one += usize::from(templates.len() > 1);
        let line = text
            .lines()
            .find(|l| l.starts_with(&format!("| {} ", code.name())))
            .unwrap_or_else(|| panic!("{}: no row in 08", code.name()));
        let spans = also_spans(line);
        for (n, args) in code.also_examples().iter().enumerate() {
            let d = Diagnostic::from_catalog_alternative(code, n, example_span(), args)
                .unwrap_or_else(|e| panic!("{} {n}: {e:?}", code.name()));
            assert_eq!(
                Some(&d.message),
                spans.get(n),
                "{}: also wording {n}",
                code.name()
            );
        }
        assert_eq!(
            templates.len(),
            code.also_examples().len(),
            "{}",
            code.name()
        );
    }
    assert!(more_than_one >= 1, "D-EXCLUSIVITY has three wordings");
}

/// Whether the code span after a row's "also" is a whole second wording of the
/// message, not an aside naming one more place the code fires (`also `with``,
/// `also `var g (g)``). A wording says something about its subject, so it has a
/// verb of the kind the catalog's messages use; an aside is a name or a
/// fragment of the first wording.
fn is_second_wording(span: &str) -> bool {
    const VERBS: &[&str] = &[
        " is ",
        " are ",
        " has ",
        " does ",
        " names ",
        " starts ",
        " formats ",
        " passes ",
        " build ",
    ];
    let padded = format!(" {span} ");
    VERBS.iter().any(|v| padded.contains(v))
}

/// The codes whose 08 row gives a second wording that the catalog has no
/// second template for, as `CODE (08 line N)`, over the rows of `text`.
fn unmodeled_second_wordings(text: &str) -> Vec<String> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| line.starts_with('|'))
        .filter_map(|(i, line)| {
            let row = table_row(i + 1, line)?;
            let code = Code::from_name(&row.name)?;
            let span = also_span(line)?;
            (is_second_wording(&span) && code.also_template().is_none())
                .then(|| format!("{} (08 line {})", row.name, row.line))
        })
        .collect()
}

/// Second wordings 08 gives that the catalog does not model, pinned as of
/// 2026-11-11; a code leaves this list in the commit that gives it a second
/// template, and the test fails on a stale entry as on a new gap.
const UNMODELED_SECOND_WORDINGS: &[&str] = &[];

#[test]
fn every_second_wording_in_08_has_a_second_template() {
    let found = unmodeled_second_wordings(&design_08());
    assert_eq!(
        found, UNMODELED_SECOND_WORDINGS,
        "08 rows with a second wording and no also_template (left), against the pinned list (right)"
    );
}

#[test]
fn an_aside_after_also_is_not_a_second_wording() {
    for aside in [
        "with",
        "map",
        "settile",
        "enum Dir",
        "sprites cycle",
        "var g (g)",
        "proc rand (rand(0, 3))",
        "the outer local x",
        "unexpected end of line",
    ] {
        assert!(!is_second_wording(aside), "{aside}");
    }
    for wording in [
        "hurt is not declared",
        "loop in proc scan has no bound",
        "emit Scored passes bool as value 1, and the emit at :40 passes u16",
        "scene Race names band road twice, at :40 and :41",
    ] {
        assert!(is_second_wording(wording), "{wording}");
    }
}

#[test]
fn a_second_wording_for_a_code_without_a_template_is_found() {
    // A constructed 08: D-AWAIT-NOT-TASK has no second template, so a second
    // wording on its row is a gap, and an aside on it is not.
    let wording = "| D-AWAIT-NOT-TASK | `await on proc control()` (also `await on fn tick() is a call, not a task`) | `drop the await` | x |";
    let aside =
        "| D-AWAIT-NOT-TASK | `await on proc control()` (also `with`) | `drop the await` | x |";
    assert_eq!(
        unmodeled_second_wordings(wording),
        ["D-AWAIT-NOT-TASK (08 line 1)"]
    );
    assert!(unmodeled_second_wordings(aside).is_empty());
}

#[test]
fn a_second_wording_for_a_code_with_a_template_is_not_a_gap() {
    let row = "| D-UNKNOWN-NAME | `hurt is not declared; nearest: hurt_t` (also `hurt is not declared`) | `r` | x |";
    assert!(unmodeled_second_wordings(row).is_empty());
}

#[test]
fn every_example_argument_fills_a_hole() {
    for &code in Code::ALL {
        let templates = [code.message_template(), code.remedy_template()];
        for (key, _) in code.example_args() {
            let hole = format!("{{{key}}}");
            assert!(
                templates.iter().any(|t| t.contains(&hole)),
                "{}: example argument {key} fills no hole",
                code.name()
            );
        }
    }
}
