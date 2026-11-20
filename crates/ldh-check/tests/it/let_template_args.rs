//! A stored template a top-level initializer passes to a `fn` (leaf
//! `IztAHQ`): the `fn` runs at compile time (or at power-on, for a
//! `var`'s), and a hole naming a parameter copies the glyphs its text
//! shows, the text's holes read then (03 ▸ Templates, Revision 300), so
//! an argument passed to a parameter the `fn` shows in a hole, directly,
//! through a local filled from it, or through another `fn` it passes it
//! to, has its holes read where the initializer is evaluated, unless the
//! hole holds no text (Revision 213): D-LET-NOT-CONSTANT for run-time
//! state, D-SCENE-NOT-CURRENT for a scene's field. A parameter only
//! copied into a local, returned whole, or never read counts for neither
//! rule until question 655 is ruled.

use ldh_diag::Severity;

use super::rv101_probes::diags_files;

/// Lines 1 to 5: a scene with a field. A test's own declarations start
/// on line 6.
const BASE: &str = "scene S {\n  level: u8 = 1\n  loop { yield }\n}\nstart S\n";

const HP: &str = "var hp: u8 = 3\n";
const ACTOR: &str = "actor P 8x8 {\n  hp: u8 = 3\n  loop { yield }\n}\n";
/// Three lines: `fn g` shows its parameter in its own template.
const G_SHOWS: &str = "fn g(s: text) -> text {\n  return \"{s}\"\n}\n";

/// Each error as `line:col CODE: message`, then each label as
/// ` [line:col message]`.
fn errors(decls: &str) -> Vec<String> {
    diags_files(&[("t.ldh", &format!("{BASE}{decls}"))])
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| {
            let mut s = format!(
                "{}:{} {}: {}",
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message
            );
            for l in &d.secondary {
                s.push_str(&format!(" [{}:{} {}]", l.span.line, l.span.col, l.message));
            }
            s
        })
        .collect()
}

fn not_constant(line: u32, col: u32, name: &str, state: &str, expr: &str) -> String {
    format!(
        "{line}:{col} D-LET-NOT-CONSTANT: let {name} is evaluated at compile time, so it cannot read {state} ({expr})"
    )
}

// ---- D-LET-NOT-CONSTANT -----------------------------------------------------

/// The issue's first shape: a `var` in the hole of a template passed by
/// name to a `fn` that shows its parameter.
#[test]
fn a_template_passed_by_name_to_a_fn_showing_it_is_not_constant() {
    let src = format!("{HP}let V: text = \"{{hp}}\"\n{G_SHOWS}let T: text = g(V)\n");
    assert_eq!(errors(&src), [not_constant(11, 17, "T", "var hp", "V")]);
}

/// A single kind's field, or the kind's actor, in the hole: no actor is
/// live at compile time (it was D-LET-FAULTS from the interpreter's
/// constant pass, ldh-interp's rv127_fixes.rs).
#[test]
fn a_single_actors_field_in_a_passed_templates_hole_is_not_constant() {
    for hole in ["P.hp", "P"] {
        let src = format!("{ACTOR}let V: text = \"P {{{hole}}}\"\n{G_SHOWS}let T: text = g(V)\n");
        assert_eq!(
            errors(&src),
            [not_constant(14, 17, "T", "actor slots", "V")],
            "{hole}"
        );
    }
}

/// A table row's template, through the row's label, and every row of a
/// table read by index.
#[test]
fn a_table_rows_template_passed_to_the_fn_is_not_constant() {
    let table = "record L { t: text }\ntable ls: L (t) {\n  A: \"{hp}\"\n}\n";
    let src = format!("{HP}{table}{G_SHOWS}let T: text = g(ls.A.t)\n");
    assert_eq!(errors(&src), [not_constant(14, 17, "T", "var hp", "ls.A")]);
    let src = format!("{HP}{table}{G_SHOWS}let T: text = g(ls[0].t)\n");
    assert_eq!(errors(&src), [not_constant(14, 17, "T", "var hp", "ls")]);
}

/// A field default's template: held by a `let`'s construction that leaves
/// the field out, or built in the argument itself.
#[test]
fn a_defaults_template_passed_to_the_fn_is_not_constant() {
    let rec = "record Q { s: text = \"{hp}\" }\n";
    let src = format!("{HP}{rec}let R: Q = Q()\n{G_SHOWS}let T: text = g(R.s)\n");
    assert_eq!(errors(&src), [not_constant(12, 17, "T", "var hp", "R")]);
    let src = format!("{HP}{rec}{G_SHOWS}let T: text = g(Q().s)\n");
    assert_eq!(errors(&src), [not_constant(11, 17, "T", "var hp", "Q()")]);
}

/// A template written in the argument is stored into the parameter, its
/// holes kept as references, and copied by the `fn` at compile time.
#[test]
fn a_template_written_in_the_argument_is_not_constant() {
    let src = format!("{HP}{G_SHOWS}let T: text = g(\"<{{hp}}>\")\n");
    assert_eq!(errors(&src), [not_constant(10, 20, "T", "var hp", "hp")]);
}

/// A parameter copied into a local the `fn` then shows, or passed on to
/// another `fn` that shows it, is shown all the same.
#[test]
fn a_parameter_shown_through_a_local_or_passed_on_is_not_constant() {
    let pre = format!("{HP}let V: text = \"{{hp}}\"\n");
    let local = "fn g(s: text) -> text {\n  var t: text = \"\"\n  t = s\n  let u: text = t\n  return \"{u}\"\n}\n";
    let src = format!("{pre}{local}let T: text = g(V)\n");
    assert_eq!(errors(&src), [not_constant(14, 17, "T", "var hp", "V")]);
    let each = "fn g(xs: text[1]) -> text {\n  var out: text = \"\"\n  for x in xs {\n    out = \"{x}\"\n  }\n  return out\n}\n";
    let src = format!("{pre}{each}let T: text = g([V])\n");
    assert_eq!(errors(&src), [not_constant(15, 18, "T", "var hp", "V")]);
    let on =
        "fn h(s: text) -> text {\n  return \"{s}\"\n}\nfn g(s: text) -> text {\n  return h(s)\n}\n";
    let src = format!("{pre}{on}let T: text = g(V)\n");
    assert_eq!(errors(&src), [not_constant(14, 17, "T", "var hp", "V")]);
}

/// A parameter never read, only copied into a local, or returned whole
/// reads no hole as the `fn` runs (a returned one is stored again by the
/// `let`, as rv104_fixes.rs has it for a scene's field); whether the
/// checker should count them anyway, as Revision 208's copy rule counts a
/// body's copy of a stored template, is question 655. Clean until ruled.
#[test]
fn a_parameter_never_shown_stays_clean_until_question_655() {
    let pre = format!("{HP}let V: text = \"{{hp}}\"\n");
    for body in [
        "fn g(s: text) -> text {\n  return \"x\"\n}\n",
        "fn g(s: text) -> text {\n  let t: text = s\n  return \"x\"\n}\n",
        "fn g(s: text) -> text {\n  return s\n}\n",
    ] {
        let src = format!("{pre}{body}let T: text = g(V)\n");
        assert_eq!(errors(&src), Vec::<String>::new(), "{body}");
    }
}

/// Only the argument passed to a shown parameter counts, by position or
/// by label.
#[test]
fn only_the_argument_of_a_shown_parameter_counts() {
    let pre = format!(
        "{HP}let V: text = \"{{hp}}\"\nfn g(a: text, b: text) -> text {{\n  return \"{{b}}\"\n}}\n"
    );
    let src = format!("{pre}let T: text = g(V, \"x\")\n");
    assert_eq!(errors(&src), Vec::<String>::new());
    let src = format!("{pre}let T: text = g(\"x\", V)\n");
    assert_eq!(errors(&src), [not_constant(11, 22, "T", "var hp", "V")]);
    let src = format!("{pre}let T: text = g(b: V, a: \"x\")\n");
    assert_eq!(errors(&src), [not_constant(11, 20, "T", "var hp", "V")]);
    // An argument after the shown one, of a parameter not shown.
    let src = format!("{pre}let T: text = g(b: \"x\", a: V)\n");
    assert_eq!(errors(&src), Vec::<String>::new());
}

/// A hole that shows a part of the parameter holding no text shows no
/// template.
#[test]
fn a_hole_showing_no_text_of_the_parameter_stays_clean() {
    let src = format!(
        "{HP}record R {{ s: text, n: u8 }}\nlet RR: R = R(s: \"{{hp}}\", n: 1)\nfn g(r: R) -> text {{\n  return \"{{r.n}}\"\n}}\nlet T: text = g(RR)\n"
    );
    assert_eq!(errors(&src), Vec::<String>::new());
}

/// An argument that holds no text shows no template: a record's number
/// field, a number constant.
#[test]
fn an_argument_that_holds_no_text_stays_clean() {
    let src = format!(
        "{HP}record R {{ s: text, n: u8 }}\nlet RR: R = R(s: \"{{hp}}\", n: 1)\nlet N: u8 = 3\nfn g(n: u8) -> u8 {{\n  return n\n}}\nlet K: u8 = g(RR.n)\nlet J: u8 = g(N)\n"
    );
    assert_eq!(errors(&src), Vec::<String>::new());
}

/// A template stored again, by a `let` that names it or builds it into a
/// record, is still read where shown: no `fn` copies it.
#[test]
fn a_template_stored_again_without_a_fn_stays_clean() {
    let src = format!(
        "{HP}record R {{ s: text }}\nlet V: text = \"{{hp}}\"\nlet W: text = V\nlet X: R = R(s: V)\n"
    );
    assert_eq!(errors(&src), Vec::<String>::new());
}

/// A left-out default that passes the template to the `fn` is evaluated
/// with the construction: at a `let`, D-LET-NOT-CONSTANT at the
/// construction, and at a table, D-TABLE-NOT-CONSTANT.
#[test]
fn a_default_passing_the_template_is_judged_where_it_is_evaluated() {
    let pre =
        format!("{HP}let V: text = \"{{hp}}\"\n{G_SHOWS}record L {{ t: u8, s: text = g(V) }}\n");
    let src = format!("{pre}let K: L = L(t: 1)\n");
    assert_eq!(
        errors(&src),
        [not_constant(12, 12, "K", "var hp", "L(t: 1)")]
    );
    let src = format!("{pre}table ls: L (t) {{\n  A: 1\n}}\n");
    let got = errors(&src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("12:14 D-TABLE-NOT-CONSTANT")
            && got[0].contains("cannot read var hp")
            && got[0].contains("[11:31 the default of L.s]"),
        "{got:#?}"
    );
}

/// Two templates passed, each reading run-time state: once per `let`, at
/// the first; beside another error at the same `let` the refusal stands.
#[test]
fn a_let_passing_two_such_templates_is_reported_once() {
    let src = format!(
        "{HP}let V: text = \"{{hp}}\"\nlet W: text = \"{{ticks}}\"\nfn g(a: text, b: text) -> text {{\n  return \"{{a}}{{b}}\"\n}}\nlet T: text = g(V, W)\n"
    );
    assert_eq!(errors(&src), [not_constant(12, 17, "T", "var hp", "V")]);
    let src = format!("{src}var bad: u8 = true\n");
    let got = errors(&src);
    assert_eq!(got.len(), 2, "{got:#?}");
    assert!(
        got.contains(&not_constant(12, 17, "T", "var hp", "V")),
        "{got:#?}"
    );
}

/// A scene's field in the passed template's hole is D-SCENE-NOT-CURRENT's
/// alone.
#[test]
fn a_scene_field_in_the_passed_template_is_d_scene_not_current_alone() {
    let src = format!("let U: text = \"{{S.level}}\"\n{G_SHOWS}let W: text = g(U)\n");
    let got = errors(&src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].contains("D-SCENE-NOT-CURRENT"), "{got:#?}");
}

// ---- D-SCENE-NOT-CURRENT ----------------------------------------------------

fn not_current(line: u32, col: u32, who: &str, label: Option<(u32, u32, &str)>) -> String {
    let mut s = format!(
        "{line}:{col} D-SCENE-NOT-CURRENT: {who} names S.level, which exists only while S is current"
    );
    if let Some((l, c, by)) = label {
        s.push_str(&format!(" [{l}:{c} {by} names S.level]"));
    }
    s
}

/// The issue's second shape, and a `var`'s initializer, which runs at
/// power-on as a `let`'s is evaluated at compile time.
#[test]
fn a_scene_field_in_a_template_passed_by_an_initializer_is_not_current() {
    let src = format!("let U: text = \"{{S.level}}\"\n{G_SHOWS}let W: text = g(U)\n");
    assert_eq!(
        errors(&src),
        [not_current(
            10,
            17,
            "the initializer of let W",
            Some((6, 17, "let U"))
        )]
    );
    let src = format!("let U: text = \"{{S.level}}\"\n{G_SHOWS}var W: text = g(U)\n");
    assert_eq!(
        errors(&src),
        [not_current(
            10,
            17,
            "the initializer of var W",
            Some((6, 17, "let U"))
        )]
    );
}

/// Written in the argument, a table row's, or a default's: each counts.
#[test]
fn a_scene_field_through_each_kind_of_passed_template_is_not_current() {
    let src = format!("{G_SHOWS}let W: text = g(\"{{S.level}}\")\n");
    assert_eq!(
        errors(&src),
        [not_current(9, 19, "the initializer of let W", None)]
    );
    let table = "record L { t: text }\ntable ls: L (t) {\n  A: \"{S.level}\"\n}\n";
    let src = format!("{table}{G_SHOWS}let W: text = g(ls.A.t)\n");
    assert_eq!(
        errors(&src),
        [not_current(
            13,
            17,
            "the initializer of let W",
            Some((8, 8, "row A of table ls"))
        )]
    );
    let rec = "record Q { s: text = \"{S.level}\" }\n";
    let src = format!("{rec}{G_SHOWS}let W: text = g(Q().s)\n");
    assert_eq!(
        errors(&src),
        [not_current(
            10,
            17,
            "the initializer of let W",
            Some((6, 24, "the default of Q.s"))
        )]
    );
}

/// A `fn` that never shows its parameter stays clean here too, until
/// question 655 is ruled; so does an argument that holds no text. A
/// parameter shown through a local counts.
#[test]
fn a_parameter_never_shown_and_an_argument_holding_no_text_stay_clean() {
    let src =
        "let U: text = \"{S.level}\"\nfn g(s: text) -> u8 {\n  return 1\n}\nlet K: u8 = g(U)\n";
    assert_eq!(errors(src), Vec::<String>::new());
    let src = "let U: text = \"{S.level}\"\nfn g(s: text) -> text {\n  let t: text = s\n  return \"{t}\"\n}\nlet W: text = g(U)\n";
    assert_eq!(
        errors(src),
        [not_current(
            11,
            17,
            "the initializer of let W",
            Some((6, 17, "let U"))
        )]
    );
    let src = "record R { s: text, n: u8 }\nlet RR: R = R(s: \"{S.level}\", n: 1)\nfn g(n: u8) -> u8 {\n  return n\n}\nlet K: u8 = g(RR.n)\n";
    assert_eq!(errors(src), Vec::<String>::new());
}

/// A default passing the template, evaluated at a table's build or at a
/// `var`'s start with no initializer, both before any scene is current.
#[test]
fn a_default_passing_the_template_is_not_current_at_a_table_or_a_start() {
    let pre =
        format!("let U: text = \"{{S.level}}\"\n{G_SHOWS}record L {{ t: u8, s: text = g(U) }}\n");
    let src = format!("{pre}table ls: L (t) {{\n  A: 1\n}}\n");
    let got = errors(&src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("11:14 D-SCENE-NOT-CURRENT: table ls names S.level"),
        "{got:#?}"
    );
    let src = format!("{pre}var q: L\n");
    let got = errors(&src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("11:5 D-SCENE-NOT-CURRENT: the start of var q names S.level"),
        "{got:#?}"
    );
}

/// Passed twice: one diagnostic per initializer and field, counting the
/// other place.
#[test]
fn an_initializer_passing_the_template_twice_is_reported_once() {
    let src = "let U: text = \"{S.level}\"\nfn g(a: text, b: text) -> text {\n  return \"{a}{b}\"\n}\nlet W: text = g(U, U)\n";
    let got = errors(src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with(
            "10:17 D-SCENE-NOT-CURRENT: the initializer of let W names S.level, which exists only while S is current; and 1 more place in the initializer of let W"
        ),
        "{got:#?}"
    );
}

// ---- linearity --------------------------------------------------------------

/// `ldh check`'s time on `decls` after [`BASE`], in milliseconds.
fn millis(decls: &str) -> u128 {
    let parses = [ldh_syntax::check("t.ldh", &format!("{BASE}{decls}"))];
    let start = std::time::Instant::now();
    let _ = ldh_check::check(&parses);
    start.elapsed().as_millis()
}

/// `n` `fn`s each passing its parameter on to the one before, the first
/// showing it, and `n` `let`s each passing a template to the last.
fn chain_of_fns(n: usize) -> String {
    let mut s = format!(
        "{HP}let V: text = \"{{hp}}\"\nfn f0(s: text) -> text {{\n  return \"{{s}}\"\n}}\n"
    );
    for i in 1..n {
        s.push_str(&format!(
            "fn f{i}(s: text) -> text {{\n  return f{}(s)\n}}\n",
            i - 1
        ));
    }
    for i in 0..n {
        s.push_str(&format!("let T{i}: text = f{}(V)\n", n - 1));
    }
    s
}

/// One `fn` filling `n` locals from its parameter, each from the next,
/// the assignments in the reverse of the order they pass it on.
fn chain_of_locals(n: usize) -> String {
    let mut s = format!("{HP}let V: text = \"{{hp}}\"\nfn g(s: text) -> text {{\n");
    for i in 0..=n {
        s.push_str(&format!("  var t{i}: text = \"\"\n"));
    }
    for i in (1..=n).rev() {
        s.push_str(&format!("  t{i} = t{}\n", i - 1));
    }
    s.push_str(&format!(
        "  t0 = s\n  return \"{{t{n}}}\"\n}}\nlet T: text = g(V)\n"
    ));
    s
}

/// A program of size `n`.
type Build = fn(usize) -> String;

/// Each chain is refused as it should be (every `let` once), and four
/// times as long checks within eight times the time. Measured on the
/// leaf's tree, debug build: fns 214 then 840 ms, locals 56 then 219 ms.
#[test]
#[ignore = "pre-release: measures time"]
fn prerelease_timing_shown_parameters_are_linear() {
    let builds: [(&str, Build, usize); 2] = [
        ("a chain of fns", chain_of_fns, 5),
        ("a chain of locals", chain_of_locals, 1),
    ];
    for (what, build, refused) in builds {
        assert_eq!(errors(&build(5)).len(), refused, "{what}");
        let small = millis(&build(500)).max(20);
        let big = millis(&build(2000));
        eprintln!("{what} 500: {small} ms, 2000: {big} ms");
        assert!(big <= small * 8, "{what}: 500: {small} ms, 2000: {big} ms");
    }
}
