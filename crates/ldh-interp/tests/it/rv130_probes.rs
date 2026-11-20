//! Review rv130's interpreter probes: constants evaluated on the
//! constants-only model through `fn` parameters (6c92e3a4, a8b45188), and
//! the say length limit counted as the checker counts it (cbd5ce96).

use ldh_diag::Severity;
use ldh_interp::RunError;

use crate::support::{check, input, parse_clean, run};
use crate::waits::passes;

fn errors(src: &str) -> Vec<String> {
    let files = vec![ldh_syntax::check("t.ldh", src)];
    let checked = check(&files);
    checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

fn faults(src: &str) -> Vec<String> {
    let files = parse_clean("t.ldh", src);
    let checked = check(&files);
    assert!(checked.runnable().is_some(), "{:#?}", checked.diagnostics);
    ldh_interp::constant_faults(&checked)
        .iter()
        .map(|d| d.message.clone())
        .collect()
}

/// A scene `S` with a field, showing `T`, and a test of what it shows.
fn shows(decls: &str, want: &str) -> String {
    format!(
        "{decls}scene S {{\n  level: u8 = 4\n  text T at (0, 0)\n  wait 9\n}}\nstart S\ntest X \"shows\" in S {{\n  tick 1\n  expect shown(\"{want}\")\n}}\n"
    )
}

/// A template returned whole through a `fn` (question 655: no hole read)
/// keeps its scene hole as a reference: checks clean, evaluates no fault
/// on the constants-only model, and shows the scene's field at run time.
#[test]
fn a_template_returned_whole_keeps_its_scene_hole() {
    for body in ["  return s\n", "  let t: text = s\n  return t\n"] {
        let decls = format!(
            "let U: text = \"L{{S.level}}\"\nfn g(s: text) -> text {{\n{body}}}\nlet T: text = g(U)\n"
        );
        let src = shows(&decls, "L4");
        assert_eq!(errors(&src), Vec::<String>::new(), "{body}");
        assert_eq!(faults(&src), Vec::<String>::new(), "{body}");
        passes(&src);
    }
}

/// A template with constant holes shown by the `fn`: copied at compile
/// time, the same text on the constants-only model and in the run.
#[test]
fn a_constant_template_shown_by_a_fn_is_copied() {
    let decls = "let K: u8 = 7\nlet C: text = \"k{K:3}\"\nfn g(s: text) -> text {\n  return \"<{s}>\"\n}\nfn h(s: text) -> text {\n  return g(s)\n}\nlet T: text = h(C)\n";
    let src = shows(decls, "<k  7>");
    assert_eq!(errors(&src), Vec::<String>::new());
    assert_eq!(faults(&src), Vec::<String>::new());
    passes(&src);
}

/// rv130 F3: a `var`'s start that copies a stored template whose hole reads
/// a later `var`, through a `fn` that shows it, checks clean, and the run
/// then stops at power-on.
#[test]
fn a_var_start_copying_a_later_vars_hole_through_a_fn_is_refused_or_runs() {
    let mut bad = Vec::new();
    for f in [
        "fn g(s: text) -> text {\n  return \"{s}\"\n}\nvar W: text = g(V)\n",
        "fn g() -> text {\n  return \"{V}\"\n}\nvar W: text = g()\n",
        "fn g() -> text {\n  let s: text = V\n  return \"{s}\"\n}\nvar W: text = g()\n",
    ] {
        let src = format!(
            "let V: text = \"{{later}}\"\n{f}var later: u8 = 3\nscene S {{\n  text W at (0, 0)\n  wait 9\n}}\nstart S\n"
        );
        let e = errors(&src);
        if !e.is_empty() {
            continue;
        }
        let files = parse_clean("t.ldh", &src);
        let r = run(&files, &input(3, &[])).map(|_| ());
        if r.is_err() {
            bad.push(format!("{f}: checker accepted, run: {r:?}"));
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

fn say_run(text: &str) -> Result<(), RunError> {
    let src = format!(
        "game G {{ target: dmg, edition: 1 }}\nscene S {{\n  messages rows 4 at row 14\n  await say \"{text}\"\n  wait 9\n}}\nstart S\n"
    );
    assert_eq!(errors(&src), Vec::<String>::new());
    let files = parse_clean("t.ldh", &src);
    run(&files, &input(30, &[])).map(|_| ())
}

/// 128 glyphs whose last is `e` and a combining mark (one glyph,
/// composed) and an escape: the checker accepts it, and so does the run.
/// (1,024 until question 920 (a) made 128 a say's limit.)
#[test]
fn a_say_at_the_limit_with_a_composed_mark_and_an_escape_runs() {
    let x = "x".repeat(125);
    let got = say_run(&format!("{x}\\\"\\u{{42}}e\u{301}"));
    assert!(got.is_ok(), "{got:?}");
}

/// The same boundary where the checker cannot see the width (an
/// unformatted hole): 128 glyphs run, 129 stop as text_too_long.
#[test]
fn a_say_of_unknown_width_stops_exactly_one_past_the_limit() {
    let run_n = |xs: usize| {
        let src = format!(
            "game G {{ target: dmg, edition: 1 }}\nvar n: u8 = 5\nscene S {{\n  messages rows 4 at row 14\n  await say \"{{n}}{}\\\"\\u{{42}}e\u{301}\"\n  wait 9\n}}\nstart S\n",
            "x".repeat(xs)
        );
        assert_eq!(errors(&src), Vec::<String>::new());
        let files = parse_clean("t.ldh", &src);
        run(&files, &input(30, &[])).map(|_| ())
    };
    let ok = run_n(124);
    assert!(ok.is_ok(), "{ok:?}");
    let over = run_n(125);
    assert!(
        matches!(
            over,
            Err(RunError::Debug {
                check: ldh_interp::DebugCheck::SayTooLong { .. },
                ..
            })
        ),
        "{over:?}"
    );
}
