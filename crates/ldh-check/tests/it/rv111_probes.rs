//! Review rv111: probes of 47db2cba (review rv108's start-rule fixes:
//! start_walk.rs ▸ Reach summaries, const_let.rs's memo, table defaults,
//! bare variants, field type defaults). A red probe is a finding.

use super::rv101_probes::diags_files;

/// Lines 1 to 10, as rv108_probes.rs's: a scene with a field, a counter and
/// a proc that bumps it. A probe's own declarations start on line 11.
const BASE: &str = "scene S {\n  level: u8 = 1\n  loop { yield }\n}\nstart S\nvar cnt: u8 = 0\nproc bump() -> u8 {\n  cnt += 1\n  return cnt\n}\n";

fn show(decls: &str) -> Vec<String> {
    diags_files(&[("t.ldh", &format!("{BASE}{decls}"))])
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

fn codes(decls: &str) -> Vec<String> {
    diags_files(&[("t.ldh", &format!("{BASE}{decls}"))])
        .iter()
        .map(|d| d.code.name().to_owned())
        .collect()
}

// ---- F1: const_let's memo caches an answer found inside a cycle ------------

/// A fn and a record default reach each other: `a(1)` builds `R()`, whose
/// default `a(0)` reads `ticks` and stops. Not D-RECURSION (a cycle
/// through a default is not followed there; it is since F3's fix, so the
/// probes expect it too) and it terminates. The
/// search for `let K1` enters R.x while `a` is on its walk (`seen`), so
/// R.x reads nothing there, and Memo stores that partial None for every
/// later `let`: `let K2: R = R()` checks clean after K1 and is refused
/// before it. At 47db2cba^ (no memo) K2 was refused in both orders.
#[test]
fn rv111_f1_a_let_after_a_cycle_through_a_default_is_still_refused() {
    let cycle = "record R { x: u32 = a(0) }\nfn a(n: u8) -> u32 {\n  if n > 0 {\n    let r = R()\n    return r.x\n  }\n  return ticks\n}\n";
    let k1 = "let K1: u32 = a(1)\n";
    let k2 = "let K2: R = R()\n";
    let before = codes(&format!("{cycle}{k2}{k1}"));
    let after = codes(&format!("{cycle}{k1}{k2}"));
    // `a` reaching itself through R.x is D-RECURSION since rv111 F3's fix.
    assert_eq!(
        before,
        ["D-RECURSION", "D-LET-NOT-CONSTANT", "D-LET-NOT-CONSTANT"]
    );
    assert_eq!(
        after,
        before,
        "K2 after K1: {:?}",
        show(&format!("{cycle}{k1}{k2}"))
    );
}

/// The memo is shared with the tables, which are searched first: a
/// table's left-out default `a(1)` poisons R.x the same way, wherever the
/// `let` stands.
#[test]
fn rv111_f1_a_let_after_a_tables_cycle_through_a_default_is_still_refused() {
    let cycle = "record R { x: u32 = a(0) }\nfn a(n: u8) -> u32 {\n  if n > 0 {\n    let r = R()\n    return r.x\n  }\n  return ticks\n}\n";
    let k2 = "let K2: R = R()\n";
    let table = "record L { t: u8, n: u32 = a(1) }\ntable ls: L (t) {\n  A: 1\n}\n";
    let src = format!("{cycle}{k2}{table}");
    assert_eq!(
        codes(&src),
        ["D-RECURSION", "D-LET-NOT-CONSTANT", "D-TABLE-NOT-CONSTANT"],
        "{:?}",
        show(&src)
    );
}

// ---- F3 (pre-existing): a cycle through a default is not refused ----------

/// `var a = f()`, `f` builds `R()`, R.x's default calls `f`: endless, and
/// clean at 47db2cba and 47db2cba^. `ldh run` stops at power-on:
/// "unsupported: expressions, calls or types nested deeper than the
/// interpreter runs in tick 0, at `f()`".
#[test]
fn rv111_f3_a_fn_reaching_itself_through_a_default_is_refused() {
    let src = "record R { x: u8 = f() }\nfn f() -> u8 {\n  let r = R()\n  return r.x\n}\nvar a: u8 = f()\n";
    assert!(!codes(src).is_empty(), "checked clean");
}

// ---- What held ----------------------------------------------------------------

/// Context: one fn reached from a var declared before `later` and one
/// after, and from a `let`; each judged in its own context.
#[test]
fn rv111_one_fn_reached_from_several_contexts_is_judged_in_each() {
    assert_eq!(
        codes(
            "record R { x: u8 = later }\nfn f() -> u8 {\n  return R().x\n}\nvar a: u8 = f()\nvar later: u8 = 1\nvar b: u8 = f()\nlet K: u8 = f()\n"
        ),
        ["D-VAR-NOT-STARTED", "D-LET-NOT-CONSTANT"]
    );
}

/// Tables: through a fn, through a nested construction, one per table,
/// a let's constant and a fn over lets clean, a scene field once, a
/// number read beside a stored template clean and the template named.
#[test]
fn rv111_table_defaults_hold() {
    let cases: [(&str, &[&str]); 7] = [
        (
            "fn f() -> u8 {\n  return cnt\n}\nrecord L { t: u8, n: u8 = f() }\ntable ls: L (t) {\n  A: 1\n}\n",
            &["D-TABLE-NOT-CONSTANT"],
        ),
        (
            "record P { a: u8 = cnt }\nrecord L { t: u8, p: P = P() }\ntable ls: L (t) {\n  A: 1\n}\n",
            &["D-TABLE-NOT-CONSTANT"],
        ),
        (
            "record L { t: u8, n: u8 = cnt }\ntable ls: L (t) {\n  A: 1\n}\ntable ms: L (t) {\n  B: 2\n}\n",
            &["D-TABLE-NOT-CONSTANT", "D-TABLE-NOT-CONSTANT"],
        ),
        (
            "let Q: u8 = 3\nfn g() -> u8 {\n  return Q + 1\n}\nrecord L { t: u8, n: u8 = Q, m: u8 = g() }\ntable ls: L (t) {\n  A: 1\n}\n",
            &[],
        ),
        (
            "record L { t: u8, n: u8 = S.level }\ntable ls: L (t) {\n  A: 1\n  B: 2\n}\n",
            &["D-SCENE-NOT-CURRENT"],
        ),
        (
            "record L { t: u8, s: text = \"lv {S.level}\" }\ntable ls: L (t) {\n  A: 1\n}\nscene T {\n  let s: text = ls.A.s\n  cnt = s.len\n  loop { yield }\n}\n",
            &["D-SCENE-NOT-CURRENT"],
        ),
        (
            "record L { t: u8, s: text = \"lv {S.level}\" }\ntable ls: L (t) {\n  A: 1\n}\nscene T {\n  cnt = ls.A.t\n  loop { yield }\n}\n",
            &[],
        ),
    ];
    for (src, want) in cases {
        assert_eq!(codes(src), want, "{src}");
    }
}

/// Bare variants: through a fn, as an argument, in a `let`; a pattern's
/// and an `is` test's construct nothing.
#[test]
fn rv111_bare_variants_hold() {
    let cases: [(&str, &[&str]); 4] = [
        (
            "union M { On(level: u8 = later), Off }\nfn f() -> M {\n  return .On\n}\nvar a: M = f()\nvar later: u8 = 1\n",
            &["D-VAR-NOT-STARTED"],
        ),
        (
            "union M { On(level: u8 = later), Off }\nfn g(m: M) -> u8 {\n  return 1\n}\nvar k: u8 = g(.On)\nvar later: u8 = 1\n",
            &["D-VAR-NOT-STARTED"],
        ),
        (
            "union M { On(level: u32 = ticks), Off }\nfn f() -> M {\n  return .On\n}\nlet K: M = f()\n",
            &["D-LET-NOT-CONSTANT"],
        ),
        (
            "union M { On(level: u8 = bump()), Off }\nvar m: M = .Off\nproc p() {\n  if m is .On {\n    cnt = 1\n  }\n}\n",
            &[],
        ),
    ];
    for (src, want) in cases {
        assert_eq!(codes(src), want, "{src}");
    }
}

/// Field type defaults: an actor spawned only where the scene is current
/// and a scene's own field are clean, as `e: E = E()` is.
#[test]
fn rv111_field_type_defaults_where_current_are_clean() {
    for src in [
        "record E { b: u8 = T.level }\nactor K 8x8 {\n  e: E\n  loop { yield }\n}\npool ks: K[1]\nscene T {\n  level: u8 = 1\n  spawn K in ks\n  loop { yield }\n}\n",
        "record E { b: u8 = T.level }\nscene T {\n  level: u8 = 1\n  e: E\n  loop { yield }\n}\n",
    ] {
        assert_eq!(codes(src), Vec::<String>::new(), "{src}");
    }
}

// ---- F2: the summaries are quadratic in a chain of defaults ----------------

fn millis(src: &str) -> u128 {
    let parses = [ldh_syntax::check("t.ldh", src)];
    let start = std::time::Instant::now();
    let _ = ldh_check::check(&parses);
    start.elapsed().as_millis()
}

/// `n` vars and a chain of `n` records, each with a default reading one
/// var and a default constructing the next record; one var of the first.
fn record_chain(n: usize) -> String {
    let mut s = String::new();
    for i in 0..n {
        s.push_str(&format!("var v{i}: u8 = {i}\n"));
    }
    for i in 0..n {
        if i + 1 < n {
            s.push_str(&format!(
                "record R{i} {{ x: u8 = v{i}, n: R{} = R{}() }}\n",
                i + 1,
                i + 1
            ));
        } else {
            s.push_str(&format!("record R{i} {{ x: u8 = v{i} }}\n"));
        }
    }
    s.push_str("var top: R0\nscene S {\n  loop { yield }\n}\nstart S\n");
    s
}

/// `n` vars and a chain of `n` fns, each reading one var and calling the
/// next; one var calls the first.
fn fn_chain(n: usize) -> String {
    let mut s = String::new();
    for i in 0..n {
        s.push_str(&format!("var v{i}: u8 = {i}\n"));
    }
    for i in 0..n {
        if i + 1 < n {
            s.push_str(&format!(
                "fn f{i}() -> u8 {{\n  return v{i} + f{}()\n}}\n",
                i + 1
            ));
        } else {
            s.push_str(&format!("fn f{i}() -> u8 {{\n  return v{i}\n}}\n"));
        }
    }
    s.push_str("var top: u8 = f0()\nscene S {\n  loop { yield }\n}\nstart S\n");
    s
}

/// Reach::summaries copies every key a body reaches into the body's own
/// summary, so a chain of n bodies each holding one key costs n²/2.
/// Measured 2026-11-15, debug, load ~5: record chain n = 1000 / 4000,
/// 47db2cba^ 313 / 984 ms, 47db2cba 636 / 7555 ms. (The fn chain was
/// quadratic before, 666 / 7960 ms at 1000 / 4000, and is about twice
/// that now, 1073 / 18109 ms.) Fixed: each start walks the bodies from
/// its roots, entering only those that reach a read it reports; 235 /
/// 970 ms after the fix (debug, load ~8).
#[test]
#[ignore = "pre-release: measures time"]
fn prerelease_timing_rv111_f2_a_chain_of_defaults_is_linear() {
    let small = millis(&record_chain(1000)).max(20);
    let big = millis(&record_chain(4000));
    eprintln!("record chain 1000: {small} ms, 4000: {big} ms");
    assert!(big <= small * 8, "1000: {small} ms, 4000: {big} ms");
}

/// The record chain built in a body: since leaf `Tm5MuV` a construction
/// runs its left-out defaults in the effect facts (effects/starts.rs), so
/// each default of the chain held its transitive reads, as each fn of the
/// fn chain below did (closure.rs ▸ close_one); measured 2026-11-19,
/// debug, M5 Pro, 496 / 5555 ms at 1000 / 4000. Fixed: each body's closed
/// reads and writes share its callees' (effects/closed.rs; leaf `J5Ak0Y`),
/// 209 / 849 ms after.
#[test]
#[ignore = "pre-release: measures time"]
fn prerelease_timing_rv111_record_chain_built_in_a_body_is_linear() {
    let built = |n| {
        format!(
            "{}fn mk() -> u8 {{\n  let r = R0()\n  return r.x\n}}\n",
            record_chain(n)
        )
    };
    let small = millis(&built(1000)).max(20);
    let big = millis(&built(4000));
    eprintln!("record chain built in a body 1000: {small} ms, 4000: {big} ms");
    assert!(big <= small * 8, "1000: {small} ms, 4000: {big} ms");
}

/// The fn chain, quadratic before 47db2cba too, is linear as well (the
/// fix's criterion; this probe asserted nothing as written). It was red:
/// the start rules' walk is linear (the record chain above walks fn and
/// default bodies alike), but the effect facts held each callable's
/// transitive reads, n²/2 of them in this chain; measured 2026-11-15,
/// debug, load ~7, 665 / 8037 ms at 1000 / 4000, every sample of a
/// `sample` window in effects/closure.rs ▸ close_one (670 / 6658 ms on
/// 2026-11-19, M5 Pro). Fixed as the record chain above: 194 / 793 ms.
#[test]
#[ignore = "pre-release: measures time"]
fn prerelease_timing_rv111_fn_chain_is_linear() {
    let small = millis(&fn_chain(1000)).max(20);
    let big = millis(&fn_chain(4000));
    eprintln!("fn chain 1000: {small} ms, 4000: {big} ms");
    assert!(big <= small * 8, "1000: {small} ms, 4000: {big} ms");
}

/// The shared sets nest as deep as the chain (effects/closed.rs), so
/// dropping them must not recurse once per callee: a chain longer than the
/// test thread's stack allows of nested drops still checks (leaf
/// `J5Ak0Y`). Pre-release for its time, about 4 s in a debug build.
#[test]
#[ignore = "pre-release: a long chain takes seconds to check"]
fn prerelease_rv111_a_long_fn_chain_drops_within_the_stack() {
    let src = fn_chain(30_000);
    let parses = [ldh_syntax::check("t.ldh", &src)];
    let _ = ldh_check::check(&parses);
}

/// `n` scenes, each with one field, and a chain of `n` fns, each naming
/// one scene's field and calling the next; a top-level `var` calls the
/// first, so D-SCENE-NOT-CURRENT follows the whole chain from it.
fn scene_field_chain(n: usize) -> String {
    let mut s = String::new();
    for i in 0..n {
        s.push_str(&format!(
            "scene S{i} {{\n  v: u8 = {}\n  loop {{ yield }}\n}}\n",
            i % 200
        ));
    }
    for i in 0..n {
        if i + 1 < n {
            s.push_str(&format!(
                "fn f{i}() -> u8 {{\n  return S{i}.v + f{}()\n}}\n",
                i + 1
            ));
        } else {
            s.push_str(&format!("fn f{i}() -> u8 {{\n  return S{i}.v\n}}\n"));
        }
    }
    s.push_str("var top: u8 = f0()\nstart S0\n");
    s
}

/// scene_current_calls.rs ▸ body_names copies each callable's transitive
/// scene-field names into its own list, as the effect facts copied reads
/// (leaf `J5Ak0Y`'s second half).
#[test]
#[ignore = "pre-release: measures time"]
fn prerelease_timing_rv111_scene_field_chain_is_linear() {
    let small = millis(&scene_field_chain(1000)).max(20);
    let big = millis(&scene_field_chain(4000));
    eprintln!("scene field chain 1000: {small} ms, 4000: {big} ms");
    assert!(big <= small * 8, "1000: {small} ms, 4000: {big} ms");
}
