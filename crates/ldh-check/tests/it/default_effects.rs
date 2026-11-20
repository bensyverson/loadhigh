//! A construction runs the defaults it leaves out (03 ▸ Records; question
//! 558 (b)): a record's or a payload variant's left-out fields, a call's
//! left-out parameters, a left-out field with no default at its type's
//! defaults, and a spawn's left-out fields. So the body that builds the
//! value has their effects, for every rule that reads a body's effects:
//! D-FN-IMPURE (leaf `Tm5MuV`; found by leaf `F4Deas`), D-FINALLY-EFFECT,
//! and the closed facts its callers read. A default that only reads, or a
//! field the construction gives, adds nothing.

use ldh_diag::Diagnostic;

use super::rv101_probes::diags_files;

/// Lines 1 to 10: a scene, a counter and a proc that bumps it. A test's
/// own declarations start on line 11.
const BASE: &str = "scene S {\n  level: u8 = 1\n  loop { yield }\n}\nstart S\nvar cnt: u8 = 0\nproc bump() -> u8 {\n  cnt += 1\n  return cnt\n}\n";

fn diags(decls: &str) -> Vec<Diagnostic> {
    diags_files(&[("t.ldh", &format!("{BASE}{decls}"))])
}

/// Each diagnostic as `line:col CODE: message`.
fn all(decls: &str) -> Vec<String> {
    diags(decls)
        .iter()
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

fn clean(decls: &str) {
    assert_eq!(all(decls), Vec::<String>::new(), "{decls}");
}

const Q: &str = "record Q { a: u8 = bump() }\n";

// ---- D-FN-IMPURE --------------------------------------------------------------

#[test]
fn a_fn_that_constructs_a_record_whose_left_out_default_calls_a_proc_is_impure() {
    let d = diags(&format!("{Q}fn mk() -> Q {{\n  return Q()\n}}\n"));
    let shown: Vec<String> = d
        .iter()
        .map(|d| {
            format!(
                "{}:{} {}: {}",
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message
            )
        })
        .collect();
    assert_eq!(
        shown,
        ["13:10 D-FN-IMPURE: fn mk writes field cnt at :13, through the default of Q.a"]
    );
    // The fix makes it a proc, as for any impure fn called only as a
    // statement or a whole right-hand side.
    assert!(!d[0].fixes.is_empty(), "{:?}", d[0]);
}

#[test]
fn a_fn_that_gives_the_field_is_clean() {
    clean(&format!("{Q}fn mk() -> Q {{\n  return Q(a: 1)\n}}\n"));
}

#[test]
fn a_fn_whose_left_out_default_only_reads_is_clean() {
    clean("record Q { a: u8 = cnt }\nfn mk() -> Q {\n  return Q()\n}\n");
}

#[test]
fn a_bare_payload_variant_runs_its_defaults() {
    assert_eq!(
        all("union M { On(level: u8 = bump()), Off }\nfn mk() -> M {\n  return .On\n}\n"),
        ["13:10 D-FN-IMPURE: fn mk writes field cnt at :13, through the default of M.On.level"]
    );
}

#[test]
fn a_payload_variant_called_with_the_field_left_out_runs_its_default() {
    assert_eq!(
        all(
            "union M { On(level: u8 = bump(), k: u8), Off }\nfn mk() -> M {\n  return M.On(k: 1)\n}\n"
        ),
        ["13:10 D-FN-IMPURE: fn mk writes field cnt at :13, through the default of M.On.level"]
    );
}

#[test]
fn a_nested_default_reaches_the_inner_default() {
    assert_eq!(
        all(&format!(
            "{Q}record R {{ q: Q = Q() }}\nfn mk() -> R {{\n  return R()\n}}\n"
        )),
        ["14:10 D-FN-IMPURE: fn mk writes field cnt at :14, through the default of R.q"]
    );
}

#[test]
fn a_left_out_parameter_default_that_calls_an_impure_fn_makes_the_caller_impure() {
    let src = "fn w() -> u8 {\n  cnt = 2\n  return 1\n}\nfn f(n: u8 = w()) -> u8 {\n  return n\n}\nfn g() -> u8 {\n  return f()\n}\nfn h() -> u8 {\n  return f(1)\n}\n";
    assert_eq!(
        all(src),
        [
            // As a proc, w() would stand inside f's default.
            "12:3 D-FN-IMPURE: fn w writes field cnt at :12; not fixable: w() is called inside an expression at :15",
            "19:10 D-FN-IMPURE: fn g writes field cnt at :19, through the default of parameter n of fn f",
        ]
    );
}

#[test]
fn a_fn_that_calls_such_a_fn_is_impure_too() {
    let shown = all(&format!(
        "{Q}fn mk() -> Q {{\n  return Q()\n}}\nfn use_it() -> u8 {{\n  let q = mk()\n  return q.a\n}}\n"
    ));
    assert_eq!(
        shown,
        [
            "13:10 D-FN-IMPURE: fn mk writes field cnt at :13, through the default of Q.a",
            "16:11 D-FN-IMPURE: fn use_it calls impure fn mk() at :16",
        ]
    );
}

/// The spawning proc's closed facts write what the default's proc writes,
/// so passing that place to it by value is refused. A spawn runs every
/// default of its kind, the ones its arguments give included, before it
/// sets the arguments (rulings ▸ Fifty-fifth round 3), so `spawn A(hp: 1)`
/// runs `bump()` too: this test held it clean until review rv186 F6.
#[test]
fn a_spawn_runs_every_field_default_of_the_kind() {
    for spawn in ["spawn A", "spawn A(hp: 1)"] {
        let src = format!(
            "actor A 8x8 {{\n  hp: u8 = bump()\n  loop {{ yield }}\n}}\nproc s(x: u8) {{\n  {spawn}\n}}\nproc u() {{\n  s(cnt)\n}}\n"
        );
        let shown = all(&src);
        assert!(
            shown.iter().any(|d| d.starts_with("19:3 D-EXCLUSIVITY")),
            "{spawn}: {shown:?}"
        );
    }
}

/// A protocol spawn makes the kind of whichever pool is passed, so it runs
/// every conformer's defaults (review rv189 F1): here only the second
/// conformer's writes `cnt`.
#[test]
fn a_protocol_spawn_runs_every_conformers_defaults() {
    let src = "protocol P { hp: u8 }\nactor C: P 8x8 {\n  hp: u8 = 1\n  loop { yield }\n}\nactor A: P 8x8 {\n  hp: u8 = bump()\n  loop { yield }\n}\npool as_: A[2]\nproc s(x: u8, p: pool P) {\n  spawn P(hp: 1) in p\n}\nproc u() {\n  s(cnt, as_)\n}\n";
    let shown = all(src);
    assert!(
        shown.iter().any(|d| d.starts_with("25:3 D-EXCLUSIVITY")),
        "{shown:?}"
    );
}

/// The same protocol spawn with conformers whose defaults write nothing.
#[test]
fn a_protocol_spawn_of_conformers_with_pure_defaults_is_clean() {
    clean(
        "protocol P { hp: u8 }\nactor C: P 8x8 {\n  hp: u8 = 1\n  loop { yield }\n}\nactor A: P 8x8 {\n  hp: u8 = 2\n  loop { yield }\n}\npool as_: A[2]\nproc s(x: u8, p: pool P) {\n  spawn P(hp: 1) in p\n}\nproc u() {\n  s(cnt, as_)\n}\n",
    );
}

// ---- D-FINALLY-EFFECT ---------------------------------------------------------

#[test]
fn a_finally_that_constructs_a_record_whose_default_emits_is_refused() {
    let src = "event Hit\nproc boom() -> u8 {\n  emit Hit\n  return 1\n}\nrecord P { a: u8 = boom() }\nscene T {\n  race {\n    wait 1\n  } with {\n    wait 2\n  } finally {\n    let p = P()\n  }\n  loop { yield }\n}\n";
    assert_eq!(
        all(src),
        ["23:13 D-FINALLY-EFFECT: finally block calls P(), which reaches emit Hit in boom at :13"]
    );
}

#[test]
fn a_finally_that_gives_the_field_is_clean() {
    clean(
        "event Hit\nproc boom() -> u8 {\n  emit Hit\n  return 1\n}\nrecord P { a: u8 = boom() }\nscene T {\n  race {\n    wait 1\n  } with {\n    wait 2\n  } finally {\n    let p = P(a: 1)\n  }\n  loop { yield }\n}\n",
    );
}

// ---- D-RECURSION is the callables' own ----------------------------------------

#[test]
fn a_cycle_through_a_default_is_reported_once() {
    // default_cycles.rs reports it; the effect pass's own D-RECURSION
    // follows calls between callables only.
    let src = "fn f(n: u8 = g()) -> u8 {\n  return n\n}\nfn g() -> u8 {\n  return f()\n}\n";
    assert_eq!(
        all(src),
        ["14:4 D-RECURSION: fn g calls itself via the default of parameter n of fn f"]
    );
}

#[test]
fn a_spawn_runs_the_type_defaults_of_a_field_with_none() {
    let src = format!(
        "{Q}actor A 8x8 {{\n  q: Q\n  loop {{ yield }}\n}}\nproc s(x: u8) {{\n  spawn A\n}}\nproc u() {{\n  s(cnt)\n}}\n"
    );
    let shown = all(&src);
    assert!(
        shown.iter().any(|d| d.starts_with("20:3 D-EXCLUSIVITY")),
        "{shown:?}"
    );
}

#[test]
fn a_call_statement_runs_the_parameter_defaults_it_leaves_out() {
    let src = "event Hit\nproc boom() -> u8 {\n  emit Hit\n  return 1\n}\nrecord P { a: u8 = boom() }\nproc go(p: P = P()) {\n  cnt = p.a\n}\nscene T {\n  race {\n    wait 1\n  } with {\n    wait 2\n  } finally {\n    go()\n    go(p: P(a: 1))\n  }\n  loop { yield }\n}\n";
    assert_eq!(
        all(src),
        ["26:5 D-FINALLY-EFFECT: finally block calls go(), which reaches emit Hit in boom at :13"]
    );
}
