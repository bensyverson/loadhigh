//! A top-level place's start is held to its initializer's rules (question
//! 558 (b), rulings ▸ Eighty-ninth round 2): what a top-level `var`'s start
//! runs, its initializer and the field defaults its constructions leave
//! out, or with no initializer its type's defaults, runs at power-on,
//! outside every trail and before any scene is current. So a proc a
//! default reaches is D-PROC-IN-EXPRESSION at the `var`, a scene's field
//! is D-SCENE-NOT-CURRENT, and a `var` read before it starts is
//! D-VAR-NOT-STARTED, for an initializer and a default alike. A default
//! reached in a body stays legal.

use ldh_diag::Diagnostic;

use super::rv101_probes::diags_files;

/// Lines 1 to 10: a scene with a field, a counter and a proc that bumps
/// it. A test's own declarations start on line 11.
const BASE: &str = "scene S {\n  level: u8 = 1\n  loop { yield }\n}\nstart S\nvar cnt: u8 = 0\nproc bump() -> u8 {\n  cnt += 1\n  return cnt\n}\n";

fn diags(decls: &str) -> Vec<Diagnostic> {
    diags_files(&[("t.ldh", &format!("{BASE}{decls}"))])
}

/// Each diagnostic as `line:col CODE: message`, then each label as
/// `  line:col label`.
fn show(d: &[Diagnostic]) -> Vec<String> {
    let mut out = Vec::new();
    for d in d {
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

fn all(decls: &str) -> Vec<String> {
    show(&diags(decls))
}

const Q: &str = "record Q { a: u8 = bump() }\n";

// ---- (i) a proc a default reaches ------------------------------------------

#[test]
fn a_var_with_no_initializer_whose_default_calls_a_proc_is_refused() {
    let d = diags(&format!("{Q}var q: Q\n"));
    assert_eq!(
        show(&d),
        [
            "12:5 D-PROC-IN-EXPRESSION: bump() in the default of Q.a would run at power-on, when var q starts, outside every trail",
            "  11:20 the default of Q.a"
        ]
    );
    assert_eq!(
        d[0].remedy.as_deref(),
        Some("give var q an initializer that sets Q.a to a constant, and call bump() in a script")
    );
}

#[test]
fn an_initializer_that_leaves_such_a_field_out_is_refused_at_its_construction() {
    assert_eq!(
        all(&format!("{Q}var q: Q = Q()\n")),
        [
            "12:12 D-PROC-IN-EXPRESSION: bump() in the default of Q.a would run at power-on, when var q starts, outside every trail",
            "  11:20 the default of Q.a"
        ]
    );
}

#[test]
fn an_initializer_that_gives_the_field_is_clean() {
    assert_eq!(
        all(&format!("{Q}var q: Q = Q(a: 1)\n")),
        Vec::<String>::new()
    );
}

/// A nested record's, an array element's and a default's own
/// construction's defaults are reached too, each call once, at the first
/// `var` that reaches it (review rv252 F4; it was once per `var`).
#[test]
fn nested_records_array_elements_and_defaults_constructions_reach_it() {
    let records = format!("{Q}record O {{ inner: Q, k: u8 = 0 }}\nrecord P {{ q: Q = Q() }}\n");
    let heads = |vars: &str| -> Vec<String> {
        let got = all(&format!("{records}{vars}"));
        got.into_iter().filter(|l| !l.starts_with(' ')).collect()
    };
    for (var, name) in [
        ("var o: O\n", "o"),
        ("var qs: Q[3]\n", "qs"),
        ("var p: P\n", "p"),
    ] {
        let got = heads(var);
        assert_eq!(got.len(), 1, "{got:#?}");
        assert!(
            got[0].starts_with("14:5 D-PROC-IN-EXPRESSION")
                && got[0].contains(&format!("when var {name} starts")),
            "{got:#?}"
        );
    }
    let got = heads("var o: O\nvar qs: Q[3]\nvar p: P\n");
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].contains("when var o starts"), "{got:#?}");
}

/// A union starts at its first variant, so only that variant's payload
/// defaults are reached.
#[test]
fn a_unions_first_variants_payload_default_is_reached_and_no_other() {
    let got = all(
        "union M { On(level: u8 = bump()), Off }\nunion N { Off, On(level: u8 = bump()) }\nvar m: M\nvar n: N\n",
    );
    assert_eq!(
        got,
        [
            "13:5 D-PROC-IN-EXPRESSION: bump() in the default of M.On.level would run at power-on, when var m starts, outside every trail",
            "  11:26 the default of M.On.level"
        ]
    );
}

/// A construction in a body, an actor's field with no default and a
/// scene's field default all run the default at a statement of a trail.
#[test]
fn a_default_reached_in_a_body_stays_legal() {
    let src = format!(
        "{Q}var a: u8 = 0\nactor K 8x8 {{\n  q: Q\n  r: Q = Q()\n  loop {{ yield }}\n}}\npool ks: K[1]\nscene T {{\n  q: Q\n  let x = Q()\n  a = x.a\n  spawn K in ks\n  loop {{ yield }}\n}}\n"
    );
    assert_eq!(all(&src), Vec::<String>::new());
}

/// A top-level `let` is evaluated at compile time: a proc reached
/// through a default is its D-LET-NOT-CONSTANT, not this code.
#[test]
fn a_let_reaching_a_proc_through_a_default_is_not_constant() {
    let got = all(&format!("{Q}let K: Q = Q()\n"));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("12:12 D-LET-NOT-CONSTANT: let K is evaluated at compile time, so it cannot read proc bump"),
        "{got:#?}"
    );
}

/// A record's or a payload's default is a field's default (03 ▸ Where a
/// proc may be called): a proc call inside a larger expression there is
/// refused at the default, wherever it is reached, as an actor's is.
#[test]
fn a_proc_inside_a_larger_record_default_is_refused_at_the_default() {
    let got =
        all("record Q2 { a: u8 = 1 + bump() }\nunion M2 { On(level: u8 = 2 + bump()), Off }\n");
    assert_eq!(
        got,
        [
            "11:25 D-PROC-IN-EXPRESSION: bump() is a proc call inside the expression a: u8 = 1 + bump()",
            "12:31 D-PROC-IN-EXPRESSION: bump() is a proc call inside the expression level: u8 = 2 + bump()",
        ]
    );
}

// ---- (ii) a scene's field a default reaches --------------------------------

#[test]
fn a_default_naming_a_scene_field_at_a_vars_start_is_refused() {
    assert_eq!(
        all("record E { b: u8 = S.level }\nvar e: E\n"),
        [
            "12:5 D-SCENE-NOT-CURRENT: the start of var e names S.level, which exists only while S is current",
            "  11:20 the default of E.b names S.level"
        ]
    );
}

#[test]
fn a_default_calling_a_fn_that_names_one_is_refused_at_the_construction() {
    assert_eq!(
        all("fn lv() -> u8 {\n  return S.level\n}\nrecord E { a: u8 = lv() }\nvar e: E = E()\n"),
        [
            "15:12 D-SCENE-NOT-CURRENT: the initializer of var e names S.level, which exists only while S is current",
            "  12:10 fn lv names S.level"
        ]
    );
}

#[test]
fn a_lets_construction_reaching_one_is_refused() {
    let got = all("record E { b: u8 = S.level }\nlet K: E = E()\n");
    assert_eq!(
        got,
        [
            "12:12 D-SCENE-NOT-CURRENT: the initializer of let K names S.level, which exists only while S is current",
            "  11:20 the default of E.b names S.level"
        ]
    );
}

/// A fn the initializer calls that constructs such a record names the
/// field too.
#[test]
fn a_fn_constructing_such_a_record_names_the_field() {
    let got = all(
        "record E { b: u8 = S.level }\nfn mk() -> u8 {\n  let e = E()\n  return e.b\n}\nvar g: u8 = mk()\n",
    );
    assert_eq!(
        got,
        [
            "16:13 D-SCENE-NOT-CURRENT: the initializer of var g names S.level, which exists only while S is current",
            "  11:20 the default of E.b names S.level"
        ]
    );
}

/// The scene's own body constructing it is clean; an actor that can be
/// live in another scene is held to the rule as when it names the field.
#[test]
fn a_construction_in_a_body_is_judged_as_the_body_is() {
    let own = "record E { b: u8 = S.level }\nvar g: u8 = 0\nscene S {\n  level: u8 = 1\n  let e = E()\n  g = e.b\n  loop { yield }\n}\nstart S\n";
    assert_eq!(show(&diags_files(&[("t.ldh", own)])), Vec::<String>::new());
    let actor = "record E { b: u8 = S.level }\nvar g: u8 = 0\nactor K 8x8 {\n  let e = E()\n  g = e.b\n  loop { yield }\n}\npool ks: K[1]\nscene T {\n  spawn K in ks\n  loop { yield }\n}\n";
    let got = all(actor);
    assert_eq!(got.len(), 2, "{got:#?}");
    assert_eq!(
        got[0],
        "14:11 D-SCENE-NOT-CURRENT: K can be spawned in T, where S.level does not exist"
    );
    assert_eq!(got[1], "  11:20 the default of E.b names S.level");
}

// ---- (iii) a var read before it starts -------------------------------------

#[test]
fn an_initializer_reading_a_later_var_is_refused() {
    let d = diags("var x: u8 = later\nvar later: u8 = 1\n");
    assert_eq!(
        show(&d),
        [
            "11:13 D-VAR-NOT-STARTED: the initializer of var x reads var later, which has not started: vars start in declaration order, and later is declared after x"
        ]
    );
    assert_eq!(
        d[0].remedy.as_deref(),
        Some("declare var later before var x, or start x at a constant and set it in a script")
    );
}

#[test]
fn an_initializer_reading_its_own_var_is_refused() {
    let d = diags("var x: u8 = x + 1\n");
    assert_eq!(
        show(&d),
        [
            "11:13 D-VAR-NOT-STARTED: the initializer of var x reads var x itself, which has not started"
        ]
    );
    assert_eq!(
        d[0].remedy.as_deref(),
        Some("start x at a constant and set it in a script")
    );
}

#[test]
fn a_default_reading_a_later_var_is_refused_at_the_var() {
    assert_eq!(
        all("record D { a: u8 = lvl }\nvar d: D\nvar d2: D = D()\nvar lvl: u8 = 5\nvar d3: D\n"),
        [
            "12:5 D-VAR-NOT-STARTED: the start of var d reads var lvl, which has not started: vars start in declaration order, and lvl is declared after d",
            "  11:20 the default of D.a reads lvl",
            "13:13 D-VAR-NOT-STARTED: the initializer of var d2 reads var lvl, which has not started: vars start in declaration order, and lvl is declared after d2",
            "  11:20 the default of D.a reads lvl",
        ]
    );
}

#[test]
fn a_fn_reading_a_later_var_is_refused_at_the_call() {
    assert_eq!(
        all("fn f() -> u8 {\n  return later\n}\nvar y: u8 = f()\nvar later: u8 = 1\n"),
        [
            "14:13 D-VAR-NOT-STARTED: the initializer of var y reads var later, which has not started: vars start in declaration order, and later is declared after y",
            "  12:10 fn f reads later"
        ]
    );
}

/// A parameter's default is read at a call that leaves it out, and only
/// there.
#[test]
fn a_left_out_parameter_default_reading_a_later_var_is_refused() {
    let got = all(
        "fn g(n: u8 = later) -> u8 {\n  return n\n}\nvar z: u8 = g()\nvar z2: u8 = g(1)\nvar later: u8 = 1\n",
    );
    assert_eq!(
        got,
        [
            "14:13 D-VAR-NOT-STARTED: the initializer of var z reads var later, which has not started: vars start in declaration order, and later is declared after z",
            "  11:14 the default of parameter n of fn g reads later"
        ]
    );
}

/// An earlier `var`, a later `let`, a later var in a stored template's
/// hole (read where the template is shown, 03 ▸ Templates), and a later
/// var read in a body or by a default reached in one are all clean.
#[test]
fn what_starts_first_or_is_read_later_is_clean() {
    let src = "var lvl: u8 = 5\nrecord C { b: u8 = lvl, c: u8 = late }\nvar c: C = C(c: 1)\nvar a: u8 = lvl + K\nlet K: u8 = 2\nvar m: text = \"{late}\"\nvar late: u8 = 1\nproc p() {\n  let x = C()\n  a = x.c + late\n}\n";
    assert_eq!(all(src), Vec::<String>::new());
}

/// Vars start file by file in the program's order.
#[test]
fn a_var_of_a_later_file_has_not_started() {
    let early = ("a.ldh", "var x: u8 = y\n");
    let late = (
        "b.ldh",
        "var y: u8 = 1\nscene S {\n  loop { yield }\n}\nstart S\n",
    );
    let got = show(&diags_files(&[early, late]));
    assert_eq!(
        got,
        [
            "1:13 D-VAR-NOT-STARTED: the initializer of var x reads var y, which has not started: vars start in declaration order, and y is declared after x"
        ]
    );
    let got = show(&diags_files(&[late, early]));
    assert_eq!(got, Vec::<String>::new());
}

/// A top-level `let` that reads a var through a default is
/// D-LET-NOT-CONSTANT, whatever the order.
#[test]
fn a_let_reading_a_var_through_a_default_is_not_constant() {
    let got = all("var lvl: u8 = 5\nrecord D { a: u8 = lvl }\nlet K: D = D()\n");
    assert_eq!(
        got,
        [
            "13:12 D-LET-NOT-CONSTANT: let K is evaluated at compile time, so it cannot read var lvl (D())"
        ]
    );
}

/// Each rule's refusal stands beside another error.
#[test]
fn the_refusals_stand_beside_another_error() {
    let got = all(&format!(
        "{Q}var q: Q\nrecord D {{ a: u8 = lvl }}\nvar d: D\nvar lvl: u8 = 5\nvar bad: u8 = nosuch\n"
    ));
    let codes: Vec<&str> = got
        .iter()
        .filter(|l| !l.starts_with(' '))
        .map(|l| l.split(' ').nth(1).unwrap_or(""))
        .collect();
    assert_eq!(
        codes,
        [
            "D-PROC-IN-EXPRESSION:",
            "D-VAR-NOT-STARTED:",
            "D-UNKNOWN-NAME:"
        ],
        "{got:#?}"
    );
}

/// A `fn` the start calls runs its own constructions' defaults: a later
/// var read there is read before it starts, and a let reaching it reads
/// run-time state.
#[test]
fn a_fns_construction_reaching_a_var_counts_for_a_var_and_a_let() {
    let decls = "record D { a: u8 = lvl }\nfn mkd() -> u8 {\n  let d = D()\n  return d.a\n}\n";
    assert_eq!(
        all(&format!("{decls}var y: u8 = mkd()\nvar lvl: u8 = 5\n")),
        [
            "16:13 D-VAR-NOT-STARTED: the initializer of var y reads var lvl, which has not started: vars start in declaration order, and lvl is declared after y",
            "  11:20 the default of D.a reads lvl"
        ]
    );
    let got = all(&format!("var lvl: u8 = 5\n{decls}let K: u8 = mkd()\n"));
    assert_eq!(
        got,
        [
            "17:13 D-LET-NOT-CONSTANT: let K is evaluated at compile time, so it cannot read var lvl (mkd())"
        ]
    );
}

/// `n` stored templates each naming a scene's field, all shown in one
/// other scene, and `n` vars starting at a record's defaults and reading
/// a fn: each body's names are found once, and each start walks only
/// what it reaches.
fn many_starts(n: usize) -> String {
    let mut s = String::from(
        "scene Level {\n  score: u8 = 0\n  wait 1\n}\nvar base: u8 = 1\nfn f() -> u8 {\n  return base\n}\nrecord D { a: u8 = f() }\n",
    );
    for i in 0..n {
        s.push_str(&format!(
            "let M{i}: text = \"S {{Level.score}}\"\nvar v{i}: D\nvar w{i}: u8 = f()\n"
        ));
    }
    s.push_str("scene Title {\n");
    for i in 0..n {
        s.push_str(&format!("  text M{i} at (0, 0)\n"));
    }
    s.push_str("  wait 1\n  goto Level\n}\nstart Title\n");
    s
}

fn millis(src: &str) -> u128 {
    let parses = [ldh_syntax::check("t.ldh", src)];
    let start = std::time::Instant::now();
    let _ = ldh_check::check(&parses);
    start.elapsed().as_millis()
}

#[test]
#[ignore = "pre-release: measures time"]
fn prerelease_timing_start_rules_and_stored_templates_are_linear() {
    let small = millis(&many_starts(500)).max(20);
    let big = millis(&many_starts(2000));
    eprintln!("starts and stored templates 500: {small} ms, 2000: {big} ms");
    assert!(big <= small * 8, "500: {small} ms, 2000: {big} ms");
}
