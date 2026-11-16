//! A text parameter written through an `inout` parameter into a local the
//! caller shows counts as shown (shown_params.rs; review rv133 F1): the
//! `fn` copies the glyphs of the template passed to it as it runs, so a
//! top-level initializer that passes one reads its holes then.

use ldh_diag::Severity;

use super::rv101_probes::diags_files;

const BASE: &str = "scene S {\n  level: u8 = 1\n  loop { yield }\n}\nstart S\n";

/// Each error's code and message.
fn errors(decls: &str) -> Vec<String> {
    diags_files(&[("t.ldh", &format!("{BASE}{decls}"))])
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect()
}

fn has(decls: &str, code: &str) {
    let e = errors(decls);
    assert!(
        e.iter().any(|m| m.starts_with(code)),
        "{code} missing: {e:?}"
    );
}

fn clean(decls: &str) {
    assert_eq!(errors(decls), Vec::<String>::new());
}

const PUT: &str = "fn put(inout o: text, s: text) {\n  o = s\n}\n";
const LATER: &str = "var later: u8 = 3\n";

/// `g` shows what `put` wrote into its local.
fn g_shows(call: &str) -> String {
    format!(
        "fn g(s: text) -> text {{\n  var out: text = \"\"\n  {call}\n  return \"{{out}}\"\n}}\n"
    )
}

#[test]
fn a_fn_filling_an_inout_from_a_parameter_reaches_through_a_chain() {
    let put2 = "fn put2(inout o: text, s: text) {\n  put(&o, s)\n}\n";
    has(
        &format!(
            "{PUT}{put2}{}var W: text = g(\"<{{later}}>\")\n{LATER}",
            g_shows("put2(&out, s)")
        ),
        "D-VAR-NOT-STARTED",
    );
}

#[test]
fn a_record_field_written_through_an_inout_reaches() {
    let src = format!(
        "record R {{ t: text }}\nfn put(inout r: R, s: text) {{\n  r.t = s\n}}\nfn g(s: text) -> text {{\n  var r: R = R(t: \"\")\n  put(&r, s)\n  return \"{{r.t}}\"\n}}\nvar W: text = g(\"<{{later}}>\")\n{LATER}"
    );
    has(&src, "D-VAR-NOT-STARTED");
}

#[test]
fn labeled_arguments_bind_the_inout_and_its_source() {
    has(
        &format!(
            "{PUT}{}var W: text = g(\"<{{later}}>\")\n{LATER}",
            g_shows("put(s: s, o: &out)")
        ),
        "D-VAR-NOT-STARTED",
    );
}

#[test]
fn a_local_filled_through_an_inout_and_passed_to_a_showing_fn_reaches() {
    let src = format!(
        "{PUT}fn show(t: text) -> text {{\n  return \"{{t}}\"\n}}\nfn g(s: text) -> text {{\n  var out: text = \"\"\n  put(&out, s)\n  return show(out)\n}}\nvar W: text = g(\"<{{later}}>\")\n{LATER}"
    );
    has(&src, "D-VAR-NOT-STARTED");
}

#[test]
fn a_parameter_default_passed_through_an_inout_reaches() {
    let src = format!(
        "{PUT}fn g(s: text = \"<{{later}}>\") -> text {{\n  var out: text = \"\"\n  put(&out, s)\n  return \"{{out}}\"\n}}\nvar W: text = g()\n{LATER}"
    );
    has(&src, "D-VAR-NOT-STARTED");
}

#[test]
fn a_scene_field_through_a_chain_of_inouts_is_not_current() {
    let put2 = "fn put2(inout o: text, s: text) {\n  put(&o, s)\n}\n";
    has(
        &format!(
            "{PUT}{put2}{}var W: text = g(\"<{{S.level}}>\")\n",
            g_shows("put2(&out, s)")
        ),
        "D-SCENE-NOT-CURRENT",
    );
}

#[test]
fn a_let_through_a_chain_of_inouts_is_not_constant() {
    let put2 = "fn put2(inout o: text, s: text) {\n  put(&o, s)\n}\n";
    has(
        &format!(
            "var hp: u8 = 3\n{PUT}{put2}{}let W: text = g(\"<{{hp}}>\")\n",
            g_shows("put2(&out, s)")
        ),
        "D-LET-NOT-CONSTANT",
    );
}

/// The inout carries only what the call passes: `g` writes a literal into
/// its local, so its own parameter stays unshown, though another caller
/// passes `put` a parameter.
#[test]
fn an_inout_filled_from_a_literal_carries_no_parameter() {
    let h = "fn h(s: text) -> text {\n  var out: text = \"\"\n  put(&out, s)\n  return out\n}\n";
    clean(&format!(
        "{PUT}{h}fn g(s: text) -> text {{\n  var out: text = \"\"\n  put(&out, \"x\")\n  let y: text = h(s)\n  return \"{{out}}\"\n}}\nvar W: text = g(\"<{{later}}>\")\n{LATER}"
    ));
}

/// A `fn` that writes one parameter into its inout carries only that one.
#[test]
fn an_inout_carries_only_the_parameter_written_into_it() {
    let put = "fn put(inout o: text, s: text, t: text) {\n  o = t\n}\n";
    let g = "fn g(s: text, t: text) -> text {\n  var out: text = \"\"\n  put(&out, s, t)\n  return \"{out}\"\n}\n";
    clean(&format!(
        "{put}{g}var W: text = g(\"<{{later}}>\", \"x\")\n{LATER}"
    ));
    has(
        &format!("{put}{g}var W: text = g(\"x\", \"<{{later}}>\")\n{LATER}"),
        "D-VAR-NOT-STARTED",
    );
}

/// A `proc` with an `inout` text parameter cannot run in an initializer
/// at all.
#[test]
fn a_proc_filling_an_inout_is_refused_in_an_initializer() {
    let src = "var out: text = \"\"\nproc put(inout o: text, s: text) -> u8 {\n  o = s\n  return 1\n}\nvar W: u8 = put(&out, \"<{later}>\")\nvar later: u8 = 3\n";
    has(src, "D-PROC-IN-EXPRESSION");
}

/// A place passed to an `inout` parameter its `fn` shows passes on what
/// it holds.
#[test]
fn a_local_passed_to_an_inout_its_fn_shows_reaches() {
    let src = format!(
        "fn sh(inout o: text) {{\n  o = \"[{{o}}]\"\n}}\nfn g(s: text) -> text {{\n  var out: text = s\n  sh(&out)\n  return out\n}}\nvar W: text = g(\"<{{later}}>\")\n{LATER}"
    );
    has(&src, "D-VAR-NOT-STARTED");
}

/// A call statement passes a parameter on as a call expression does.
#[test]
fn a_call_statement_passing_a_parameter_to_a_showing_fn_reaches() {
    let src = format!(
        "fn sh(t: text) {{\n  var k: text = \"{{t}}\"\n  k = \"\"\n}}\nfn g(s: text) -> text {{\n  sh(s)\n  return \"\"\n}}\nvar W: text = g(\"<{{later}}>\")\n{LATER}"
    );
    has(&src, "D-VAR-NOT-STARTED");
}

/// Returned whole, the template is stored again by the initializer: no
/// hole is read at its start.
#[test]
fn a_parameter_written_through_an_inout_and_returned_whole_is_not_shown() {
    clean(&format!(
        "{PUT}fn g(s: text) -> text {{\n  var out: text = \"\"\n  put(&out, s)\n  return out\n}}\nvar W: text = g(\"<{{later}}>\")\n{LATER}"
    ));
}

/// Red (found by fix133, outside rv133 F1): a parameter's default left
/// out of a call is read as a shown argument only where its own `fn`
/// shows the parameter (template_walk.rs ▸ Walker::passed), so one its
/// `fn` writes into an `inout` place the caller shows escapes; the
/// interpreter stops at power-on ("a value read before it is
/// initialized").
#[test]
#[ignore = "red probe: fix133, a left-out default written through an inout"]
fn a_left_out_default_written_through_an_inout_into_a_shown_local_reads_a_later_var() {
    has(
        "fn put(inout o: text, s: text = \"<{later}>\") {\n  o = s\n}\nfn g() -> text {\n  var out: text = \"\"\n  put(&out)\n  return \"{out}\"\n}\nvar W: text = g()\nvar later: u8 = 3\n",
        "D-VAR-NOT-STARTED",
    );
}

/// Red (found by fix133, not about `inout`): the same through a return:
/// `k` returns its left-out default whole and `g` shows it.
#[test]
#[ignore = "red probe: fix133, a left-out default returned and shown"]
fn a_left_out_default_returned_into_a_shown_local_reads_a_later_var() {
    has(
        "fn k(s: text = \"<{later}>\") -> text {\n  return s\n}\nfn g() -> text {\n  let t: text = k()\n  return \"{t}\"\n}\nvar W: text = g()\nvar later: u8 = 3\n",
        "D-VAR-NOT-STARTED",
    );
}
