//! A template written into a top-level `var` (or its field) through an
//! `inout` parameter by a top-level initializer's call, or by a default,
//! is what the `var` holds from then on (global_writes.rs; review rv136
//! F1): a later initializer that shows the `var` reads the template's
//! holes, in declaration order.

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

const G: &str = "var G: text = \"\"\n";
const PUT: &str = "fn put(inout o: text, s: text) -> u8 {\n  o = s\n  return 1\n}\n";
const SH: &str = "fn sh(t: text) -> text {\n  return \"{t}\"\n}\n";
const LATER: &str = "var later: u8 = 3\n";

/// The template is the `var`'s from the write on: `B`, declared before
/// the write, shows the `var`'s own initializer's.
#[test]
fn a_show_declared_before_the_write_reads_the_vars_own_template() {
    clean(&format!(
        "{G}{PUT}{SH}var B: text = sh(G)\nvar A: u8 = put(&G, \"<{{later}}>\")\n{LATER}"
    ));
}

/// Written through a chain of `fn`s passing the `inout` on.
#[test]
fn a_write_through_a_chain_of_inouts_reaches() {
    has(
        &format!(
            "{G}{PUT}{SH}fn put2(inout o: text, s: text) -> u8 {{\n  return put(&o, s)\n}}\nvar A: u8 = put2(&G, \"<{{later}}>\")\nvar B: text = sh(G)\n{LATER}"
        ),
        "D-VAR-NOT-STARTED",
    );
}

/// Shown through a chain of `fn`s, each passing its parameter on.
#[test]
fn a_write_shown_through_a_chain_of_fns_reaches() {
    has(
        &format!(
            "{G}{PUT}{SH}fn both(s: text) -> text {{\n  return sh(s)\n}}\nvar A: u8 = put(&G, \"<{{later}}>\")\nvar B: text = both(G)\n{LATER}"
        ),
        "D-VAR-NOT-STARTED",
    );
}

/// Written into a global record's field.
#[test]
fn a_write_into_a_global_records_field_reaches() {
    has(
        &format!(
            "record R {{ t: text }}\nvar Q: R = R(t: \"\")\n{PUT}{SH}var A: u8 = put(&Q.t, \"<{{later}}>\")\nvar B: text = sh(Q.t)\n{LATER}"
        ),
        "D-VAR-NOT-STARTED",
    );
}

/// Written from the source parameter's default, left out.
#[test]
fn a_left_out_default_written_into_a_global_reaches() {
    has(
        &format!(
            "{G}fn put(inout o: text, s: text = \"<{{later}}>\") -> u8 {{\n  o = s\n  return 1\n}}\n{SH}var A: u8 = put(&G)\nvar B: text = sh(G)\n{LATER}"
        ),
        "D-VAR-NOT-STARTED",
    );
}

/// A `var` that copies the written one after the write holds the
/// template; one that copies it before holds the old one.
#[test]
fn a_copy_after_the_write_holds_it_and_a_copy_before_does_not() {
    has(
        &format!(
            "{G}{PUT}{SH}var A: u8 = put(&G, \"<{{later}}>\")\nvar H: text = G\nvar B: text = sh(H)\n{LATER}"
        ),
        "D-VAR-NOT-STARTED",
    );
    clean(&format!(
        "{G}{PUT}{SH}var H: text = G\nvar A: u8 = put(&G, \"<{{later}}>\")\nvar B: text = sh(H)\n{LATER}"
    ));
}

/// Within one initializer, a show after the write's call reads it, one
/// before does not.
#[test]
fn within_one_initializer_the_write_counts_from_its_call_on() {
    let pick = "fn pick(n: u8, t: text) -> text {\n  return t\n}\nfn first(t: text, n: u8) -> text {\n  return t\n}\n";
    has(
        &format!("{G}{PUT}{SH}{pick}var B: text = pick(put(&G, \"<{{later}}>\"), sh(G))\n{LATER}"),
        "D-VAR-NOT-STARTED",
    );
    clean(&format!(
        "{G}{PUT}{SH}{pick}var B: text = first(sh(G), put(&G, \"<{{later}}>\"))\n{LATER}"
    ));
}

/// A second write keeps the first's template among what the `var` may
/// hold, since a `fn` may write its `inout` or not.
#[test]
fn a_later_write_keeps_the_earlier_template() {
    has(
        &format!(
            "{G}{PUT}{SH}var A: u8 = put(&G, \"<{{later}}>\")\nvar A2: u8 = put(&G, \"plain\")\nvar B: text = sh(G)\n{LATER}"
        ),
        "D-VAR-NOT-STARTED",
    );
}

/// A `fn` that reads the global may run anywhere, so it reads every
/// template written into it.
#[test]
fn a_fn_reading_the_global_reads_what_was_written() {
    has(
        &format!(
            "{G}{PUT}fn rd() -> text {{\n  return \"{{G}}\"\n}}\nvar A: u8 = put(&G, \"<{{later}}>\")\nvar B: text = rd()\n{LATER}"
        ),
        "D-VAR-NOT-STARTED",
    );
}

/// `inout` both ways: the place passed to the source holds a template,
/// which the call writes into the other.
#[test]
fn a_global_written_from_another_globals_place_reaches_its_template() {
    has(
        &format!(
            "{G}var H: text = \"<{{later}}>\"\nfn sw(inout a: text, inout b: text) -> u8 {{\n  a = b\n  return 1\n}}\n{SH}var A: u8 = sw(&G, &H)\nvar B: text = sh(G)\n{LATER}"
        ),
        "D-VAR-NOT-STARTED",
    );
}

/// A record's field default that writes into a global runs where a
/// construction leaves it out; a show of the global reads the template.
#[test]
fn a_field_default_writing_a_global_reaches() {
    has(
        &format!(
            "{G}{PUT}{SH}record R {{ n: u8 = put(&G, \"<{{later}}>\") }}\nvar Q: R = R()\nvar B: text = sh(G)\n{LATER}"
        ),
        "D-VAR-NOT-STARTED",
    );
}

/// A parameter's default that writes into a global, the same.
#[test]
fn a_parameter_default_writing_a_global_reaches() {
    has(
        &format!(
            "{G}{PUT}{SH}fn k(n: u8 = put(&G, \"<{{later}}>\")) -> u8 {{\n  return n\n}}\nvar Q: u8 = k()\nvar B: text = sh(G)\n{LATER}"
        ),
        "D-VAR-NOT-STARTED",
    );
}

/// A scene's field written into a global at power-on: an initializer
/// that shows it then names it with no scene current.
#[test]
fn a_scene_field_written_into_a_global_and_shown_at_power_on_is_not_current() {
    has(
        &format!("{G}{PUT}{SH}var A: u8 = put(&G, \"<{{S.level}}>\")\nvar B: text = sh(G)\n"),
        "D-SCENE-NOT-CURRENT",
    );
}

/// The same template shown by another scene's body names a field of a
/// scene that is not current there.
#[test]
fn a_scene_field_written_into_a_global_and_shown_by_another_scene_is_not_current() {
    has(
        &format!(
            "{G}{PUT}var A: u8 = put(&G, \"<{{S.level}}>\")\nscene T {{\n  let x: text = \"{{G}}\"\n  loop {{ yield }}\n}}\n"
        ),
        "D-SCENE-NOT-CURRENT",
    );
}

/// Shown by its own scene, the field is current: clean.
#[test]
fn a_scene_field_written_into_a_global_and_shown_by_its_scene_is_clean() {
    let src = format!(
        "scene S {{\n  level: u8 = 1\n  let x: text = \"{{G}}\"\n  loop {{ yield }}\n}}\nstart S\n{G}{PUT}var A: u8 = put(&G, \"<{{S.level}}>\")\n"
    );
    let e: Vec<String> = diags_files(&[("t.ldh", &src)])
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect();
    assert_eq!(e, Vec::<String>::new());
}

/// A `let` cannot read the `var` at all: D-LET-NOT-CONSTANT, as before.
#[test]
fn a_let_showing_the_written_global_is_not_constant() {
    has(
        &format!(
            "var hp: u8 = 3\n{G}{PUT}{SH}var A: u8 = put(&G, \"<{{hp}}>\")\nlet B: text = sh(G)\n"
        ),
        "D-LET-NOT-CONSTANT",
    );
}

/// A `fn` cannot write the global itself (rv136's explorations): its
/// assignment is D-FN-IMPURE, so no template reaches the global that way.
#[test]
fn a_fn_assigning_the_global_is_impure() {
    has(
        &format!(
            "{G}fn f(s: text) -> u8 {{\n  G = s\n  return 1\n}}\nvar A: u8 = f(\"<{{later}}>\")\n{SH}var B: text = sh(G)\n{LATER}"
        ),
        "D-FN-IMPURE",
    );
}

fn millis(decls: &str) -> u128 {
    let parses = [ldh_syntax::check("t.ldh", &format!("{BASE}{decls}"))];
    let start = std::time::Instant::now();
    let _ = ldh_check::check(&parses);
    start.elapsed().as_millis()
}

/// `n` writes into one `var`, then `n` shows of it, `later` started
/// first: clean.
fn many_writes_and_shows(n: usize) -> String {
    let mut s = format!("{LATER}{G}{PUT}{SH}");
    for i in 0..n {
        s.push_str(&format!("var A{i}: u8 = put(&G, \"<{{later}}>\")\n"));
    }
    for i in 0..n {
        s.push_str(&format!("var B{i}: text = sh(G)\n"));
    }
    s
}

/// `n` writes into one `var`, then one show of it, `later` started last:
/// one refusal, at the end of the chain of writes.
fn many_writes_one_show(n: usize) -> String {
    let mut s = format!("{G}{PUT}{SH}");
    for i in 0..n {
        s.push_str(&format!("var A{i}: u8 = put(&G, \"<{{later}}>\")\n"));
    }
    s.push_str(&format!("var B: text = sh(G)\n{LATER}"));
    s
}

/// `n` `var`s, each written once and shown once, `later` started last:
/// `n` refusals, each through one write.
fn many_vars_each_written(n: usize) -> String {
    let mut s = format!("{PUT}{SH}");
    for i in 0..n {
        s.push_str(&format!(
            "var G{i}: text = \"\"\nvar A{i}: u8 = put(&G{i}, \"<{{later}}>\")\nvar B{i}: text = sh(G{i})\n"
        ));
    }
    s.push_str(LATER);
    s
}

/// `n` writes of a scene's field into one `var`, shown once at power-on.
fn many_scene_field_writes(n: usize) -> String {
    let mut s = format!("{G}{PUT}{SH}");
    for i in 0..n {
        s.push_str(&format!("var A{i}: u8 = put(&G, \"<{{S.level}}>\")\n"));
    }
    s.push_str("var B: text = sh(G)\n");
    s
}

/// A shape's name and the program of a size.
type Shape = (&'static str, fn(usize) -> String);

/// Each shape at 500 and at 2000 checks within eight times the time.
#[test]
#[ignore = "pre-release: linearity"]
fn prerelease_timing_writes_into_globals_are_linear() {
    clean(&many_writes_and_shows(3));
    has(&many_writes_one_show(3), "D-VAR-NOT-STARTED");
    has(&many_vars_each_written(3), "D-VAR-NOT-STARTED");
    has(&many_scene_field_writes(3), "D-SCENE-NOT-CURRENT");
    let shapes: [Shape; 4] = [
        ("many writes and shows", many_writes_and_shows),
        ("many writes, one show", many_writes_one_show),
        ("many vars each written", many_vars_each_written),
        ("many scene field writes", many_scene_field_writes),
    ];
    for (name, make) in shapes {
        let small = millis(&make(500)).max(20);
        let big = millis(&make(2000));
        eprintln!("{name}: 500: {small} ms, 2000: {big} ms");
        assert!(big <= small * 8, "{name}: 500: {small} ms, 2000: {big} ms");
    }
}
