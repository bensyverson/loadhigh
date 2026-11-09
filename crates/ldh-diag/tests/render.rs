//! Rendering: one diagnostic of each severity in text and in JSON, exact to
//! the byte, since agents and scripts parse both.

use ldh_diag::text::{self, Color};
use ldh_diag::{Code, Diagnostic, Severity, Span, json};

fn span(file: &str, start: usize, end: usize, line: u32, col: u32) -> Span {
    Span {
        file: file.to_string(),
        start,
        end,
        line,
        col,
    }
}

/// An error with everything: an item, a remedy, a note and a fix.
fn error() -> Diagnostic {
    let at = span("src/rpg.ldh", 120, 124, 7, 3);
    Diagnostic::from_catalog(Code::TaskNeverWaits, at.clone(), &[("task", "arrive")])
        .unwrap()
        .with_item("scene Play")
        .with_label(
            span("src/rpg.ldh", 300, 306, 12, 5),
            "called with await here",
        )
        .with_fix(at, "task", "proc")
        .unwrap()
}

/// A warning with no item and no fix.
fn warning() -> Diagnostic {
    let args = [
        ("scene", "Level"),
        ("line", "41"),
        ("cost", "19,800"),
        ("frames", "2"),
    ];
    Diagnostic::from_catalog(
        Code::SeamlessLag,
        span("src/level.ldh", 900, 904, 41, 3),
        &args,
    )
    .unwrap()
}

/// A lint with a remedy and a fix.
fn lint() -> Diagnostic {
    let at = span("src/hero.ldh", 40, 43, 3, 3);
    Diagnostic::from_catalog(Code::VarNeverMutated, at.clone(), &[("name", "x")])
        .unwrap()
        .with_item("actor Hero")
        .with_fix(at, "var", "let")
        .unwrap()
}

#[test]
fn a_diagnostic_without_a_remedy_prints_no_remedy_line() {
    let d = Diagnostic::new(
        Code::Unreachable,
        span("src/a.ldh", 0, 6, 4, 3),
        "return at :4 ends the block",
    );
    assert_eq!(
        text::render(&d, Color::Never),
        "src/a.ldh:4:3: warning[W-UNREACHABLE]: return at :4 ends the block\n"
    );
}

#[test]
fn an_error_renders_as_text() {
    assert_eq!(
        text::render(&error(), Color::Never),
        "src/rpg.ldh:7:3 in scene Play: error[D-TASK-NEVER-WAITS]: \
         task arrive never reaches a wait on any path\n  \
         remedy: declare it proc; call it without await\n  \
         note: src/rpg.ldh:12:5: called with await here\n  \
         fix: src/rpg.ldh:7 task → proc\n"
    );
}

#[test]
fn a_warning_renders_as_text() {
    assert_eq!(
        text::render(&warning(), Color::Never),
        "src/level.ldh:41:3: warning[W-SEAMLESS-LAG]: goto Level seamless at :41 costs \
         19,800 M-cycles to change scenes, more than a frame (17,556): the screen holds for \
         2 frames\n  remedy: drop seamless (the change then runs with the display off), or \
         shrink Level's initialization\n"
    );
}

#[test]
fn a_lint_renders_as_text() {
    assert_eq!(
        text::render(&lint(), Color::Never),
        "src/hero.ldh:3:3 in actor Hero: lint[L-VAR-NEVER-MUTATED]: \
         var x is never written after its initializer\n  \
         remedy: declare it with let (ldh fix rewrites it)\n  \
         fix: src/hero.ldh:3 var → let\n"
    );
}

#[test]
fn a_promoted_warning_renders_as_an_error() {
    let denied = Diagnostic {
        severity: Severity::Error,
        ..warning()
    };
    assert!(
        text::render(&denied, Color::Never)
            .starts_with("src/level.ldh:41:3: error[W-SEAMLESS-LAG]: ")
    );
}

#[test]
fn text_has_no_escapes_unless_color_is_asked_for() {
    for d in [error(), warning(), lint()] {
        assert!(!text::render(&d, Color::Never).contains('\u{1b}'));
        assert!(text::render(&d, Color::Always).contains("\u{1b}["));
    }
}

#[test]
fn color_adds_escapes_and_nothing_else() {
    for d in [error(), warning(), lint()] {
        let colored = text::render(&d, Color::Always);
        assert_eq!(strip_ansi(&colored), text::render(&d, Color::Never));
    }
}

#[test]
fn render_all_joins_in_order() {
    let all = [error(), warning()];
    assert_eq!(
        text::render_all(&all, Color::Never),
        text::render(&all[0], Color::Never) + &text::render(&all[1], Color::Never)
    );
}

#[test]
fn an_error_renders_as_json() {
    assert_eq!(
        json::render(&error()),
        concat!(
            r#"{"code":"D-TASK-NEVER-WAITS","severity":"error","fixable":true,"item":"scene Play","#,
            r#""message":"task arrive never reaches a wait on any path","#,
            r#""remedy":"declare it proc; call it without await","#,
            r#""primary":{"file":"src/rpg.ldh","start":120,"end":124,"line":7,"col":3},"#,
            r#""secondary":[{"span":{"file":"src/rpg.ldh","start":300,"end":306,"line":12,"col":5},"#,
            r#""message":"called with await here"}],"#,
            r#""fixes":[{"span":{"file":"src/rpg.ldh","start":120,"end":124,"line":7,"col":3},"#,
            r#""replacement":"proc"}]}"#
        )
    );
}

#[test]
fn a_warning_renders_as_json() {
    assert_eq!(
        json::render(&warning()),
        concat!(
            r#"{"code":"W-SEAMLESS-LAG","severity":"warning","fixable":false,"item":null,"#,
            r#""message":"goto Level seamless at :41 costs 19,800 M-cycles to change scenes, "#,
            r#"more than a frame (17,556): the screen holds for 2 frames","#,
            r#""remedy":"drop seamless (the change then runs with the display off), "#,
            r#"or shrink Level's initialization","#,
            r#""primary":{"file":"src/level.ldh","start":900,"end":904,"line":41,"col":3},"#,
            r#""secondary":[],"fixes":[]}"#
        )
    );
}

#[test]
fn a_lint_renders_as_json() {
    assert_eq!(
        json::render(&lint()),
        concat!(
            r#"{"code":"L-VAR-NEVER-MUTATED","severity":"lint","fixable":true,"item":"actor Hero","#,
            r#""message":"var x is never written after its initializer","#,
            r#""remedy":"declare it with let (ldh fix rewrites it)","#,
            r#""primary":{"file":"src/hero.ldh","start":40,"end":43,"line":3,"col":3},"#,
            r#""secondary":[],"#,
            r#""fixes":[{"span":{"file":"src/hero.ldh","start":40,"end":43,"line":3,"col":3},"#,
            r#""replacement":"let"}]}"#
        )
    );
}

#[test]
fn a_report_groups_by_severity_and_keeps_order() {
    let second_error = Diagnostic::new(Code::TaskNeverWaits, span("b.ldh", 0, 1, 1, 1), "m");
    let report = json::render_report(&[lint(), error(), warning(), second_error.clone()]);
    assert_eq!(
        report,
        format!(
            r#"{{"errors":[{},{}],"warnings":[{}],"lints":[{}]}}"#,
            json::render(&error()),
            json::render(&second_error),
            json::render(&warning()),
            json::render(&lint())
        )
    );
}

#[test]
fn an_empty_report_has_every_key() {
    assert_eq!(
        json::render_report(&[]),
        r#"{"errors":[],"warnings":[],"lints":[]}"#
    );
}

#[test]
fn json_escapes_what_it_must() {
    let d = Diagnostic::new(
        Code::TaskNeverWaits,
        span("a\"b.ldh", 0, 1, 1, 1),
        "say \"hi\"\n",
    );
    let value: serde_json::Value = serde_json::from_str(&json::render(&d)).unwrap();
    assert_eq!(value["message"], "say \"hi\"\n");
    assert_eq!(value["primary"]["file"], "a\"b.ldh");
}

#[test]
fn a_line_break_in_any_text_prints_as_an_escape_on_one_line() {
    let d = Diagnostic::new(
        Code::TaskNeverWaits,
        span("a\nb.ldh", 0, 1, 1, 1),
        "first\nsecond\rthird",
    )
    .with_item("x\ny")
    .with_remedy("do\nthis")
    .with_label(span("c.ldh", 0, 1, 2, 1), "here\nthere");
    assert_eq!(
        text::render(&d, Color::Never),
        "a\\nb.ldh:1:1 in x\\ny: error[D-TASK-NEVER-WAITS]: first\\nsecond\\rthird\n  \
         remedy: do\\nthis\n  \
         note: c.ldh:2:1: here\\nthere\n"
    );
}

/// `s` without ANSI CSI sequences (`ESC [ … letter`).
fn strip_ansi(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            for c in chars.by_ref() {
                if c.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}
