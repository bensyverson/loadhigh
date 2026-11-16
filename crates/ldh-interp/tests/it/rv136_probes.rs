//! Review rv136's interpreter probes: the template rules' walk through
//! `inout` parameters (shown_params.rs), checked against power-on.

use ldh_diag::Severity;

use crate::support::{check, input};

const BASE: &str = "scene S {\n  level: u8 = 1\n  loop { yield }\n}\nstart S\n";

/// The checker's error codes for `decls`, and, when it accepts them, what
/// power-on and one tick give.
fn verdict(decls: &str) -> String {
    let files = vec![ldh_syntax::check("t.ldh", &format!("{BASE}{decls}"))];
    let checked = check(&files);
    let errors: Vec<String> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect();
    if !errors.is_empty() {
        return format!("refused: {errors:?}");
    }
    match ldh_interp::trace(&checked, &input(1, &[])) {
        Ok(_) => "accepted, runs".into(),
        Err(e) => format!("accepted, FAULTS: {e:?}"),
    }
}

/// The checker's errors for whole program `src`, or what `ticks` ticks
/// give when it accepts it.
fn verdict_of(src: &str, ticks: u32) -> String {
    let files = vec![ldh_syntax::check("t.ldh", src)];
    let checked = check(&files);
    let errors: Vec<String> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect();
    if !errors.is_empty() {
        return format!("refused: {errors:?}");
    }
    match ldh_interp::trace(&checked, &input(ticks, &[])) {
        Ok(_) => "accepted, runs".into(),
        Err(e) => format!("accepted, FAULTS: {e:?}"),
    }
}

/// Exploration: a scene stores a template naming its own field into a
/// global, by assignment and through a `fn`'s `inout`, then goes to a
/// scene that shows the global.
#[test]
#[ignore = "exploration: rv136"]
fn rv136_explore_scene_store() {
    let assign = "var G: text = \"\"\nscene S2 {\n  lv: u8 = 1\n  G = \"<{S2.lv}>\"\n  goto T\n}\nscene T {\n  let x: text = \"{G}\"\n  loop { yield }\n}\nstart S2\n";
    let inout = "var G: text = \"\"\nfn put(inout o: text, s: text) {\n  o = s\n}\nscene S2 {\n  lv: u8 = 1\n  put(&G, \"<{S2.lv}>\")\n  goto T\n}\nscene T {\n  let x: text = \"{G}\"\n  loop { yield }\n}\nstart S2\n";
    println!("assign: {}", verdict_of(assign, 4));
    println!("inout: {}", verdict_of(inout, 4));
}

/// F1's `fn`s: `put` writes its text parameter into the place passed to
/// its `inout` parameter; `sh` shows its parameter.
const GLOBAL_PUT: &str = "var G: text = \"\"\nfn put(inout o: text, s: text) -> u8 {\n  o = s\n  return 1\n}\nfn sh(t: text) -> text {\n  return \"{t}\"\n}\n";

/// F1: `A`'s initializer stores `"<{later}>"` into the global `G` through
/// `put`'s `inout` parameter; `B`'s shows `G` through `sh`, reading
/// `later` before it starts. The checker accepts; power-on stops.
#[test]
fn rv136_f1_a_template_stored_into_a_global_through_an_inout_then_shown_is_refused() {
    let v = verdict(&format!(
        "{GLOBAL_PUT}var A: u8 = put(&G, \"<{{later}}>\")\nvar B: text = sh(G)\nvar later: u8 = 3\n"
    ));
    assert!(v.contains("D-VAR-NOT-STARTED"), "{v}");
}

/// F1, a global record's field as the place, and the default left out:
/// the same fault.
#[test]
fn rv136_f1_variants_through_a_field_and_a_left_out_default_are_refused() {
    let field = verdict(
        "record R { t: text }\nvar Q: R = R(t: \"\")\nfn put(inout o: text, s: text) -> u8 {\n  o = s\n  return 1\n}\nvar A: u8 = put(&Q.t, \"<{later}>\")\nfn sh(t: text) -> text {\n  return \"{t}\"\n}\nvar B: text = sh(Q.t)\nvar later: u8 = 3\n",
    );
    assert!(field.contains("D-VAR-NOT-STARTED"), "{field}");
    let default = verdict(
        "var G: text = \"\"\nfn put(inout o: text, s: text = \"<{later}>\") -> u8 {\n  o = s\n  return 1\n}\nvar A: u8 = put(&G)\nfn sh(t: text) -> text {\n  return \"{t}\"\n}\nvar B: text = sh(G)\nvar later: u8 = 3\n",
    );
    assert!(default.contains("D-VAR-NOT-STARTED"), "{default}");
}

/// F1 through a default (found by fix136): a record field's default that
/// writes into the global runs at `Q`'s start, so `B` shows the template
/// before `later` starts; and a write followed by a copy of the global.
/// Before the fix both were accepted and power-on stopped.
#[test]
fn rv136_f1_a_default_writing_a_global_and_a_copy_are_refused() {
    let field_default = verdict(&format!(
        "{GLOBAL_PUT}record R {{ n: u8 = put(&G, \"<{{later}}>\") }}\nvar Q: R = R()\nvar B: text = sh(G)\nvar later: u8 = 3\n"
    ));
    assert!(
        field_default.contains("D-VAR-NOT-STARTED"),
        "{field_default}"
    );
    let copy = verdict(&format!(
        "{GLOBAL_PUT}var A: u8 = put(&G, \"<{{later}}>\")\nvar H: text = G\nvar B: text = sh(H)\nvar later: u8 = 3\n"
    ));
    assert!(copy.contains("D-VAR-NOT-STARTED"), "{copy}");
}

/// A copy of the global taken before the write runs: the write does not
/// reach it, so the checker accepts and power-on runs.
#[test]
fn rv136_f1_control_a_copy_before_the_write_runs() {
    let v = verdict(&format!(
        "{GLOBAL_PUT}var H: text = G\nvar A: u8 = put(&G, \"<{{later}}>\")\nvar B: text = sh(H)\nvar later: u8 = 3\n"
    ));
    assert_eq!(v, "accepted, runs");
}

/// F1's control: `later` started before `B`, accepted and runs.
#[test]
fn rv136_f1_control_later_started_before_the_show_runs() {
    let v = verdict(&format!(
        "{GLOBAL_PUT}var A: u8 = put(&G, \"<{{later}}>\")\nvar later: u8 = 3\nvar B: text = sh(G)\n"
    ));
    assert_eq!(v, "accepted, runs");
}

/// Exploration: every candidate's verdict, printed.
#[test]
#[ignore = "exploration: rv136"]
fn rv136_explore() {
    let later = "var later: u8 = 3\n";
    let put = "fn put(inout o: text, s: text) {\n  o = s\n}\n";
    let cases: Vec<(&str, String)> = vec![
        (
            "inout into a global at top level, then shown",
            format!(
                "var G: text = \"\"\nfn put(inout o: text, s: text) -> u8 {{\n  o = s\n  return 1\n}}\nvar A: u8 = put(&G, \"<{{later}}>\")\nfn sh(t: text) -> text {{\n  return \"{{t}}\"\n}}\nvar B: text = sh(G)\n{later}"
            ),
        ),
        (
            "control: inout into a global, later started before B",
            "var G: text = \"\"\nfn put(inout o: text, s: text) -> u8 {\n  o = s\n  return 1\n}\nvar A: u8 = put(&G, \"<{later}>\")\nvar later: u8 = 3\nfn sh(t: text) -> text {\n  return \"{t}\"\n}\nvar B: text = sh(G)\n".to_string(),
        ),
        (
            "inout into a global, scene field",
            "var G: text = \"\"\nfn put(inout o: text, s: text) -> u8 {\n  o = s\n  return 1\n}\nvar A: u8 = put(&G, \"<{S.level}>\")\nfn sh(t: text) -> text {\n  return \"{t}\"\n}\nvar B: text = sh(G)\n".to_string(),
        ),
        (
            "inout into a global, let not constant",
            "var hp: u8 = 3\nvar G: text = \"\"\nfn put(inout o: text, s: text) -> u8 {\n  o = s\n  return 1\n}\nvar A: u8 = put(&G, \"<{hp}>\")\nfn sh(t: text) -> text {\n  return \"{t}\"\n}\nlet B: text = sh(G)\n".to_string(),
        ),
        (
            "inout into a global, a body shows it at the first tick: runs",
            "var G: text = \"\"\nfn put(inout o: text, s: text) -> u8 {\n  o = s\n  return 1\n}\nvar A: u8 = put(&G, \"<{later}>\")\nvar later: u8 = 3\n".to_string(),
        ),
        (
            "fn assigns a global",
            "var G: text = \"\"\nfn f(s: text) -> u8 {\n  G = s\n  return 1\n}\nvar A: u8 = f(\"<{later}>\")\nfn sh(t: text) -> text {\n  return \"{t}\"\n}\nvar B: text = sh(G)\nvar later: u8 = 3\n".to_string(),
        ),
        (
            "inout into a global, default left out at top level",
            "var G: text = \"\"\nfn put(inout o: text, s: text = \"<{later}>\") -> u8 {\n  o = s\n  return 1\n}\nvar A: u8 = put(&G)\nfn sh(t: text) -> text {\n  return \"{t}\"\n}\nvar B: text = sh(G)\nvar later: u8 = 3\n".to_string(),
        ),
        (
            "inout into a global record field at top level",
            "record R { t: text }\nvar Q: R = R(t: \"\")\nfn put(inout o: text, s: text) -> u8 {\n  o = s\n  return 1\n}\nvar A: u8 = put(&Q.t, \"<{later}>\")\nfn sh(t: text) -> text {\n  return \"{t}\"\n}\nvar B: text = sh(Q.t)\nvar later: u8 = 3\n".to_string(),
        ),
        (
            "inout into a global shown by the same initializer's fn",
            "var G: text = \"\"\nfn put(inout o: text, s: text) -> u8 {\n  o = s\n  return 1\n}\nfn sh(t: text) -> text {\n  return \"{t}\"\n}\nfn both(s: text) -> text {\n  return sh(s)\n}\nvar A: u8 = put(&G, \"<{later}>\")\nvar B: text = both(G)\nvar later: u8 = 3\n".to_string(),
        ),
        (
            "scene T assigns G a template naming S, then stores it shown",
            "var G: text = \"\"\nscene T {\n  G = \"<{S.level}>\"\n  let x: text = \"{G}\"\n  loop { yield }\n}\n".to_string(),
        ),
        (
            "scene T puts into G a template naming S through a fn inout",
            "var G: text = \"\"\nfn put(inout o: text, s: text) {\n  o = s\n}\nscene T {\n  put(&G, \"<{S.level}>\")\n  let x: text = \"{G}\"\n  loop { yield }\n}\n".to_string(),
        ),
        (
            "text equality in a fn",
            format!(
                "fn g(s: text) -> bool {{\n  return s == \"x\"\n}}\nvar W: bool = g(\"<{{later}}>\")\n{later}"
            ),
        ),
        (
            "inout array element",
            format!(
                "fn put(inout a: text[2], s: text) {{\n  a[0] = s\n}}\nfn g(s: text) -> text {{\n  var arr: text[2] = [\"\", \"\"]\n  put(&arr, s)\n  return \"{{arr[0]}}\"\n}}\nvar W: text = g(\"<{{later}}>\")\n{later}"
            ),
        ),
        (
            "inout in a loop",
            format!(
                "{put}fn g(s: text) -> text {{\n  var out: text = \"\"\n  var b: text = \"\"\n  repeat 2 {{\n    b = \"{{out}}\"\n    put(&out, s)\n  }}\n  return b\n}}\nvar W: text = g(\"<{{later}}>\")\n{later}"
            ),
        ),
        (
            "inout into a record field via a local",
            format!(
                "record R {{ t: text }}\n{put}fn g(s: text) -> text {{\n  var r: R = R(t: \"\")\n  put(&r.t, s)\n  return \"{{r.t}}\"\n}}\nvar W: text = g(\"<{{later}}>\")\n{later}"
            ),
        ),
        (
            "inout swapped between two inouts",
            format!(
                "fn sw(inout a: text, inout b: text) {{\n  a = b\n}}\nfn g(s: text) -> text {{\n  var x: text = \"\"\n  var y: text = s\n  sw(&x, &y)\n  return \"{{x}}\"\n}}\nvar W: text = g(\"<{{later}}>\")\n{later}"
            ),
        ),
        (
            "inout via an optional and ??",
            format!(
                "fn put(inout o: text?, s: text) {{\n  o = s\n}}\nfn g(s: text) -> text {{\n  var out: text? = none\n  put(&out, s)\n  let t: text = out ?? \"\"\n  return \"{{t}}\"\n}}\nvar W: text = g(\"<{{later}}>\")\n{later}"
            ),
        ),
        (
            "inout through three levels, shown at the top",
            format!(
                "{put}fn p2(inout o: text, s: text) {{\n  put(&o, s)\n}}\nfn p3(inout o: text, s: text) {{\n  p2(&o, s)\n}}\nfn g(s: text) -> text {{\n  var out: text = \"\"\n  p3(&out, s)\n  return \"{{out}}\"\n}}\nvar W: text = g(\"<{{later}}>\")\n{later}"
            ),
        ),
        (
            "inout callee defined before, filled by a later fn",
            format!(
                "fn g(s: text) -> text {{\n  var out: text = \"\"\n  p2(&out, s)\n  return \"{{out}}\"\n}}\nfn p2(inout o: text, s: text) {{\n  var t: text = \"\"\n  put(&t, s)\n  o = t\n}}\n{put}var W: text = g(\"<{{later}}>\")\n{later}"
            ),
        ),
        (
            "inout callee recursion",
            format!(
                "fn p(inout o: text, s: text, n: u8) {{\n  if n == 0 {{\n    o = s\n    return\n  }}\n  p(&o, s, n - 1)\n}}\nfn g(s: text) -> text {{\n  var out: text = \"\"\n  p(&out, s, 2)\n  return \"{{out}}\"\n}}\nvar W: text = g(\"<{{later}}>\")\n{later}"
            ),
        ),
        (
            "inout filled from another param of the callee by the outer caller",
            format!(
                "fn put(inout o: text, s: text) {{\n  o = s\n}}\nfn h(inout o: text, s: text) {{\n  put(&o, s)\n}}\nfn g(s: text) -> text {{\n  var a: text = \"\"\n  h(&a, s)\n  var b: text = \"\"\n  put(&b, a)\n  return \"{{b}}\"\n}}\nvar W: text = g(\"<{{later}}>\")\n{later}"
            ),
        ),
        (
            "shadowed local passed as inout",
            format!(
                "{put}fn g(s: text) -> text {{\n  var out: text = \"\"\n  if true {{\n    var out: text = \"\"\n    put(&out, s)\n    return \"{{out}}\"\n  }}\n  return out\n}}\nvar W: text = g(\"<{{later}}>\")\n{later}"
            ),
        ),
        (
            "for binder filled through inout array",
            format!(
                "fn put(inout a: text[2], s: text) {{\n  a[1] = s\n}}\nfn g(s: text) -> text {{\n  var arr: text[2] = [\"\", \"\"]\n  put(&arr, s)\n  var out: text = \"\"\n  for t in arr {{\n    out = \"{{t}}\"\n  }}\n  return out\n}}\nvar W: text = g(\"<{{later}}>\")\n{later}"
            ),
        ),
        (
            "let constant through an inout of a local only",
            "var hp: u8 = 3\nfn put(inout o: text, s: text) {\n  o = s\n}\nfn g(s: text) -> text {\n  var out: text = \"\"\n  put(&out, s)\n  return \"{out}\"\n}\nlet W: text = g(\"<{hp}>\")\n".to_string(),
        ),
        (
            "scene field in a table row via inout",
            format!(
                "{put}fn g(s: text) -> text {{\n  var out: text = \"\"\n  put(&out, s)\n  return \"{{out}}\"\n}}\nrecord L {{ t: text }}\ntable ls: L (t) {{\n  A: g(\"<{{S.level}}>\")\n}}\n"
            ),
        ),
        (
            "record default holding a call through inout",
            format!(
                "{put}fn g(s: text) -> text {{\n  var out: text = \"\"\n  put(&out, s)\n  return \"{{out}}\"\n}}\nrecord R {{ t: text = g(\"<{{later}}>\") }}\nvar W: R = R()\n{later}"
            ),
        ),
        (
            "fn param default calling a showing fn through inout",
            format!(
                "{put}fn g(s: text) -> text {{\n  var out: text = \"\"\n  put(&out, s)\n  return \"{{out}}\"\n}}\nfn k(t: text = g(\"<{{later}}>\")) -> text {{\n  return t\n}}\nvar W: text = k()\n{later}"
            ),
        ),
        (
            "clean: inout returned whole",
            format!(
                "{put}fn g(s: text) -> text {{\n  var out: text = \"\"\n  put(&out, s)\n  return out\n}}\nvar W: text = g(\"<{{later}}>\")\n{later}"
            ),
        ),
        (
            "clean: inout written after later started",
            format!(
                "{later}{put}fn g(s: text) -> text {{\n  var out: text = \"\"\n  put(&out, s)\n  return \"{{out}}\"\n}}\nvar W: text = g(\"<{{later}}>\")\n"
            ),
        ),
    ];
    for (name, src) in cases {
        println!("{name}: {}", verdict(&src));
    }
}
