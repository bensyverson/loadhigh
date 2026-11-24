//! Review rv108's fixes to the start rules (question 558 (b)), beyond its
//! probes (rv108_probes.rs): a bare payload variant is a construction
//! everywhere a construction is judged, never in a pattern; a table row's
//! left-out defaults are ROM data, held to a top-level `let`'s rule; a
//! field with no default starts at its type's defaults; a read of a
//! stored template's `var` names its holes only where it can show the
//! template; a `fn`'s constructions count at a `var`'s start.

use ldh_diag::Diagnostic;

use super::rv101_probes::diags_files;

/// Lines 1 to 10, as start_rules.rs's: a scene with a field, a counter and
/// a proc that bumps it. A test's own declarations start on line 11.
const BASE: &str = "scene S {\n  level: u8 = 1\n  loop { yield }\n}\nstart S\nvar cnt: u8 = 0\nproc bump() -> u8 {\n  cnt += 1\n  return cnt\n}\n";

fn diags(decls: &str) -> Vec<Diagnostic> {
    diags_files(&[("t.ldh", &format!("{BASE}{decls}"))])
}

/// Each diagnostic as `line:col CODE: message`, then each label as
/// `  line:col label`.
fn all(decls: &str) -> Vec<String> {
    let mut out = Vec::new();
    for d in diags(decls) {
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

fn codes(decls: &str) -> Vec<String> {
    diags(decls)
        .iter()
        .map(|d| d.code.name().to_owned())
        .collect()
}

// ---- F2: a bare payload variant ---------------------------------------------

/// A pattern matches a variant and constructs nothing, so its defaults are
/// not run there: a match in a scene other than the field's stays clean.
#[test]
fn a_patterns_variant_reaches_no_default() {
    let src = "union M { On(level: u8 = S.level), Off }\nscene T {\n  m: M = .Off\n  match m {\n    .On(l) => { cnt = l }\n    .Off => { cnt = 0 }\n  }\n  loop { yield }\n}\n";
    assert_eq!(codes(src), Vec::<String>::new());
}

/// An `is` test names a variant and constructs nothing either.
#[test]
fn an_is_tests_variant_reaches_no_default() {
    for test in ["m is .On", "m is M.On"] {
        let src = format!(
            "union M {{ On(level: u8 = S.level), Off }}\nscene T {{\n  m: M = .Off\n  if {test} {{\n    cnt = 1\n  }}\n  loop {{ yield }}\n}}\n"
        );
        assert_eq!(codes(&src), Vec::<String>::new(), "{src}");
    }
}

/// A bare variant in a `fn` a top-level `let` calls is searched as the
/// `fn`'s other constructions are.
#[test]
fn a_bare_variant_in_a_fn_a_let_calls_is_not_constant() {
    let src =
        "union M { On(level: u8 = cnt), Off }\nfn f() -> M {\n  return .On\n}\nlet K: M = f()\n";
    assert_eq!(codes(src), ["D-LET-NOT-CONSTANT"]);
}

/// The message and label at a bare variant are a construction's.
#[test]
fn a_bare_variants_proc_is_refused_as_its_constructions_is() {
    assert_eq!(
        all("union M { On(level: u8 = bump()), Off }\nvar m: M = .On\n"),
        [
            "12:12 D-PROC-IN-EXPRESSION: bump() in the default of M.On.level would run at power-on, when var m starts, outside every trail",
            "  11:26 the default of M.On.level"
        ]
    );
}

// ---- F3: a table row's left-out defaults ------------------------------------

/// The proc case's message, at the column list, the call labeled.
#[test]
fn a_table_leaving_out_a_default_that_calls_a_proc_is_refused() {
    assert_eq!(
        all("record L { t: u8, n: u8 = bump() }\ntable ls: L (t) {\n  A: 1\n  B: 2\n}\n"),
        [
            "12:14 D-TABLE-NOT-CONSTANT: table ls is in ROM, built at compile time, so the default of L.n it leaves out cannot read proc bump (bump())",
            "  11:27 the default of L.n"
        ]
    );
}

/// A var a `fn` in the default reads, a run-time built-in, and a
/// construction in the default whose own default reads a var.
#[test]
fn a_tables_default_reading_run_time_state_is_refused() {
    let cases = [
        "fn cur() -> u8 {\n  return cnt\n}\nrecord L { t: u8, n: u8 = cur() }\ntable ls: L (t) {\n  A: 1\n}\n",
        "record L { t: u8, n: u32 = ticks }\ntable ls: L (t) {\n  A: 1\n}\n",
        "record P { a: u8 = cnt }\nrecord L { t: u8, p: P = P() }\ntable ls: L (t) {\n  A: 1\n}\n",
    ];
    for src in cases {
        assert_eq!(codes(src), ["D-TABLE-NOT-CONSTANT"], "{src}");
    }
}

/// A table's scene field is D-SCENE-NOT-CURRENT's, as a `let`'s is.
#[test]
fn a_tables_default_naming_a_scene_field_is_not_current() {
    assert_eq!(
        all("record L { t: u8, n: u8 = S.level }\ntable ls: L (t) {\n  A: 1\n}\n"),
        [
            "12:14 D-SCENE-NOT-CURRENT: table ls names S.level, which exists only while S is current",
            "  11:27 the default of L.n names S.level"
        ]
    );
}

/// A constant default, a default the columns give, a stored template's
/// hole (read where it is shown) and a table of no rows are clean.
#[test]
fn a_tables_constant_or_given_defaults_are_clean() {
    let cases = [
        "let LIM: u8 = 3\nfn twice(x: u8) -> u8 {\n  return x * 2\n}\nrecord L { t: u8, n: u8 = twice(LIM) }\ntable ls: L (t) {\n  A: 1\n}\n",
        "record L { t: u8, n: u8 = bump() }\ntable ls: L (t, n) {\n  A: 1 2\n}\n",
        "record L { t: u8, s: text = \"N{cnt}\" }\ntable ls: L (t) {\n  A: 1\n}\n",
    ];
    for src in cases {
        assert_eq!(codes(src), Vec::<String>::new(), "{src}");
    }
}

// ---- F4: a field with no default --------------------------------------------

/// A union's first variant's payload, and an array of records.
#[test]
fn an_actors_union_or_array_field_with_no_default_reaches_its_types_defaults() {
    let spawned = |decl: &str, field: &str| {
        format!(
            "{decl}actor K 8x8 {{\n  {field}\n  loop {{ yield }}\n}}\npool ks: K[1]\nscene T {{\n  spawn K in ks\n  loop {{ yield }}\n}}\n"
        )
    };
    let union = spawned("union U { A(b: u8 = S.level), B }\n", "u: U");
    let array = spawned("record E { b: u8 = S.level }\n", "es: E[2]");
    assert_eq!(codes(&union), ["D-SCENE-NOT-CURRENT"], "{union}");
    assert_eq!(codes(&array), ["D-SCENE-NOT-CURRENT"], "{array}");
}

/// The scene's own field is current in it.
#[test]
fn a_scenes_field_whose_type_names_its_own_field_is_clean() {
    let src = "record E { b: u8 = T.x }\nscene T {\n  x: u8 = 1\n  e: E\n  loop { yield }\n}\n";
    assert_eq!(codes(src), Vec::<String>::new());
}

/// A proc in the default stands at a spawn, as `e: E = E()` does there.
#[test]
fn a_proc_in_a_field_types_default_stands_at_a_spawn() {
    let src = "record E { b: u8 = bump() }\nactor K 8x8 {\n  e: E\n  loop { yield }\n}\npool ks: K[1]\nscene T {\n  spawn K in ks\n  loop { yield }\n}\n";
    assert_eq!(codes(src), Vec::<String>::new());
}

// ---- F5: a read that shows a stored template ---------------------------------

/// The whole value, and the template's own field, still name its holes.
#[test]
fn reading_the_template_or_the_whole_record_still_names_its_holes() {
    let r = "record R { t: text, n: u8 }\nvar r: R = R(t: \"L{S.level}\", n: 1)\n";
    for read in [
        "let c: R = r\n  cnt = c.n",
        "let s: text = r.t\n  cnt = s.len",
    ] {
        let src = format!("{r}scene T {{\n  {read}\n  loop {{ yield }}\n}}\n");
        assert_eq!(codes(&src), ["D-SCENE-NOT-CURRENT"], "{src}");
    }
}

/// A table row's number beside its stored template is read as a var's is.
#[test]
fn reading_a_rows_number_beside_its_template_is_clean() {
    let r = "record R { t: text, n: u8 }\ntable ls: R (t, n) {\n  A: \"L{S.level}\" 1\n}\n";
    let scene = |read: &str| format!("{r}scene T {{\n  {read}\n  loop {{ yield }}\n}}\n");
    for read in ["cnt = ls.A.n", "cnt = ls[0].n"] {
        let src = scene(read);
        assert_eq!(codes(&src), Vec::<String>::new(), "{src}");
    }
    let shown = scene("let s: text = ls.A.t\n  cnt = s.len");
    assert_eq!(codes(&shown), ["D-SCENE-NOT-CURRENT"], "{shown}");
}

// ---- F6: a fn's construction at a var's start --------------------------------

/// The call in the initializer, the default's call labeled.
#[test]
fn a_var_reaching_a_proc_through_a_fns_construction_is_refused_at_the_call() {
    assert_eq!(
        all(
            "record Q { a: u8 = bump() }\nfn mk() -> u8 {\n  let q = Q()\n  return q.a\n}\nvar y: u8 = mk()\n"
        ),
        [
            // The fn runs the proc too (leaf Tm5MuV): its own half. And its
            // only call starts a top-level `var`, where a proc cannot
            // stand, so the conversion is withheld (leaf yBwCvW).
            "13:11 D-FN-IMPURE: fn mk writes field cnt at :13, through the default of Q.a; not fixable: mk() is called in a top-level `var`'s start",
            "16:13 D-PROC-IN-EXPRESSION: bump() in the default of Q.a would run at power-on, when var y starts, outside every trail",
            "  11:20 the default of Q.a"
        ]
    );
}

/// A `fn` the var calls that calls a proc directly is D-FN-IMPURE at the
/// `fn` alone: only a default's proc is the `var`'s.
#[test]
fn a_fns_own_proc_call_is_the_fns_alone() {
    let src = "fn mk() -> u8 {\n  return bump()\n}\nvar y: u8 = mk()\n";
    let lines: Vec<String> = all(src)
        .into_iter()
        .filter(|l| !l.starts_with(' '))
        .map(|l| {
            let head: Vec<&str> = l.split(' ').take(2).collect();
            head.join(" ").trim_end_matches(':').to_owned()
        })
        .collect();
    assert_eq!(
        lines,
        ["12:10 D-FN-IMPURE", "12:10 D-PROC-IN-EXPRESSION"],
        "{:?}",
        all(src)
    );
}

// ---- F1: linear --------------------------------------------------------------

/// `n` vars, each calling one fn that reads `n` vars declared before them
/// all: no var's start reads one early, and each fn body is summarized
/// once.
#[test]
#[ignore = "pre-release: measures time"]
fn prerelease_timing_rv108_vars_calling_a_fn_of_many_reads_are_linear() {
    let small = millis(&vars_calling_wide_fn(500)).max(20);
    let big = millis(&vars_calling_wide_fn(2000));
    eprintln!("vars calling a fn of many reads 500: {small} ms, 2000: {big} ms");
    assert!(big <= small * 8, "500: {small} ms, 2000: {big} ms");
}

/// `n` vars, each built by a fn whose construction reaches a default that
/// calls one long fn: the D-PROC-IN-EXPRESSION walk follows fn bodies now.
#[test]
#[ignore = "pre-release: measures time"]
fn prerelease_timing_rv108_vars_reaching_a_long_fn_through_a_default_are_linear() {
    let small = millis(&vars_through_default(500)).max(20);
    let big = millis(&vars_through_default(2000));
    eprintln!("vars reaching a long fn through a default 500: {small} ms, 2000: {big} ms");
    assert!(big <= small * 8, "500: {small} ms, 2000: {big} ms");
}

fn millis(src: &str) -> u128 {
    let parses = [ldh_syntax::check("t.ldh", src)];
    let start = std::time::Instant::now();
    let _ = ldh_check::check(&parses);
    start.elapsed().as_millis()
}

fn vars_calling_wide_fn(n: usize) -> String {
    let mut s = String::new();
    for i in 0..n {
        s.push_str(&format!("var b{i}: u8 = 1\n"));
    }
    s.push_str("fn wide() -> u8 {\n  var t: u8 = 0\n");
    for i in 0..n {
        s.push_str(&format!("  t = t + b{i}\n"));
    }
    s.push_str("  return t\n}\n");
    for i in 0..n {
        s.push_str(&format!("var w{i}: u8 = wide()\n"));
    }
    s.push_str("scene S {\n  loop { yield }\n}\nstart S\n");
    s
}

fn vars_through_default(n: usize) -> String {
    let mut s = String::from("var base: u8 = 1\nfn big() -> u8 {\n  var t: u8 = base\n");
    for _ in 0..n {
        s.push_str("  t = t + base\n");
    }
    s.push_str("  return t\n}\nrecord Q { a: u8 = big() }\nfn mk() -> u8 {\n  let q = Q()\n  return q.a\n}\n");
    for i in 0..n {
        s.push_str(&format!("var w{i}: u8 = mk()\n"));
    }
    s.push_str("scene S {\n  loop { yield }\n}\nstart S\n");
    s
}

/// `n` top-level `let`s, each calling one fn of `n` statements over a
/// `let`: the effect facts name no run-time read, so D-LET-NOT-CONSTANT
/// searches the body, once for all of them (const_let.rs ▸ Memo).
/// Measured before, debug build: 500 433 ms, 2000 5243 ms.
#[test]
#[ignore = "pre-release: measures time"]
fn prerelease_timing_rv108_lets_calling_one_long_fn_are_linear() {
    let small = millis(&lets_calling_fn(500)).max(20);
    let big = millis(&lets_calling_fn(2000));
    eprintln!("lets calling one long fn 500: {small} ms, 2000: {big} ms");
    assert!(big <= small * 8, "500: {small} ms, 2000: {big} ms");
}

fn lets_calling_fn(n: usize) -> String {
    let mut s = String::from("let base: u8 = 1\nfn big() -> u8 {\n  var t: u8 = base\n");
    for _ in 0..n {
        s.push_str("  t = t + base\n");
    }
    s.push_str("  return t\n}\n");
    for i in 0..n {
        s.push_str(&format!("let w{i}: u8 = big()\n"));
    }
    s.push_str("scene S {\n  loop { yield }\n}\nstart S\n");
    s
}
