//! Review rv101: probes of 44217a19 (D-TYPE-HOLDS-ITSELF), 55f818ac (the
//! dialog's choice) and 5e658cfd (the fresh for-remedy binder, record ==
//! holding a union, the plays worklist, Found), and their fixes (leaf
//! `OPHfSa`); `==` on arrays and rings is array_equality.rs.

use ldh_diag::Diagnostic;

fn parse_named(name: &str, src: &str) -> ldh_syntax::Parse {
    let p = ldh_syntax::check(name, src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    p
}

pub(super) fn diags_files(files: &[(&str, &str)]) -> Vec<Diagnostic> {
    let parses: Vec<_> = files.iter().map(|(n, s)| parse_named(n, s)).collect();
    ldh_check::check(&parses).diagnostics
}

fn show(d: &[Diagnostic]) -> Vec<String> {
    d.iter()
        .map(|d| {
            format!(
                "{}:{}:{} {}: {}",
                d.primary.file,
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message
            )
        })
        .collect()
}

pub(super) fn all(src: &str) -> Vec<String> {
    show(&diags_files(&[("t.ldh", src)]))
}

fn holds(src: &str) -> Vec<String> {
    all(src)
        .into_iter()
        .filter(|d| d.contains("D-TYPE-HOLDS-ITSELF"))
        .collect()
}

// ---- D-TYPE-HOLDS-ITSELF ---------------------------------------------------

#[test]
fn h_kind_field_record_holding_a_reference_to_the_kind_is_legal() {
    let src =
        "actor A 8x8 {\n  r: R = R(a: none)\n  loop { yield }\n}\nrecord R { a: A?, n: u8 }\n";
    assert_eq!(holds(src), Vec::<String>::new(), "{:#?}", all(src));
}

#[test]
fn h_record_holding_a_ring_of_another_record_is_legal() {
    let src = "record B { n: u8 }\nrecord A { b: ring<B, 2> }\n";
    assert_eq!(all(src), Vec::<String>::new());
}

#[test]
fn h_union_payload_of_an_optional_reference_is_legal() {
    let src = "actor K 8x8 {\n  loop { yield }\n}\nunion U { P(k: K?), N }\nvar u: U = .N\n";
    assert_eq!(all(src), Vec::<String>::new());
}

#[test]
fn h_table_of_a_record_holding_rows_is_legal() {
    let src = "record F { n: u8, nx: t.Row }\ntable t: F (n, nx) {\n  A: 1 .B\n  B: 2 .A\n}\n";
    assert_eq!(holds(src), Vec::<String>::new(), "{:#?}", all(src));
}

#[test]
fn h_cycle_through_a_union_payloads_array_is_refused() {
    let got = holds("union U { X(us: U[3]), Y }\n");
    assert_eq!(got.len(), 1, "{got:#?}");
}

#[test]
fn h_cycle_through_a_ring_of_another_type_is_refused() {
    let got = holds("record A { b: B }\nrecord B { xs: ring<A, 2> }\n");
    assert_eq!(got.len(), 1, "{got:#?}");
}

#[test]
fn h_cycle_of_three_types_across_two_files_is_reported_once_at_the_first() {
    let d = diags_files(&[
        (
            "a.ldh",
            "record A { n: u8, b: B }\nunion U { X(a: A[2]), Y }\n",
        ),
        ("b.ldh", "record B { u: U }\n"),
    ]);
    assert_eq!(
        show(&d),
        [
            "a.ldh:1:19 D-TYPE-HOLDS-ITSELF: record A holds itself via A.b, B.u, U.X.a, so it has no size"
        ]
    );
}

/// A program record named like a std module's: `grid.Cell` is not the
/// program's `Cell`.
#[test]
fn h_a_module_record_of_the_same_name_is_not_the_programs() {
    let src = "use std.grid\nrecord Cell { c: grid.Cell, n: u8 }\n";
    assert_eq!(holds(src), Vec::<String>::new(), "{:#?}", all(src));
    let src = "use std.sound\nrecord Env { e: sound.Env }\n";
    assert_eq!(holds(src), Vec::<String>::new(), "{:#?}", all(src));
}

// ---- the dialog's choice ---------------------------------------------------

fn dialog(decls: &str, choice: &str) -> Vec<String> {
    all(&format!(
        "{decls}scene S {{\n  messages rows 4 at row 14\n  let c = await dialog \"Key?\" choice {choice}\n  wait 1\n}}\nstart S\n"
    ))
}

#[test]
fn d_a_record_field_of_texts_is_legal() {
    let decls = "record M { o: text[2] }\nvar m: M = M(o: [\"A\", \"B\"])\n";
    assert_eq!(dialog(decls, "m.o"), Vec::<String>::new());
}

#[test]
fn d_a_row_of_a_nested_text_array_is_legal() {
    let decls = "let g: text[2][2] = [[\"A\", \"B\"], [\"C\", \"D\"]]\n";
    assert_eq!(dialog(decls, "g[1]"), Vec::<String>::new());
}

#[test]
fn d_an_array_rule_of_numbers_is_refused() {
    let got = dialog("", "[for i in 0..2: 5]");
    assert!(
        !got.is_empty() && got.iter().all(|d| d.contains("D-TYPE-MISMATCH")),
        "{got:#?}"
    );
}

#[test]
fn d_an_array_rule_of_a_constants_bounds_is_legal() {
    let got = dialog("let N = 2\n", "[for i in 0..N: \"X\"]");
    assert_eq!(got, Vec::<String>::new());
}

#[test]
fn d_a_scene_field_of_texts_is_legal() {
    let src = "scene S {\n  opts: text[2] = [\"A\", \"B\"]\n  messages rows 4 at row 14\n  let c = await dialog \"Key?\" choice opts\n  wait 1\n}\nstart S\n";
    assert_eq!(all(src), Vec::<String>::new());
}

#[test]
fn d_an_opaque_modules_value_is_not_a_mismatch() {
    let got = dialog("use std.ui\n", "ui.options()");
    assert!(
        !got.iter().any(|d| d.contains("D-TYPE-MISMATCH")),
        "{got:#?}"
    );
}

/// A ring of texts is no list of texts for a choice, as built: question 548
/// asks whether it should be.
#[test]
fn d_a_ring_of_texts_is_refused_until_question_548() {
    let got = dialog("var r: ring<text, 2>\n", "r");
    assert_eq!(
        got,
        [
            "t.ldh:4:38 D-TYPE-MISMATCH: expected a list of texts in argument choice of dialog, found ring<text, 2> (r)"
        ]
    );
}

/// F5: a rule whose bounds are a constant expression is as long as they
/// say, as a place of that length would take it.
#[test]
fn d_an_array_rule_of_a_constant_expression_is_legal() {
    let got = dialog("let N = 2\n", "[for i in 1..N + 2: \"X\"]");
    assert_eq!(got, Vec::<String>::new());
}

/// F5: a rule whose bounds are no constant has no length a choice can
/// take: the annotation the remedy writes gives it one.
#[test]
fn d_an_array_rule_of_variable_bounds_needs_a_length() {
    let got = dialog("var n: u8 = 2\n", "[for i in 0..n: \"X\"]");
    assert_eq!(
        got,
        [
            "t.ldh:4:38 D-ANNOTATION-NEEDED: the type of [for i in 0..n: \"X\"] is not known here: its length is its bounds', and 0..n is no constant"
        ],
        "{got:#?}"
    );
    let fixed = all(
        "var n: u8 = 2\nscene S {\n  messages rows 4 at row 14\n  let o: text[2] = [for i in 0..n: \"X\"]\n  let c = await dialog \"Key?\" choice o\n  wait 1\n}\nstart S\n",
    );
    assert_eq!(fixed, Vec::<String>::new());
}

/// F5: a rule of numbers is refused at its element whatever its bounds.
#[test]
fn d_an_array_rule_of_a_constants_bounds_and_numbers_is_refused() {
    let got = dialog("let N = 2\n", "[for i in 0..N: 5]");
    assert!(
        got.len() == 1 && got[0].contains("D-TYPE-MISMATCH"),
        "{got:#?}"
    );
}

#[test]
fn d_the_refusal_is_reported_once() {
    let got = dialog("var n: u8 = 1\n", "n");
    assert_eq!(got.len(), 1, "{got:#?}");
}

// ---- record == holding a union ----------------------------------------------

pub(super) fn scene(decls: &str, stmts: &str) -> String {
    format!("{decls}var b: bool = false\nscene S {{\n{stmts}\n  loop {{ yield }}\n}}\n")
}

pub(super) const HEAD: &str = "union M { On, Off }\nrecord R { n: u8, m: M }\n";

#[test]
fn u_a_record_holding_an_array_of_records_holding_a_union_is_refused() {
    let decls = format!(
        "{HEAD}record W {{ rs: R[2] }}\nvar p: W = W(rs: [R(n: 1, m: .On), R(n: 1, m: .On)])\n"
    );
    let got = all(&scene(&decls, "  b = p == p"));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].contains("D-UNION-EQUALITY"), "{got:#?}");
    assert!(got[0].contains("rs.m"), "{got:#?}");
}

/// F3: a ring field's elements hold a union as an array field's do.
#[test]
fn u_a_record_holding_a_ring_of_unions_is_refused() {
    let decls =
        "union M { On, Off }\nrecord R { n: u8, q: ring<M, 2> }\nvar p: R = R(n: 1, q: [])\n";
    let got = all(&scene(decls, "  b = p == p"));
    assert_eq!(
        got,
        [
            "t.ldh:6:7 D-UNION-EQUALITY: p == p compares record R, whose field q holds union M, with ==; a union is tested with is or match"
        ]
    );
}

/// F3: and a ring of records holding one, through the record.
#[test]
fn u_a_record_holding_a_ring_of_records_holding_a_union_is_refused() {
    let decls = format!("{HEAD}record W {{ k: u8, rs: ring<R, 2> }}\nvar p: W = W(k: 1, rs: [])\n");
    let got = all(&scene(&decls, "  b = p != p"));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].contains("D-UNION-EQUALITY") && got[0].contains("field rs.m"),
        "{got:#?}"
    );
}

#[test]
fn u_a_record_compared_with_none_is_one_diagnostic() {
    let decls = format!("{HEAD}var p: R = R(n: 1, m: .On)\n");
    let got = all(&scene(&decls, "  b = p == none"));
    assert_eq!(got.len(), 1, "{got:#?}");
}

fn deep_chain(n: usize) -> String {
    let mut decls = String::from("union M { On, Off }\nrecord R0 { m: M }\n");
    for i in 1..n {
        decls.push_str(&format!("record R{i} {{ r: R{} }}\n", i - 1));
    }
    decls.push_str(&format!("var p: R{}\n", n - 1));
    scene(&decls, "  b = p == p")
}

/// F1: the search for a held union walks a worklist, so a chain of records
/// deeper than the test thread's stack held (about 3100 levels overflowed)
/// is reported once, naming the whole path.
#[test]
fn u_a_deep_chain_of_records_holding_a_union_is_refused_once() {
    let got = all(&deep_chain(4000));
    assert_eq!(got.len(), 1, "{:#?}", &got[..got.len().min(3)]);
    assert!(got[0].contains("D-UNION-EQUALITY"), "{}", got[0]);
    let path = format!("{}m", "r.".repeat(3999));
    assert!(
        got[0].contains(&format!("whose field {path} holds")),
        "{}",
        &got[0][..200]
    );
}

/// F1: the first field in declaration order that holds a union is named,
/// depth first, as the recursion named it.
#[test]
fn u_the_first_held_union_is_named_depth_first() {
    let decls = "union M { On, Off }\nunion N { A, B }\nrecord I { k: u8, n: N }\nrecord R { a: u8, i: I, m: M }\nvar p: R\n";
    let got = all(&scene(decls, "  b = p == p"));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].contains("whose field i.n holds union N"), "{got:#?}");
}

// ---- the for-remedy's binder ------------------------------------------------

const HP: &str = "protocol Hp {\n  hp: u8\n}\nactor K: Hp 8x8 {\n  hp: u8 = 0\n}\npool ks: K[2]\n";

fn never_none_remedy(src: &str) -> String {
    diags_files(&[("t.ldh", src)])
        .iter()
        .find(|d| d.code.name() == "D-NEVER-NONE")
        .and_then(|d| d.remedy.clone())
        .unwrap_or_else(|| panic!("no D-NEVER-NONE: {:#?}", all(src)))
}

#[track_caller]
fn follows_clean(tpl: &str, set: &str, b: &str) {
    let src = tpl
        .replace("@open", &format!("if let {set}"))
        .replace("@s", set);
    let remedy = never_none_remedy(&src);
    assert_eq!(
        remedy,
        format!("write for {b} in {set} {{ … }}, and {b} for {set} in its body"),
        "{src}"
    );
    let applied = tpl
        .replace("@open", &format!("for {b} in {set}"))
        .replace("@s", b);
    let got = all(&applied);
    assert!(got.is_empty(), "the remedy applied: {got:#?}\n{applied}");
}

#[test]
fn b_an_enclosing_for_binder() {
    let tpl = format!(
        "{HP}proc p() {{\n  for k in 0..3 {{\n    @open {{\n      @s.hp = k\n    }}\n  }}\n}}\n"
    );
    follows_clean(&tpl, "ks", "k2");
}

#[test]
fn b_a_match_binder() {
    let tpl = format!(
        "{HP}union U {{ A(k: u8), B }}\nvar u: U = .B\nproc p() {{\n  match u {{\n    .A(k) => {{\n      @open {{\n        @s.hp = k\n      }}\n    }}\n    .B => {{}}\n  }}\n}}\n"
    );
    follows_clean(&tpl, "ks", "k2");
}

#[test]
fn b_a_tasks_parameter() {
    let tpl = format!("{HP}task t(k: u8) {{\n  @open {{\n    @s.hp = k\n  }}\n  yield\n}}\n");
    follows_clean(&tpl, "ks", "k2");
}

#[test]
fn b_a_local_declared_after() {
    let tpl = format!(
        "{HP}proc p() {{\n  @open {{\n    @s.hp = 1\n  }}\n  let k: u8 = 2\n  ks[0]?.hp = k\n}}\n"
    );
    follows_clean(&tpl, "ks", "k2");
}

/// `remedies` unwrapping `if let ks { ks.hp = 1 }` in a proc of `locals`
/// locals.
fn remedies_locals(remedies: usize, locals: usize) -> String {
    let mut s = String::from(HP);
    s.push_str("proc p() {\n");
    for i in 0..locals {
        s.push_str(&format!("  let v{i}: u8 = {}\n", i % 200));
    }
    for _ in 0..remedies {
        s.push_str("  if let ks {\n    ks.hp = 1\n  }\n");
    }
    s.push_str("}\n");
    s
}

fn time(src: &str) -> u128 {
    let p = ldh_syntax::check("t.ldh", src);
    let t = std::time::Instant::now();
    let _ = ldh_check::check(&[p]);
    t.elapsed().as_millis()
}

/// F4: each remedy's binder is found without copying the item's names, so
/// N remedies among N locals grow linearly: four times the input takes at
/// most eight times as long (a quadratic search took 2938 ms at 4000).
#[test]
#[ignore = "pre-release: measures time"]
fn prerelease_timing_rv101_remedies_among_locals_are_linear() {
    let small = time(&remedies_locals(1000, 1000)).max(20);
    let big = time(&remedies_locals(4000, 4000));
    eprintln!("1000 x 1000: {small} ms, 4000 x 4000: {big} ms");
    assert!(big <= small * 8, "{small} ms at 1000, {big} ms at 4000");
}
