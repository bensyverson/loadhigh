//! Review rv76's F3 and F4, each form the finding reaches. F3: a
//! declaration whose written type failed refuses the program whether or
//! not anything reads it (part 12 ▸ Unknown is poison; Revision 65's fail
//! closed rule), and its reads are poison. F4: poison silences only what
//! depends on the failed type, so a sibling operand's, another argument's
//! and a stored value's own error is kept.

/// Every diagnostic of `src`, as `CODE :line message`, and whether it has
/// a runnable typed AST.
fn verdict(src: &str) -> (Vec<String>, bool) {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let files = [parse];
    let checked = ldh_check::check(&files);
    let ds = checked
        .diagnostics
        .iter()
        .map(|d| format!("{} :{} {}", d.code.name(), d.primary.line, d.message))
        .collect();
    (ds, checked.runnable().is_some())
}

/// Each diagnostic's `CODE :line`.
fn codes(ds: &[String]) -> Vec<String> {
    ds.iter()
        .map(|d| d.splitn(3, ' ').take(2).collect::<Vec<_>>().join(" "))
        .collect()
}

/// `decls` as a game whose one scene waits, the declarations from line 2.
fn game(decls: &str) -> String {
    format!("game T {{ target: dmg, edition: 1 }}\n{decls}scene S {{\n  wait 1\n}}\nstart S\n")
}

/// A table, a pool and an array whose index types are written below.
const DECLS: &str = "record R { a: u8 }
table tb: R (a) {
  X: 1
}
actor K 8x8 {
}
pool ks: K[2]
var foes: u8[4] = [0, 0, 0, 0]
";

/// F3: every declaration whose written type failed, read or not, is
/// refused with its one report: D-CHECKER-GAP at the declaration, since
/// none of these types has a diagnostic of its own (question 432). A
/// top-level `var` and `let` took the value's type and ran.
#[test]
fn a_failed_written_type_is_refused_at_its_declaration() {
    let blocks = "use std.blocks { Playfield }\n";
    let cases = [
        "var a: u8[5000000000] = true\n".to_owned(),
        "var a: u8[5000000000] = 7\n".to_owned(),
        "let a: u8[5000000000] = 7\n".to_owned(),
        "var a: u8[5000000000]\n".to_owned(),
        format!("{blocks}var f: Playfield = 3\n"),
        format!("{blocks}let f: Playfield = 3\n"),
        "actor A 8x8 {\n  hp: u8[5000000000] = 7\n}\n".to_owned(),
        format!("{blocks}actor A 8x8 {{\n  hp: Playfield = 7\n}}\n"),
        "record Q { a: u8[5000000000] = 7 }\n".to_owned(),
        "union U { A(a: u8[5000000000] = 7), B }\n".to_owned(),
        "protocol P { let hp: u8[5000000000] }\nactor W: P 8x8 {\n  hp: u8[5000000000] = 7\n}\n"
            .to_owned(),
        "record Q { a: u8[5000000000] }\ntable tq: Q (a) {\n  X: 1\n}\n".to_owned(),
        "proc q(a: u8[5000000000] = 7) {\n}\n".to_owned(),
    ];
    let mut wrong = Vec::new();
    for decl in &cases {
        let src = game(decl);
        let (ds, runs) = verdict(&src);
        // An array length past a `u32` is D-LITERAL-RANGE since question
        // 432; the declaration's one report, as the gap was.
        let only_gaps = !ds.is_empty()
            && ds.iter().all(|d| {
                d.starts_with("D-CHECKER-GAP") || d.contains("does not fit an array length")
            });
        if runs || !only_gaps {
            wrong.push(format!("{src}runnable {runs} {ds:#?}"));
        }
    }
    // The types that resolve stay typed and run.
    for decl in [
        "var a: u8 = 7\n".to_owned(),
        "let K = 3\nvar a: u8 = K\n".to_owned(),
        "let H = 128.0\n".to_owned(),
        format!("{DECLS}var i: foes.Index = 0\nvar r: tb.Row = tb.X\n"),
        // A table's and a pool's index are types since leaf a2iggP (03 ▸
        // Tables, Revision 170); they were this test's gaps until then.
        format!("{DECLS}var i: tb.Index = 0\nlet j: tb.Index = 0\nvar k: ks.Index = 0\n"),
    ] {
        let src = game(&decl);
        let (ds, runs) = verdict(&src);
        if !ds.is_empty() || !runs {
            wrong.push(format!("control: {src}runnable {runs} {ds:#?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

/// F3: a global whose written type failed is poison where it is read,
/// written and passed, whatever its value: its declaration's D-CHECKER-GAP
/// is its one report (each read of one whose value typed alone was a gap
/// of its own, "no type for a").
#[test]
fn a_failed_global_read_after_its_declaration_reports_once() {
    for (decl, code, line) in [
        // D-LITERAL-RANGE since question 432 (it was a checker gap).
        ("var a: u8[5000000000] = 7\n", "D-LITERAL-RANGE", 2),
        (
            "use std.blocks { Playfield }\nvar a: Playfield = 3\n",
            "D-CHECKER-GAP",
            3,
        ),
    ] {
        let src = game(&format!(
            "{decl}var n: u8 = 0\nproc q(x: u8) {{\n  n = x\n}}\nproc p() {{\n  n = a\n  a = 3\n  q(a)\n  n = a + 1\n}}\n"
        ));
        let (ds, runs) = verdict(&src);
        assert!(!runs, "{src}");
        assert_eq!(codes(&ds), [format!("{code} :{line}")], "{src}{ds:#?}");
    }
}

/// F3: the value of a global whose written type failed is typed alone, so
/// its own fault is reported, as a value meeting an Error place is
/// (Revision 65); the bool operand of `+` was lost behind the gap.
#[test]
fn a_failed_globals_value_keeps_its_own_error() {
    let src = game("var a: u8[5000000000] = 1 + true\n");
    let (ds, runs) = verdict(&src);
    assert!(!runs, "{src}");
    assert!(
        codes(&ds).contains(&"D-TYPE-MISMATCH :2".to_owned()),
        "{src}{ds:#?}"
    );
}

/// F3, a pool's kind: one that names nothing is D-UNKNOWN-NAME at the
/// kind, once however the pool is used; one that names something other
/// than an actor kind (a record, a scene, a number type, a member of a
/// module ldh-std does not embed) is D-CHECKER-GAP. Each checked clean,
/// and ran with a kind the symbols made up.
#[test]
fn a_pools_kind_that_is_no_kind_is_refused() {
    let unknown = [
        "pool ps: Nope[2]\n",
        "pool ps: Nope[2]\nproc p() {\n  for k in ps {\n    kill k\n  }\n}\n",
    ];
    let mut wrong = Vec::new();
    for decl in unknown {
        let src = game(decl);
        let (ds, runs) = verdict(&src);
        if runs || codes(&ds) != ["D-UNKNOWN-NAME :2"] || !ds[0].contains("Nope is not declared") {
            wrong.push(format!("{src}runnable {runs} {ds:#?}"));
        }
    }
    // A record, a number type and a scene are D-TYPE-MISMATCH since
    // question 432 (question_432_forms.rs); a member of a module ldh-std
    // does not embed stays the checker's gap.
    for decl in [
        "record R { a: u8 }\npool ps: R[2]\n",
        "pool ps: u8[2]\n",
        "pool ps: S[2]\n",
    ] {
        let src = game(decl);
        let (ds, runs) = verdict(&src);
        let mismatch = ds.len() == 1 && ds[0].starts_with("D-TYPE-MISMATCH");
        if runs || !mismatch {
            wrong.push(format!("{src}runnable {runs} {ds:#?}"));
        }
    }
    let src = game("use std.blocks { Playfield }\npool ps: Playfield[2]\n");
    let (ds, runs) = verdict(&src);
    let only_gaps = !ds.is_empty() && ds.iter().all(|d| d.starts_with("D-CHECKER-GAP"));
    if runs || !only_gaps {
        wrong.push(format!("{src}runnable {runs} {ds:#?}"));
    }
    let control = game("actor K 8x8 {\n}\npool ks: K[2]\n");
    let (ds, runs) = verdict(&control);
    if !ds.is_empty() || !runs {
        wrong.push(format!("control: {control}runnable {runs} {ds:#?}"));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

/// The body for F4: `g` is poison on line 2's declaration, and each line
/// from 6 has the comment's expectation.
const BODY: &str = "  arr[g] = true
  x = g + true
  x = max(g, true)
  x = max(g, 1, true)
  x = clamp(g, true, 3)
  x = true + g
  let c = true < g
  x = g & true
  x = g << true
  x = true << g
  let b: bool = arr[g]
  arr[g] = 1
  x = g + 1
  x = max(g, 1)
  x = g
  arr[0] = g
  let y = g + g
  let e = g == true
  x = g + 1.5
  x = arr[g] + g
";

/// The lines of [`BODY`] (from line 6) whose error does not depend on `g`.
const OWN: [u32; 11] = [6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];

/// F4: poison from a global, a parameter or a field whose written type
/// failed silences only what depends on it. A bool stored into a `u8`
/// element (by any index), a bool operand of `+`, `<`, `&` or a shift, and
/// a bool argument of `max` or `clamp` are each their own error, as with
/// a known `g`, and none names the failed type; `g` read, written,
/// compared with `==` or beside a literal says nothing more.
#[test]
fn poison_keeps_a_siblings_own_error() {
    let global = format!(
        "game T {{ target: dmg, edition: 1 }}\nvar g: Bogus = 0\nvar x: u8 = 0\nvar arr: u8[4] = [0, 0, 0, 0]\nproc q() {{\n{BODY}}}\nscene S {{\n  wait 1\n}}\nstart S\n"
    );
    let param = format!(
        "game T {{ target: dmg, edition: 1 }}\nvar x: u8 = 0\nvar arr: u8[4] = [0, 0, 0, 0]\nvar z: u8 = 0\nproc q(g: Bogus) {{\n{BODY}}}\nscene S {{\n  wait 1\n}}\nstart S\n"
    );
    let mut wrong = Vec::new();
    for src in [global, param] {
        let (ds, _) = verdict(&src);
        let decl = if src.contains("proc q(g") { 5 } else { 2 };
        let mut want = vec![format!("D-UNKNOWN-NAME :{decl}")];
        want.extend(OWN.iter().map(|l| format!("D-TYPE-MISMATCH :{l}")));
        let mut got = codes(&ds);
        got.sort();
        want.sort();
        let named = ds
            .iter()
            .any(|d| d.starts_with("D-TYPE-MISMATCH") && d.contains("Bogus"));
        if got != want || named {
            wrong.push(format!("{src}{ds:#?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

/// F4's wording: an operand judged beside poison names only its own type,
/// with the remedy a known partner's would give, less the partner.
#[test]
fn an_operand_beside_poison_is_worded_alone() {
    let src = "game T { target: dmg, edition: 1 }
var g: Bogus = 0
var x: u8 = 0
proc q() {
  x = g + true
  x = g & true
  x = g << true
}
scene S {
  wait 1
}
start S
";
    let parse = ldh_syntax::check("t.ldh", src);
    let files = [parse];
    let checked = ldh_check::check(&files);
    let said: Vec<String> = checked
        .diagnostics
        .iter()
        .filter(|d| d.code.name() == "D-TYPE-MISMATCH")
        .map(|d| format!("{} | {}", d.message, d.remedy.clone().unwrap_or_default()))
        .collect();
    assert_eq!(
        said,
        [
            "expected a number in operand of +, found bool (true) | + takes no bool: write a number on both sides",
            "expected an integer in operand of &, found bool (true) | convert it (as), or change the declaration",
            "expected an unsigned integer in count of <<, found bool (true) | write an unsigned integer count",
        ],
        "{said:#?}"
    );
}
