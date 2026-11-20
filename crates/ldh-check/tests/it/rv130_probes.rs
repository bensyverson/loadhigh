//! Review rv130's probes: shown_params.rs and D-LET-NOT-CONSTANT /
//! D-SCENE-NOT-CURRENT through `fn` parameters (d3a63902, a8b45188), and
//! the say length limit (cbd5ce96).

use ldh_diag::Severity;

use super::rv101_probes::diags_files;

const BASE: &str = "scene S {\n  level: u8 = 1\n  loop { yield }\n}\nstart S\n";
const HP: &str = "var hp: u8 = 3\nlet V: text = \"{hp}\"\n";

/// Each error as `CODE: message`.
fn errors(decls: &str) -> Vec<String> {
    diags_files(&[("t.ldh", &format!("{BASE}{decls}"))])
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect()
}

/// Locals are matched by name across the whole body: a `t` copied from
/// the parameter in one block and a different `t` shown in a sibling
/// block make the parameter count as shown, though it never reaches a
/// hole (question 655: such a parameter reads no hole).
#[test]
fn a_local_of_the_same_name_in_a_sibling_block_does_not_show_the_parameter() {
    let src = format!(
        "{HP}fn g(s: text, k: u8) -> text {{\n  if k == 0 {{\n    let t: text = s\n    return t\n  }}\n  let t: text = \"z\"\n  return \"{{t}}\"\n}}\nlet T: text = g(V, 1)\n"
    );
    assert_eq!(errors(&src), Vec::<String>::new());
}

/// A `fn` whose parameter's default is a stored template it shows: a
/// `let` that leaves the argument out reads the template's holes at
/// compile time; one that passes a constant argument runs no default.
#[test]
fn a_parameter_default_holding_a_template_counts_only_when_left_out() {
    let k = "fn k(s: text = V) -> text {\n  return \"{s}\"\n}\n";
    let left_out = format!("{HP}{k}let T: text = k()\n");
    let e = errors(&left_out);
    assert!(
        e.iter().any(|d| d.starts_with("D-LET-NOT-CONSTANT")),
        "{e:#?}"
    );
}

#[test]
fn a_parameter_default_not_run_is_not_read() {
    let k = "fn k(s: text = V) -> text {\n  return \"{s}\"\n}\n";
    let passed = format!("{HP}{k}let T: text = k(\"x\")\n");
    assert_eq!(errors(&passed), Vec::<String>::new());
}

/// The scene rule's sibling: a `var`'s initializer passing the argument
/// runs no default naming a scene's field.
#[test]
fn a_parameter_default_not_run_names_no_scene_field() {
    let k = "let U: text = \"{S.level}\"\nfn k(s: text = U) -> text {\n  return \"{s}\"\n}\n";
    let passed = format!("{k}var W: text = k(\"x\")\n");
    assert_eq!(errors(&passed), Vec::<String>::new());
}

/// The same `fn` called from two `let`s: one passes a constant template,
/// one passes a template reading a `var`. Only the second is refused.
#[test]
fn a_fn_called_from_several_lets_is_judged_per_argument() {
    let src = format!(
        "{HP}let K: u8 = 7\nlet C: text = \"{{K}}\"\nfn g(s: text) -> text {{\n  return \"<{{s}}>\"\n}}\nlet T1: text = g(C)\nlet T2: text = g(V)\nlet T3: text = g(C)\n"
    );
    let e = errors(&src);
    assert_eq!(e.len(), 1, "{e:#?}");
    assert!(e[0].contains("let T2"), "{e:#?}");
}

/// Labeled arguments out of order: only the shown parameter's argument
/// counts.
#[test]
fn labeled_arguments_out_of_order_bind_the_shown_parameter() {
    let g = "fn g(a: text, b: text) -> text {\n  return \"{b}\"\n}\n";
    let clean = format!("{HP}{g}let T: text = g(b: \"x\", a: V)\n");
    assert_eq!(errors(&clean), Vec::<String>::new());
    let refused = format!("{HP}{g}let T: text = g(b: V, a: \"x\")\n");
    let e = errors(&refused);
    assert_eq!(e.len(), 1, "{e:#?}");
    assert!(e[0].starts_with("D-LET-NOT-CONSTANT"), "{e:#?}");
}

/// A shown argument nested in a call whose own parameter is not shown.
#[test]
fn a_shown_argument_inside_another_fns_argument_is_read() {
    let src = format!(
        "{HP}fn g(s: text) -> text {{\n  return \"{{s}}\"\n}}\nfn k(a: text, b: text) -> text {{\n  return a\n}}\nlet T: text = k(\"x\", g(V))\n"
    );
    let e = errors(&src);
    assert_eq!(e.len(), 1, "{e:#?}");
    assert!(e[0].starts_with("D-LET-NOT-CONSTANT"), "{e:#?}");
}

/// A recursive `fn` that shows its parameter: refused as recursion, and
/// the walk ends.
#[test]
fn a_recursive_fn_showing_its_parameter_terminates() {
    let src = format!(
        "{HP}fn g(s: text, n: u8) -> text {{\n  if n == 0 {{\n    return \"{{s}}\"\n  }}\n  return g(s, n - 1)\n}}\nlet T: text = g(V, 2)\n"
    );
    let e = errors(&src);
    assert!(e.iter().any(|d| d.starts_with("D-RECURSION")), "{e:#?}");
    let src = format!(
        "{HP}fn f(s: text) -> text {{\n  return h(s)\n}}\nfn h(s: text) -> text {{\n  if true {{\n    return \"{{s}}\"\n  }}\n  return f(s)\n}}\nlet T: text = f(V)\n"
    );
    let e = errors(&src);
    assert!(e.iter().any(|d| d.starts_with("D-RECURSION")), "{e:#?}");
}

/// A parameter reached through `if let`'s and a `match` arm's binders.
#[test]
fn a_parameter_shown_through_if_let_or_match_binders_is_read() {
    let u = "union M { A(s: text), B }\n";
    for body in [
        "  if let .A(t) = m {\n    return \"{t}\"\n  }\n  return \"\"\n",
        "  var out: text = \"\"\n  match m {\n    .A(t) => { out = \"{t}\" }\n    .B => { out = \"b\" }\n  }\n  return out\n",
    ] {
        let src = format!("{HP}{u}fn g(m: M) -> text {{\n{body}}}\nlet T: text = g(M.A(s: V))\n");
        let e = errors(&src);
        assert!(
            e.iter().any(|d| d.starts_with("D-LET-NOT-CONSTANT")),
            "{src}\n{e:#?}"
        );
    }
    let control =
        format!("{HP}{u}fn g(m: M) -> text {{\n  return \"x\"\n}}\nlet T: text = g(M.A(s: V))\n");
    assert_eq!(errors(&control), Vec::<String>::new());
}

/// `n` `let`s calling one `fn` that passes its parameter through a chain
/// of `m` locals.
fn many_lets(n: usize) -> String {
    let mut s = format!("{HP}let K: u8 = 1\nlet C: text = \"{{K}}\"\nfn g(s: text) -> text {{\n");
    s.push_str("  let t0: text = s\n");
    for i in 1..50 {
        s.push_str(&format!("  let t{i}: text = t{}\n", i - 1));
    }
    s.push_str("  return \"{t49}\"\n}\n");
    for i in 0..n {
        s.push_str(&format!("let T{i}: text = g(C)\n"));
    }
    s
}

fn millis(decls: &str) -> u128 {
    let parses = [ldh_syntax::check("t.ldh", &format!("{BASE}{decls}"))];
    let start = std::time::Instant::now();
    let _ = ldh_check::check(&parses);
    start.elapsed().as_millis()
}

/// Many `let`s calling one `fn` with a shown parameter: four times as many
/// check within eight times the time.
#[test]
#[ignore = "pre-release: measures time"]
fn prerelease_timing_rv130_many_lets_calling_one_shown_fn_are_linear() {
    assert_eq!(errors(&many_lets(3)), Vec::<String>::new());
    let small = millis(&many_lets(500)).max(20);
    let big = millis(&many_lets(2000));
    eprintln!("500: {small} ms, 2000: {big} ms");
    assert!(big <= small * 8, "500: {small} ms, 2000: {big} ms");
}

/// A deep chain of `fn`s passing a parameter on, the last showing it:
/// no stack overflow (shown_params.rs is a worklist).
#[test]
#[ignore = "pre-release: about 0.8 s alone; a depth probe; rv123 keeps deep chains warm"]
fn prerelease_a_deep_chain_of_fns_passing_a_parameter_does_not_overflow() {
    let n = 3000;
    let mut s = format!("{HP}fn f0(s: text) -> text {{\n  return \"{{s}}\"\n}}\n");
    for i in 1..n {
        s.push_str(&format!(
            "fn f{i}(s: text) -> text {{\n  return f{}(s)\n}}\n",
            i - 1
        ));
    }
    s.push_str(&format!("let T: text = f{}(V)\n", n - 1));
    let e = errors(&s);
    assert!(
        e.iter().any(|d| d.starts_with("D-LET-NOT-CONSTANT")),
        "{:#?}",
        &e[..e.len().min(5)]
    );
}

/// The say limit: 128 glyphs written with a combining mark composed into
/// one glyph (NFC) check clean; one more is refused. (The limit was 1,024,
/// the map's cells, until question 920 (a).)
#[test]
fn a_say_counts_a_composed_mark_as_one_glyph() {
    let x = "x".repeat(127);
    let ok = format!(
        "scene Q {{\n  messages rows 4 at row 14\n  await say \"{x}e\u{301}\"\n  loop {{ yield }}\n}}\n"
    );
    let all = |s: &str| {
        diags_files(&[("t.ldh", &format!("{s}start Q\n"))])
            .iter()
            .filter(|d| d.severity == Severity::Error)
            .map(|d| format!("{}: {}", d.code.name(), d.message))
            .collect::<Vec<_>>()
    };
    assert_eq!(all(&ok), Vec::<String>::new());
    let over = format!(
        "scene Q {{\n  messages rows 4 at row 14\n  await say \"{x}xe\u{301}\"\n  loop {{ yield }}\n}}\n"
    );
    let e = all(&over);
    assert!(e.iter().any(|d| d.starts_with("D-TEXT-TOO-LONG")), "{e:#?}");
}

/// D-VAR-NOT-STARTED's sibling of the shown-parameter rule: a `var`'s
/// initializer passing a stored template whose hole reads a later `var`
/// to a `fn` that shows it reads that `var` at power-on, before it has
/// started (the run stops: "a value read before it is initialized").
#[test]
fn a_var_start_copying_a_template_through_a_fn_reads_a_later_var() {
    let mut bad = Vec::new();
    // A `fn` whose own hole names `V` keeps it as a reference (the run
    // goes on: ldh-interp's rv130_probes), so only the parameter form.
    for f in [
        "fn g(s: text) -> text {\n  return \"{s}\"\n}\nvar W: text = g(V)\n",
        "fn g() -> text {\n  let s: text = V\n  return \"{s}\"\n}\nvar W: text = g()\n",
    ] {
        let src = format!("let V: text = \"{{later}}\"\n{f}var later: u8 = 3\n");
        let e = errors(&src);
        if !e.iter().any(|d| d.starts_with("D-VAR-NOT-STARTED")) {
            bad.push(format!("{src}\n{e:#?}"));
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}
