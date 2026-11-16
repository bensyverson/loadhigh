//! Review rv133's probes: template_walk.rs, shown_params.rs and the three
//! rules that share them (D-VAR-NOT-STARTED, D-LET-NOT-CONSTANT,
//! D-SCENE-NOT-CURRENT), and D-PROC-IN-EXPRESSION through start_walk.rs.

use ldh_diag::Severity;

use super::rv101_probes::diags_files;

const BASE: &str = "scene S {\n  level: u8 = 1\n  loop { yield }\n}\nstart S\n";

/// Each error as `line:col CODE: message`.
fn errors(decls: &str) -> Vec<String> {
    diags_files(&[("t.ldh", &format!("{BASE}{decls}"))])
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| {
            format!(
                "{}:{} {}: {}",
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message
            )
        })
        .collect()
}

#[test]
#[ignore = "exploration: rv133"]
fn rv133_explore() {
    let bump = "var cnt: u8 = 0\nproc bump() -> u8 {\n  cnt += 1\n  return cnt\n}\n";
    let cases: Vec<(&str, String)> = vec![
        (
            "proc in a record default's hole, shown by a fn",
            format!(
                "{bump}record R {{ t: text = \"{{bump()}}\" }}\nfn g(r: R) -> text {{\n  return \"{{r.t}}\"\n}}\nvar W: text = g(R())\n"
            ),
        ),
        (
            "proc in a record default's hole, fn builds",
            format!(
                "{bump}record R {{ t: text = \"{{bump()}}\" }}\nfn g() -> text {{\n  let r = R()\n  return \"{{r.t}}\"\n}}\nvar W: text = g()\n"
            ),
        ),
        (
            "proc in a record default's hole, stored only",
            format!("{bump}record R {{ t: text = \"{{bump()}}\" }}\nvar W: R = R()\n"),
        ),
        (
            "let passing V twice",
            "var hp: u8 = 3\nlet V: text = \"{hp}\"\nfn g2(a: text, b: text) -> text {\n  return \"{a}{b}\"\n}\nlet T: text = g2(V, V)\n".to_string(),
        ),
        (
            "var passing V twice",
            "let V: text = \"{later}\"\nfn g2(a: text, b: text) -> text {\n  return \"{a}{b}\"\n}\nvar T: text = g2(V, V)\nvar later: u8 = 1\n".to_string(),
        ),
        (
            "guard binder copied, else shows its own t",
            "var hp: u8 = 3\nlet V: text = \"{hp}\"\nunion M { A(s: text), B }\nfn g(m: M) -> text {\n  guard let .A(t) = m else {\n    let t: text = \"b\"\n    return \"{t}\"\n  }\n  return t\n}\nlet T: text = g(M.A(s: V))\n".to_owned(),
        ),
        (
            "if-let binder copied, else shows its own t",
            "var hp: u8 = 3\nlet V: text = \"{hp}\"\nunion M { A(s: text), B }\nfn g(m: M) -> text {\n  if let .A(t) = m {\n    return t\n  } else {\n    let t: text = \"b\"\n    return \"{t}\"\n  }\n}\nlet T: text = g(M.A(s: V))\n".to_owned(),
        ),
        (
            "if-let binder copied, a later sibling block shows its own t",
            "var hp: u8 = 3\nlet V: text = \"{hp}\"\nunion M { A(s: text), B }\nfn g(m: M) -> text {\n  var out: text = \"\"\n  if let .A(t) = m {\n    out = t\n  }\n  if true {\n    let t: text = \"b\"\n    out = \"{t}\"\n  }\n  return out\n}\nlet T: text = g(M.A(s: V))\n".to_owned(),
        ),
        (
            "shadowing guard binder, else shows the outer t",
            "var hp: u8 = 3\nlet V: text = \"{hp}\"\nunion M { A(s: text), B }\nfn g(s: text, m: M) -> text {\n  let t: text = s\n  guard let .A(t) = m else {\n    return \"{t}\"\n  }\n  return t\n}\nlet T: text = g(V, M.B)\n".to_owned(),
        ),
        (
            "table cell passing V",
            "var hp: u8 = 3\nlet V: text = \"{hp}\"\nfn g(s: text) -> text {\n  return \"{s}\"\n}\nrecord L { t: text }\ntable ls: L (t) {\n  A: g(V)\n}\n".to_string(),
        ),
        (
            "table cell passing S.level",
            "let V: text = \"{S.level}\"\nfn g(s: text) -> text {\n  return \"{s}\"\n}\nrecord L { t: text }\ntable ls: L (t) {\n  A: g(V)\n}\n".to_string(),
        ),
        (
            "var reading a table whose cell passes a later var's template",
            "fn g(s: text) -> text {\n  return \"{s}\"\n}\nrecord L { t: text }\nvar W: text = ls.A.t\ntable ls: L (t) {\n  A: g(\"{later}\")\n}\nvar later: u8 = 1\n".to_string(),
        ),
    ];
    for (name, src) in &cases {
        eprintln!("== {name}: {:?}", errors(src));
    }
}

/// The milliseconds `ldh_check::check` takes over `decls`.
fn millis(decls: &str) -> u128 {
    let parses = [ldh_syntax::check("t.ldh", &format!("{BASE}{decls}"))];
    let start = std::time::Instant::now();
    let _ = ldh_check::check(&parses);
    start.elapsed().as_millis()
}

/// A table of `n` text rows and `n` `fn`s each reading it by index.
fn rows_and_readers(n: usize) -> String {
    let mut s = String::from("record L { t: text }\ntable ls: L (t) {\n");
    for i in 0..n {
        s.push_str(&format!("  R{i}: \"r{i}\"\n"));
    }
    s.push_str("}\n");
    for i in 0..n {
        s.push_str(&format!("fn f{i}() -> text {{\n  return ls[{i}].t\n}}\n"));
    }
    s
}

/// A union variant of `n` text fields, and one `fn` binding them all with
/// a `let`-`else` whose `else` block holds `n` statements.
fn wide_let_else(n: usize) -> String {
    let fields: Vec<String> = (0..n).map(|i| format!("a{i}: text")).collect();
    let binders: Vec<String> = (0..n).map(|i| format!("a{i}")).collect();
    let mut s = format!("union M {{ A({}), B }}\n", fields.join(", "));
    s.push_str(&format!(
        "fn g(m: M) -> text {{\n  var out: text = \"\"\n  let .A({}) = m else {{\n",
        binders.join(", ")
    ));
    for _ in 0..n {
        s.push_str("    out = \"x\"\n");
    }
    s.push_str("    return out\n  }\n  return a0\n}\n");
    s
}

/// F2 (red): `n` `fn`s each reading a table of `n` text rows by index.
/// start_walk.rs ▸ Reach::edges gives every body that reads the table by
/// its name an edge to each of its rows, at Reach::collect for every
/// program, so `n` readers of `n` rows cost `n²` (twelve times the time
/// for four times the program on 2026-11-15; with a `u8` column, which
/// reads no stored template, seven).
#[test]
#[ignore = "red probe: rv133 F2 (measures time; rename prerelease_ once fixed)"]
fn rv133_f2_many_fns_reading_a_text_table_by_index_are_linear() {
    assert_eq!(errors(&rows_and_readers(3)), Vec::<String>::new());
    let small = millis(&rows_and_readers(500)).max(20);
    let big = millis(&rows_and_readers(2000));
    eprintln!("500: {small} ms, 2000: {big} ms");
    assert!(big <= small * 8, "500: {small} ms, 2000: {big} ms");
}

/// F3 (red): one `let`-`else` binding `n` text fields. shown_params/
/// scopes.rs ▸ Scopes::advance scans every pending binder at each node,
/// and a `let`'s binders stay pending through its own nodes (its pattern,
/// its value, its `else` block), so `n` binders cost `n²`.
#[test]
#[ignore = "red probe: rv133 F3 (measures time; rename prerelease_ once fixed)"]
fn rv133_f3_a_let_else_with_many_binders_is_linear() {
    assert_eq!(errors(&wide_let_else(3)), Vec::<String>::new());
    let small = millis(&wide_let_else(2000)).max(20);
    let big = millis(&wide_let_else(8000));
    eprintln!("2000: {small} ms, 8000: {big} ms");
    assert!(big <= small * 8, "2000: {small} ms, 8000: {big} ms");
}

/// Both shapes, timed at three sizes, printed.
#[test]
#[ignore = "exploration: rv133"]
fn rv133_explore_times() {
    eprintln!("rows {:?}", errors(&rows_and_readers(3)));
    eprintln!("let-else {:?}", errors(&wide_let_else(3)));
    for n in [500usize, 1000, 2000] {
        eprintln!("rows n={n}: {} ms", millis(&rows_and_readers(n)));
    }
    for n in [500usize, 1000, 2000] {
        let quiet = rows_and_readers(n)
            .replace("{ t: text }", "{ t: u8 }")
            .replace("-> text", "-> u8")
            .replace(": \"r", ": 1 // ");
        eprintln!("u8 rows n={n}: {} ms", millis(&quiet));
        let labeled = rows_and_readers(n)
            .replace("ls[", "ls.R")
            .replace("].t", ".t");
        eprintln!("labeled rows n={n}: {} ms", millis(&labeled));
    }
    for n in [2000usize, 4000, 8000] {
        eprintln!("let-else n={n}: {} ms", millis(&wide_let_else(n)));
    }
}
