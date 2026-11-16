//! Review rv133's interpreter probes: D-VAR-NOT-STARTED's walk through
//! template_walk.rs and shown_params.rs, checked against power-on.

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

/// F1's `fn`s: `put` writes its text parameter through an `inout`
/// parameter into the caller's local, which `g` then shows in a hole, so
/// `g` copies the glyphs of the template passed to `s` as it runs.
const PUT: &str = "fn put(inout o: text, s: text) {\n  o = s\n}\nfn g(s: text) -> text {\n  var out: text = \"\"\n  put(&out, s)\n  return \"{out}\"\n}\n";

/// F1, D-VAR-NOT-STARTED: the start of `W` reads `later` through `put`'s
/// `inout` parameter, where power-on would stop ("a value read before it
/// is initialized").
#[test]
fn rv133_f1_a_parameter_written_through_an_inout_into_a_shown_local_reads_a_later_var() {
    let v = verdict(&format!(
        "{PUT}var W: text = g(\"<{{later}}>\")\nvar later: u8 = 3\n"
    ));
    assert!(v.contains("D-VAR-NOT-STARTED"), "{v}");
}

/// F1, D-SCENE-NOT-CURRENT: the same route naming a scene's field at
/// power-on, where no scene is current.
#[test]
fn rv133_f1_a_parameter_written_through_an_inout_names_a_scene_field_at_power_on() {
    let v = verdict(&format!("{PUT}var W: text = g(\"<{{S.level}}>\")\n"));
    assert!(v.contains("D-SCENE-NOT-CURRENT"), "{v}");
}

/// F1, D-LET-NOT-CONSTANT: a `let` evaluated at compile time copies the
/// glyphs of `{hp}`, a `var`.
#[test]
fn rv133_f1_a_let_copying_a_var_through_an_inout_is_not_constant() {
    let v = verdict(&format!(
        "var hp: u8 = 3\n{PUT}let W: text = g(\"<{{hp}}>\")\n"
    ));
    let files = vec![ldh_syntax::check(
        "t.ldh",
        &format!("{BASE}var hp: u8 = 3\n{PUT}let W: text = g(\"<{{hp}}>\")\n"),
    )];
    let checked = check(&files);
    let faults: Vec<String> = ldh_interp::constant_faults(&checked)
        .iter()
        .map(|d| d.message.clone())
        .collect();
    assert!(
        v.contains("D-LET-NOT-CONSTANT"),
        "{v}; constant faults: {faults:?}"
    );
}

/// Question 726 (a): a left-out text default returned whole and shown by
/// the body that called it, which power-on would stop on; and the same
/// default stored by one initializer and shown by a later one (found by
/// fix136).
#[test]
fn q726_a_left_out_text_default_shown_by_its_caller_or_a_later_initializer_is_refused() {
    let k = "fn k(s: text = \"<{later}>\") -> text {\n  return s\n}\n";
    let returned = verdict(&format!(
        "{k}fn g() -> text {{\n  let t: text = k()\n  return \"{{t}}\"\n}}\nvar W: text = g()\nvar later: u8 = 3\n"
    ));
    assert!(returned.contains("D-VAR-NOT-STARTED"), "{returned}");
    let stored = verdict(&format!(
        "{k}var W: text = k()\nfn sh(t: text) -> text {{\n  return \"{{t}}\"\n}}\nvar B: text = sh(W)\nvar later: u8 = 3\n"
    ));
    assert!(stored.contains("D-VAR-NOT-STARTED"), "{stored}");
}

/// Exploration: every candidate's verdict, printed.
#[test]
#[ignore = "exploration: rv133"]
fn rv133_explore() {
    let show = "fn g(s: text) -> text {\n  return \"{s}\"\n}\n";
    let later = "var later: u8 = 3\n";
    let cases: Vec<(&str, String)> = vec![
        (
            "baseline",
            format!("{show}var W: text = g(\"<{{later}}>\")\n{later}"),
        ),
        (
            "labeled",
            format!(
                "fn g(k: u8, s: text) -> text {{\n  return \"{{s}}\"\n}}\nvar W: text = g(s: \"<{{later}}>\", k: 1)\n{later}"
            ),
        ),
        (
            "if-let binder",
            format!(
                "fn g(o: text?) -> text {{\n  if let t = o {{\n    return \"{{t}}\"\n  }}\n  return \"\"\n}}\nvar W: text = g(\"<{{later}}>\")\n{later}"
            ),
        ),
        (
            "unwrap clause",
            format!(
                "fn g(o: text?) -> text {{\n  if let o {{\n    return \"{{o}}\"\n  }}\n  return \"\"\n}}\nvar W: text = g(\"<{{later}}>\")\n{later}"
            ),
        ),
        (
            "record field shown",
            format!(
                "record R {{ t: text }}\nfn g(r: R) -> text {{\n  return \"{{r.t}}\"\n}}\nvar W: text = g(R(t: \"<{{later}}>\"))\n{later}"
            ),
        ),
        (
            "record default in arg",
            format!(
                "record R {{ t: text = \"<{{later}}>\" }}\nfn g(r: R) -> text {{\n  return \"{{r.t}}\"\n}}\nvar W: text = g(R())\n{later}"
            ),
        ),
        (
            "table row",
            format!(
                "record L {{ t: text }}\ntable ls: L (t) {{\n  A: \"<{{later}}>\"\n}}\n{show}var W: text = g(ls.A.t)\n{later}"
            ),
        ),
        (
            "table index",
            format!(
                "record L {{ t: text }}\ntable ls: L (t) {{\n  A: \"<{{later}}>\"\n}}\n{show}var W: text = g(ls[0].t)\n{later}"
            ),
        ),
        (
            "local then nested block",
            format!(
                "fn g(s: text) -> text {{\n  let t: text = s\n  if true {{\n    let u: text = t\n    return \"{{u}}\"\n  }}\n  return \"\"\n}}\nvar W: text = g(\"<{{later}}>\")\n{later}"
            ),
        ),
        (
            "let-else binder",
            format!(
                "fn g(o: text?) -> text {{\n  let t = o else {{\n    return \"\"\n  }}\n  return \"{{t}}\"\n}}\nvar W: text = g(\"<{{later}}>\")\n{later}"
            ),
        ),
        (
            "var reassigned in loop",
            format!(
                "fn g(s: text) -> text {{\n  var a: text = \"\"\n  var b: text = \"\"\n  repeat 2 {{\n    b = \"{{a}}\"\n    a = s\n  }}\n  return b\n}}\nvar W: text = g(\"<{{later}}>\")\n{later}"
            ),
        ),
        (
            "default holds template, chain",
            format!(
                "fn k(s: text = \"<{{later}}>\") -> text {{\n  return g(s)\n}}\n{show}var W: text = k()\n{later}"
            ),
        ),
        (
            "mutual recursion",
            format!(
                "fn a(s: text, n: u8) -> text {{\n  if n == 0 {{\n    return \"{{s}}\"\n  }}\n  return b(s, n - 1)\n}}\nfn b(s: text, n: u8) -> text {{\n  return a(s, n)\n}}\nvar W: text = b(\"<{{later}}>\", 1)\n{later}"
            ),
        ),
        (
            "payload default no init",
            format!("union U {{ A(t: text = g(\"<{{later}}>\")), B }}\n{show}var W: U\n{later}"),
        ),
        (
            "match arm binder",
            format!(
                "union M {{ A(s: text), B }}\nfn g(m: M) -> text {{\n  match m {{\n    .A(t) => {{ return \"{{t}}\" }}\n    .B => {{ return \"\" }}\n  }}\n}}\nvar W: text = g(M.A(s: \"<{{later}}>\"))\n{later}"
            ),
        ),
        (
            "for over array param",
            format!(
                "fn g(a: text[2]) -> text {{\n  var out: text = \"\"\n  for t in a {{\n    out = \"{{t}}\"\n  }}\n  return out\n}}\nvar W: text = g([\"<{{later}}>\", \"x\"])\n{later}"
            ),
        ),
        (
            "while loop local",
            format!(
                "fn g(s: text) -> text {{\n  var out: text = \"\"\n  var i: u8 = 0\n  while i < 1 {{\n    let t: text = s\n    out = \"{{t}}\"\n    i += 1\n  }}\n  return out\n}}\nvar W: text = g(\"<{{later}}>\")\n{later}"
            ),
        ),
        (
            "inout fn fills a local",
            format!(
                "fn put(o: inout text, s: text) {{\n  o = s\n}}\nfn g(s: text) -> text {{\n  var out: text = \"\"\n  put(&out, s)\n  return \"{{out}}\"\n}}\nvar W: text = g(\"<{{later}}>\")\n{later}"
            ),
        ),
        (
            "inout fn fills a local, keyword first",
            format!(
                "fn put(inout o: text, s: text) {{\n  o = s\n}}\nfn g(s: text) -> text {{\n  var out: text = \"\"\n  put(&out, s)\n  return \"{{out}}\"\n}}\nvar W: text = g(\"<{{later}}>\")\n{later}"
            ),
        ),
        (
            "param default reads var, left out in fn",
            format!(
                "fn k(n: u8 = later) -> u8 {{\n  return n\n}}\nfn h() -> u8 {{\n  return k()\n}}\nvar W: u8 = h()\n{later}"
            ),
        ),
        (
            "param default reads var, labeled skip",
            format!(
                "fn k(a: u8 = 1, n: u8 = later) -> u8 {{\n  return n\n}}\nvar W: u8 = k(a: 2)\n{later}"
            ),
        ),
        (
            "record default reads var in fn",
            format!(
                "record R {{ n: u8 = later }}\nfn h() -> u8 {{\n  return R().n\n}}\nvar W: u8 = h()\n{later}"
            ),
        ),
        (
            "table column default reads template, fn shows",
            format!(
                "record L {{ t: text = \"<{{later}}>\", n: u8 }}\ntable ls: L (n) {{\n  A: 1\n}}\n{show}var W: text = g(ls.A.t)\n{later}"
            ),
        ),
        (
            "global var record default template, fn shows",
            format!(
                "record R {{ t: text = \"<{{later}}>\" }}\nvar Q: R\nfn f() -> text {{\n  return \"{{Q.t}}\"\n}}\nvar W: text = f()\n{later}"
            ),
        ),
        (
            "nested fn arg in a shown arg",
            format!(
                "fn id(s: text) -> text {{\n  return s\n}}\n{show}var W: text = g(id(\"<{{later}}>\"))\n{later}"
            ),
        ),
        (
            "inout into record field",
            format!(
                "record R {{ t: text }}\nfn put(inout r: R, s: text) {{\n  r.t = s\n}}\nfn g(s: text) -> text {{\n  var r: R = R(t: \"\")\n  put(&r, s)\n  return \"{{r.t}}\"\n}}\nvar W: text = g(\"<{{later}}>\")\n{later}"
            ),
        ),
        (
            "guard else reads",
            format!(
                "fn g(s: text, o: u8?) -> text {{\n  guard let n = o else {{\n    return \"{{s}}\"\n  }}\n  return \"\"\n}}\nvar W: text = g(\"<{{later}}>\", none)\n{later}"
            ),
        ),
    ];
    for src in [
        "var hp: u8 = 3\nfn g(s: text) -> text {\n  return \"{s}\"\n}\nlet W: text = g(\"<{hp}>\")\n",
        "var hp: u8 = 3\nlet W: text = \"<{hp}>\"\nfn g() -> text {\n  return \"{W}\"\n}\nlet X: text = g()\n",
    ] {
        let files = vec![ldh_syntax::check("t.ldh", &format!("{BASE}{src}"))];
        let checked = check(&files);
        let faults: Vec<String> = ldh_interp::constant_faults(&checked)
            .iter()
            .map(|d| d.message.clone())
            .collect();
        eprintln!(
            "== const faults {}: {faults:?}",
            checked.runnable().is_some()
        );
    }
    for (name, src) in &cases {
        eprintln!("== {name}: {}", verdict(src));
        // The same through D-LET-NOT-CONSTANT and D-SCENE-NOT-CURRENT.
        let as_let = format!(
            "var hp: u8 = 3\n{}",
            src.replace("var W", "let W")
                .replace("{later}", "{hp}")
                .replace(later, "")
        );
        eprintln!("   let: {}", verdict(&as_let));
        let as_scene = src.replace("{later}", "{S.level}").replace(later, "");
        eprintln!("   scene: {}", verdict(&as_scene));
    }
}
