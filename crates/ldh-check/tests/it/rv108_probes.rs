//! Review rv108: probes of e49b7420 (question 558 (b): a top-level var's
//! start), 149f25e6 (`hud top N overlay R`) and 52ab975e (D-ASSET-SIZE,
//! D-BLIT-OUTSIDE-MAP).

use super::rv101_probes::diags_files;

/// Lines 1 to 10, as start_rules.rs's: a scene with a field, a counter and
/// a proc that bumps it. A probe's own declarations start on line 11.
const BASE: &str = "scene S {\n  level: u8 = 1\n  loop { yield }\n}\nstart S\nvar cnt: u8 = 0\nproc bump() -> u8 {\n  cnt += 1\n  return cnt\n}\n";

fn codes(decls: &str) -> Vec<String> {
    diags_files(&[("t.ldh", &format!("{BASE}{decls}"))])
        .iter()
        .map(|d| d.code.name().to_owned())
        .collect()
}

// ---- F1: each var's start walks the fn bodies it reaches anew ---------------

/// `n` vars each calling one fn of `n` statements: start_order.rs walks
/// the fn's body once per var (walk_start's `seen` is per var), so the
/// check is quadratic. Measured 2026-11-15, debug build: n = 500 0.6 s,
/// 1000 2.1 s, 2000 8.0 s; 10 vars over a fn of 2n statements, or n vars
/// over one of 10, stay linear. Linear since each reached body is
/// summarized once (start_walk.rs ▸ Reach).
#[test]
#[ignore = "pre-release: measures time"]
fn prerelease_rv108_f1_vars_calling_one_long_fn_are_linear() {
    let small = millis(&many_vars_one_big_fn(500)).max(20);
    let big = millis(&many_vars_one_big_fn(2000));
    eprintln!("vars calling one long fn 500: {small} ms, 2000: {big} ms");
    assert!(big <= small * 8, "500: {small} ms, 2000: {big} ms");
}

/// `n` vars of one record of `n` defaults: green on 2026-11-15 (n = 500
/// 32 ms, 1000 59 ms, 2000 120 ms).
#[test]
#[ignore = "pre-release: measures time"]
fn prerelease_rv108_vars_of_a_wide_record_are_linear() {
    let small = millis(&many_vars_wide_record(500)).max(20);
    let big = millis(&many_vars_wide_record(2000));
    eprintln!("vars of a wide record 500: {small} ms, 2000: {big} ms");
    assert!(big <= small * 8, "500: {small} ms, 2000: {big} ms");
}

// ---- F2: a payload variant written bare leaves its fields out too ----------

/// 03 ▸ Unions (Revision 32): "A variant whose every field has a default
/// may be written bare." `.On` and `M.On` are no CallExpr, so
/// start_reach.rs ▸ left_out reaches no default through them: each of
/// these checked clean on 2026-11-15, while `M.On()` is refused.
#[test]
fn rv108_f2_a_bare_payload_variant_reaches_its_defaults() {
    let cases = [
        (
            "union M { On(level: u8 = bump()), Off }\nvar m: M = .On\n",
            "D-PROC-IN-EXPRESSION",
        ),
        (
            "union M { On(level: u8 = bump()), Off }\nvar m: M = M.On\n",
            "D-PROC-IN-EXPRESSION",
        ),
        (
            "union M { On(level: u8 = later), Off }\nvar m: M = .On\nvar later: u8 = 1\n",
            "D-VAR-NOT-STARTED",
        ),
        (
            "union M { On(level: u8 = S.level), Off }\nvar m: M = .On\n",
            "D-SCENE-NOT-CURRENT",
        ),
        (
            "union M { On(level: u8 = cnt), Off }\nlet K: M = .On\n",
            "D-LET-NOT-CONSTANT",
        ),
        (
            "union M { On(level: u8 = S.level), Off }\nscene T {\n  let m: M = .On\n  loop { yield }\n}\n",
            "D-SCENE-NOT-CURRENT",
        ),
    ];
    let mut wrong = Vec::new();
    for (src, code) in cases {
        let got = codes(src);
        if got != [code] {
            wrong.push(format!("{src}=> {got:?}, expected [{code}]"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// ---- F3: a table row's left-out field defaults -------------------------------

/// A table is ROM, built at compile time (03 ▸ Tables), yet a row that
/// leaves out a field whose default calls a proc, reads a var or names a
/// scene's field checked clean on 2026-11-15. The interpreter calls the
/// proc at each read of the cell: `ls.A.n`, `ls.B.n`, `ls.A.n` read 1, 2,
/// 3 (`ldh run` of the first program with those reads in its scene, a
/// debug check on `3 * 100`).
#[test]
fn rv108_f3_a_table_rows_left_out_default_is_held_to_rom() {
    let cases = [
        "record L { t: u8, n: u8 = bump() }\ntable ls: L (t) {\n  A: 1\n}\n",
        "record L { t: u8, n: u8 = cnt }\ntable ls: L (t) {\n  A: 1\n}\n",
        "record L { t: u8, n: u8 = S.level }\ntable ls: L (t) {\n  A: 1\n}\n",
    ];
    let mut wrong = Vec::new();
    for src in cases {
        if codes(src).is_empty() {
            wrong.push(src);
        }
    }
    assert!(wrong.is_empty(), "checked clean:\n{}", wrong.join("\n"));
}

// ---- F4: a field with no default starts at its type's defaults ------------

/// An actor's or a scene's field with no default starts at its record
/// type's defaults (03 ▸ Records, "as if written `R()`"), but
/// scene_current_calls.rs follows defaults only from a construction and
/// a top-level var's start: `e: E = E()` is refused, `e: E` checked clean
/// (2026-11-15).
#[test]
fn rv108_f4_a_field_with_no_default_names_its_types_defaults() {
    let e = "record E { b: u8 = S.level }\n";
    let actor = format!(
        "{e}actor K 8x8 {{\n  e: E\n  loop {{ yield }}\n}}\npool ks: K[1]\nscene T {{\n  spawn K in ks\n  loop {{ yield }}\n}}\n"
    );
    let scene = format!("{e}scene T {{\n  e: E\n  loop {{ yield }}\n}}\n");
    assert_eq!(codes(&actor), ["D-SCENE-NOT-CURRENT"], "{actor}");
    assert_eq!(codes(&scene), ["D-SCENE-NOT-CURRENT"], "{scene}");
}

// ---- F5: a read of a stored template's var that shows no template --------

/// Over-refusal: any read of a var whose initializer stores a template
/// names what the template's holes name, even a read of a number field
/// beside it that never reaches the template (scene_current_steps.rs ▸
/// stored_reads matches the NameRef). Refused on 2026-11-15 as
/// "T names S.level", labeled "var r names S.level".
#[test]
fn rv108_f5_reading_a_number_beside_a_stored_template_is_clean() {
    let src = "record R { t: text, n: u8 }\nvar r: R = R(t: \"L{S.level}\", n: 1)\nscene T {\n  cnt = r.n\n  loop { yield }\n}\n";
    assert_eq!(codes(src), Vec::<String>::new());
}

// ---- F6: a fn's construction whose default calls a proc -------------------

/// `fn mk` constructs `Q()`, whose left-out default calls proc `bump`:
/// the fn runs a proc (a direct `return bump()` is D-FN-IMPURE and
/// D-PROC-IN-EXPRESSION), and a var started by `mk()` runs it at
/// power-on (decl_calls.rs ▸ start_calls walked with no fn bodies). Both
/// checked clean on 2026-11-15; `let K: u8 = mk()` is D-LET-NOT-CONSTANT.
/// The var's half is refused since fix108; the fn's is below.
#[test]
fn rv108_f6_a_proc_through_a_fns_construction_is_refused() {
    let var = format!("{F6_Q}var y: u8 = mk()\n");
    assert!(
        codes(&var).iter().any(|c| c == "D-PROC-IN-EXPRESSION"),
        "{:?}",
        codes(&var)
    );
}

/// The fn's half: the effect pass does not count a construction's
/// left-out defaults in the body that builds it (leaf `Tm5MuV`).
#[test]
#[ignore = "rv108 F6, leaf Tm5MuV: a fn's construction's proc default is not counted as the fn's"]
fn rv108_f6_a_fn_whose_construction_calls_a_proc_is_impure() {
    assert!(!codes(F6_Q).is_empty(), "the fn alone checked clean");
}

const F6_Q: &str = "record Q { a: u8 = bump() }\nfn mk() -> u8 {\n  let q = Q()\n  return q.a\n}\n";

fn millis(src: &str) -> u128 {
    let parses = [ldh_syntax::check("t.ldh", src)];
    let start = std::time::Instant::now();
    let _ = ldh_check::check(&parses);
    start.elapsed().as_millis()
}

/// `n` vars each calling one fn whose body is `n` statements long.
fn many_vars_one_big_fn(n: usize) -> String {
    vars_calling_fn(n, n)
}

/// `vars` vars each calling one fn whose body is `body` statements long.
fn vars_calling_fn(vars: usize, body: usize) -> String {
    let mut s = String::from("var base: u8 = 1\nfn big() -> u8 {\n  var t: u8 = base\n");
    for _ in 0..body {
        s.push_str("  t = t + base\n");
    }
    s.push_str("  return t\n}\n");
    for i in 0..vars {
        s.push_str(&format!("var w{i}: u8 = big()\n"));
    }
    s.push_str("scene S {\n  loop { yield }\n}\nstart S\n");
    s
}

/// `n` vars of one record type of `n` fields, each with a default.
fn many_vars_wide_record(n: usize) -> String {
    let mut s = String::from("var base: u8 = 1\nrecord R {\n");
    for i in 0..n {
        s.push_str(&format!("  f{i}: u8 = base\n"));
    }
    s.push_str("}\n");
    for i in 0..n {
        s.push_str(&format!("var v{i}: R\n"));
    }
    s.push_str("scene S {\n  loop { yield }\n}\nstart S\n");
    s
}
