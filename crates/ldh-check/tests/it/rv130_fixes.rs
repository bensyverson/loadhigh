//! Review rv130's fixes beyond its probes (rv130_probes.rs):
//! D-VAR-NOT-STARTED follows a stored template a `fn` copies, and an
//! argument it shows (F3); a `fn`'s locals are read by scope (F1); a
//! parameter's default counts only at a call that leaves it out, read as
//! a shown argument when the `fn` shows the parameter (F2); the remedy's
//! plural keeps the case of a kind's last letter.

use ldh_diag::Severity;

use super::rv101_probes::diags_files;
use super::rv127_probes::remedy_pool;

const BASE: &str = "scene S {\n  level: u8 = 1\n  loop { yield }\n}\nstart S\n";
const HP: &str = "var hp: u8 = 3\nlet V: text = \"{hp}\"\n";
const SHOW: &str = "fn g(s: text) -> text {\n  return \"{s}\"\n}\n";

/// Each error as `line:col CODE: message`, then each of its labels as
/// `  line:col label`. A test's own declarations start on line 6.
fn errors(decls: &str) -> Vec<String> {
    let mut out = Vec::new();
    for d in diags_files(&[("t.ldh", &format!("{BASE}{decls}"))]) {
        if d.severity != Severity::Error {
            continue;
        }
        out.push(format!(
            "{}:{} {}: {}",
            d.primary.line,
            d.primary.col,
            d.code.name(),
            d.message
        ));
        for l in &d.secondary {
            out.push(format!("  {}:{} {}", l.span.line, l.span.col, l.message));
        }
    }
    out
}

/// Each error's code.
fn codes(decls: &str) -> Vec<String> {
    errors(decls)
        .into_iter()
        .filter(|l| !l.starts_with(' '))
        .map(|l| {
            l.split(' ')
                .nth(1)
                .unwrap_or("")
                .trim_end_matches(':')
                .to_owned()
        })
        .collect()
}

// ---- F3: D-VAR-NOT-STARTED through a fn's copied template --------------------

const LATER: &str = "let V: text = \"{later}\"\n";

/// At the argument, the read in the stored template labeled.
#[test]
fn a_var_passing_a_template_to_a_shown_parameter_is_refused_at_the_argument() {
    assert_eq!(
        errors(&format!(
            "{LATER}{SHOW}var W: text = g(V)\nvar later: u8 = 3\n"
        )),
        [
            "10:17 D-VAR-NOT-STARTED: the initializer of var W reads var later, which has not started: vars start in declaration order, and later is declared after W",
            "  6:17 let V reads later",
        ]
    );
}

/// A template written in the argument itself: its holes are read as the
/// `fn` runs.
#[test]
fn a_template_written_in_a_shown_argument_reads_its_holes_at_the_start() {
    assert_eq!(
        codes(&format!(
            "{SHOW}var W: text = g(\"<{{later}}>\")\nvar later: u8 = 3\n"
        )),
        ["D-VAR-NOT-STARTED"]
    );
}

/// A `fn` whose own hole names the stored template copies it there, read
/// as the other two rules read it (question 578): refused at the call.
#[test]
fn a_fn_showing_a_stored_template_in_its_own_hole_is_refused_at_the_call() {
    assert_eq!(
        errors(&format!(
            "{LATER}fn g() -> text {{\n  return \"{{V}}\"\n}}\nvar W: text = g()\nvar later: u8 = 3\n"
        )),
        [
            "10:15 D-VAR-NOT-STARTED: the initializer of var W reads var later, which has not started: vars start in declaration order, and later is declared after W",
            "  6:17 let V reads later",
        ]
    );
}

/// What stores the template again reads no hole: the initializer naming
/// it, a parameter returned whole (question 655), a template whose hole
/// reads a `var` started before.
#[test]
fn a_template_stored_again_or_reading_an_earlier_var_is_clean() {
    for decls in [
        format!("{LATER}var W: text = V\nvar later: u8 = 3\n"),
        format!(
            "{LATER}fn g(s: text) -> text {{\n  return s\n}}\nvar W: text = g(V)\nvar later: u8 = 3\n"
        ),
        format!("var later: u8 = 3\n{LATER}{SHOW}var W: text = g(V)\n"),
    ] {
        assert_eq!(errors(&decls), Vec::<String>::new(), "{decls}");
    }
}

/// A `var`'s stored template, and a table row's, copied by a `fn`.
#[test]
fn a_vars_or_a_rows_template_copied_by_a_fn_reads_its_holes() {
    assert_eq!(
        errors(&format!(
            "var A: text = \"{{later}}\"\n{SHOW}var W: text = g(A)\nvar later: u8 = 3\n"
        )),
        [
            "10:17 D-VAR-NOT-STARTED: the initializer of var W reads var later, which has not started: vars start in declaration order, and later is declared after W",
            "  6:17 var A reads later",
        ]
    );
    assert_eq!(
        errors(
            "record L { t: text }\ntable ls: L (t) {\n  A: \"{later}\"\n}\nfn f() -> text {\n  let s: text = ls.A.t\n  return \"{s}\"\n}\nvar W: text = f()\nvar later: u8 = 3\n"
        ),
        [
            "14:15 D-VAR-NOT-STARTED: the initializer of var W reads var later, which has not started: vars start in declaration order, and later is declared after W",
            "  8:8 row A of table ls reads later",
        ]
    );
}

/// The template a record's default holds, shown by the `fn` that builds
/// the record.
#[test]
fn a_records_default_template_shown_by_a_fn_reads_its_holes() {
    assert_eq!(
        errors(
            "record R { label: text = \"{later}\" }\nfn g() -> text {\n  let r = R()\n  return \"{r.label}\"\n}\nvar W: text = g()\nvar later: u8 = 3\n"
        ),
        [
            "11:15 D-VAR-NOT-STARTED: the initializer of var W reads var later, which has not started: vars start in declaration order, and later is declared after W",
            "  6:28 the default of R.label reads later",
        ]
    );
}

/// A shown parameter's default left out reads its template's holes at
/// the start; passed, the default never runs.
#[test]
fn a_shown_parameters_default_counts_at_a_start_only_when_left_out() {
    let k = "fn k(s: text = V) -> text {\n  return \"{s}\"\n}\n";
    assert_eq!(
        codes(&format!("{LATER}{k}var W: text = k()\nvar later: u8 = 3\n")),
        ["D-VAR-NOT-STARTED"]
    );
    assert_eq!(
        errors(&format!(
            "{LATER}{k}var W: text = k(\"x\")\nvar later: u8 = 3\n"
        )),
        Vec::<String>::new()
    );
}

/// D-PROC-IN-EXPRESSION shares the start's walk: a record default's proc
/// in a stored template's hole runs at power-on when a `fn` the start
/// calls copies the template. Such a hole has no address, refused as well
/// (D-TEMPLATE-HOLE-NOT-ADDRESSABLE); stored again, only that.
#[test]
fn a_proc_in_a_default_a_copied_template_reaches_is_refused_at_the_start() {
    let base = "var cnt: u8 = 0\nproc bump() -> u8 {\n  cnt += 1\n  return cnt\n}\nrecord Q { a: u8 = bump() }\nlet U: text = \"{Q().a}\"\n";
    let decls = format!("{base}{SHOW}var W: text = g(U)\n");
    assert_eq!(
        codes(&decls),
        ["D-TEMPLATE-HOLE-NOT-ADDRESSABLE", "D-PROC-IN-EXPRESSION"],
        "{:#?}",
        errors(&decls)
    );
    let stored = format!("{base}var W: text = U\n");
    assert_eq!(codes(&stored), ["D-TEMPLATE-HOLE-NOT-ADDRESSABLE"]);
}

// ---- F1: a fn's locals by scope ----------------------------------------------

/// A local of a sibling block, and a binder of a sibling `match` arm, are
/// other names than the hole's (a local may not hide another:
/// D-SHADOWS-LOCAL).
#[test]
fn locals_of_one_name_in_other_scopes_do_not_show_the_parameter() {
    let u = "union M { A(s: text), B }\n";
    for body in [
        "  if true {\n    let t: text = s\n    return t\n  }\n  if true {\n    let t: text = \"z\"\n    return \"{t}\"\n  }\n  return \"\"\n",
        "  var out: text = \"\"\n  match M.A(s: s) {\n    .A(t) => { out = t }\n    .B => {\n      let t: text = \"b\"\n      out = \"{t}\"\n    }\n  }\n  return out\n",
    ] {
        let src = format!("{HP}{u}fn g(s: text) -> text {{\n{body}}}\nlet T: text = g(V)\n");
        assert_eq!(errors(&src), Vec::<String>::new(), "{src}");
    }
}

/// The parameter still reaches a hole through a sibling block's local, a
/// `guard let`'s binder, an assignment to an outer local, and a `for`'s
/// binder.
#[test]
fn a_parameter_reaching_a_hole_through_scoped_locals_is_still_read() {
    let u = "union M { A(s: text), B }\n";
    for (params, body, arg) in [
        (
            "s: text",
            "  if true {\n    let t: text = \"z\"\n    return t\n  }\n  if true {\n    let t: text = s\n    return \"{t}\"\n  }\n  return \"\"\n",
            "V",
        ),
        (
            "m: M",
            "  guard let .A(t) = m else {\n    return \"\"\n  }\n  return \"{t}\"\n",
            "M.A(s: V)",
        ),
        (
            "s: text",
            "  var out: text = \"\"\n  if true {\n    out = s\n  }\n  return \"{out}\"\n",
            "V",
        ),
        (
            "s: text",
            "  var out: text = \"\"\n  for t in [s, s] {\n    out = \"{t}\"\n  }\n  return out\n",
            "V",
        ),
    ] {
        let src = format!("{HP}{u}fn g({params}) -> text {{\n{body}}}\nlet T: text = g({arg})\n");
        assert_eq!(
            codes(&src),
            ["D-LET-NOT-CONSTANT"],
            "{src}\n{:#?}",
            errors(&src)
        );
    }
}

// ---- F2: a parameter's default only where it is left out ---------------------

/// The same `fn` called from three `let`s, the default left out of the
/// second alone: only it is refused.
#[test]
fn a_fn_with_a_shown_default_is_judged_per_call() {
    let k = "fn k(s: text = V) -> text {\n  return \"{s}\"\n}\n";
    let e = errors(&format!(
        "{HP}{k}let T1: text = k(\"x\")\nlet T2: text = k()\nlet T3: text = k(\"y\")\n"
    ));
    assert_eq!(e.len(), 1, "{e:#?}");
    assert!(
        e[0].starts_with("12:16 D-LET-NOT-CONSTANT: let T2 is evaluated at compile time, so it cannot read var hp"),
        "{e:#?}"
    );
}

/// A default that reads a `var` itself, not shown: refused only where it
/// runs.
#[test]
fn a_default_reading_a_var_counts_only_when_left_out() {
    let k = "fn k(n: u8 = hp) -> u8 {\n  return n\n}\n";
    assert_eq!(
        errors(&format!("{HP}{k}let T: u8 = k(1)\n")),
        Vec::<String>::new()
    );
    assert_eq!(
        codes(&format!("{HP}{k}let T: u8 = k()\n")),
        ["D-LET-NOT-CONSTANT"]
    );
}

/// Inside a `fn` the `let` calls, a call leaving the shown parameter out
/// reads the default's template; one passing it does not.
#[test]
fn a_shown_default_left_out_inside_a_fn_body_is_read() {
    let k = "fn k(s: text = V) -> text {\n  return \"{s}\"\n}\n";
    let left_out = format!("{HP}{k}fn h() -> text {{\n  return k()\n}}\nlet T: text = h()\n");
    assert_eq!(
        codes(&left_out),
        ["D-LET-NOT-CONSTANT"],
        "{:#?}",
        errors(&left_out)
    );
    let passed = format!("{HP}{k}fn h() -> text {{\n  return k(\"x\")\n}}\nlet T: text = h()\n");
    assert_eq!(errors(&passed), Vec::<String>::new());
}

/// The scene rule: a shown parameter's default naming a scene's field
/// counts at a `var` that leaves it out, labeled.
#[test]
fn a_shown_default_naming_a_scene_field_counts_when_left_out() {
    let k = "let U: text = \"{S.level}\"\nfn k(s: text = U) -> text {\n  return \"{s}\"\n}\n";
    assert_eq!(
        errors(&format!("{k}var W: text = k()\n")),
        [
            "10:15 D-SCENE-NOT-CURRENT: the initializer of var W names S.level, which exists only while S is current",
            "  6:17 let U names S.level",
        ]
    );
}

// ---- The remedy's plural -----------------------------------------------------

/// A kind ending in a capital keeps its case through the plural's suffix.
#[test]
fn the_remedys_plural_keeps_the_case_of_the_last_letter() {
    for (kind, pool) in [("SPY", "sPIES"), ("BOSS", "bOSSES"), ("KEY", "kEYS")] {
        assert_eq!(remedy_pool(kind), pool, "{kind}");
    }
}
