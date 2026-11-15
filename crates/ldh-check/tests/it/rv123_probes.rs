//! Review rv123's probes of leaf `Tm5MuV` (a construction's left-out
//! defaults in the body that builds it, effects/starts.rs) and leaf
//! `6YbD35` (D-LEGEND-SPAWN-SINGLE, core_lang/elab/legend_single.rs).

use ldh_diag::Diagnostic;

use super::rv101_probes::diags_files;

/// Lines 1 to 10: a scene, a counter and a proc that bumps it, as
/// default_effects.rs's base. A probe's own declarations start on line 11.
const BASE: &str = "scene S {\n  level: u8 = 1\n  loop { yield }\n}\nstart S\nvar cnt: u8 = 0\nproc bump() -> u8 {\n  cnt += 1\n  return cnt\n}\n";

fn diags(src: &str) -> Vec<Diagnostic> {
    diags_files(&[("t.ldh", src)])
}

fn all(src: &str) -> Vec<String> {
    diags(src)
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

fn based(decls: &str) -> Vec<String> {
    all(&format!("{BASE}{decls}"))
}

fn codes(v: &[String]) -> Vec<String> {
    v.iter()
        .map(|s| {
            s.split(' ')
                .nth(1)
                .unwrap_or("")
                .trim_end_matches(':')
                .to_owned()
        })
        .collect()
}

// ---- effects ----------------------------------------------------------------

/// A fn that calls a proc is D-FN-IMPURE whatever the proc writes (03 ▸
/// Callables: "A `fn` that writes or calls a proc"). Control for the next.
#[test]
fn rv123_control_a_fn_calling_a_nonwriting_proc_is_impure() {
    let d = based("proc one() -> u8 {\n  return 1\n}\nfn mk() -> u8 {\n  return one()\n}\n");
    assert!(codes(&d).contains(&"D-FN-IMPURE".to_owned()), "{d:?}");
}

/// The same proc run through a left-out default of a construction in the
/// fn: 03 Revision 330 makes the default's calls the building body's.
#[test]
#[ignore = "rv123 red probe: a fn running a proc that writes nothing through a left-out default checks pure (callables.rs fn_impure reads only the default's writes)"]
fn rv123_a_fn_running_a_nonwriting_proc_through_a_default_is_impure() {
    let d = based(
        "proc one() -> u8 {\n  return 1\n}\nrecord Q { a: u8 = one() }\nfn mk() -> Q {\n  return Q()\n}\n",
    );
    assert!(codes(&d).contains(&"D-FN-IMPURE".to_owned()), "{d:?}");
}

/// A field with no default runs its type's defaults.
#[test]
fn rv123_a_field_with_no_default_runs_its_types_defaults_in_a_fn() {
    let d = based(
        "record Q { a: u8 = bump() }\nrecord R { q: Q, k: u8 = 0 }\nfn mk() -> u8 {\n  let r = R()\n  return r.k\n}\n",
    );
    assert!(codes(&d).contains(&"D-FN-IMPURE".to_owned()), "{d:?}");
}

/// A default that emits, run from a scene's `finally` through a call
/// statement's left-out parameter that is itself a record construction
/// leaving a field out: two levels of defaults.
#[test]
fn rv123_finally_through_two_levels_of_defaults() {
    let src = "event Hit\nproc boom() -> u8 {\n  emit Hit\n  return 1\n}\nrecord P { a: u8 = boom() }\nrecord W { p: P = P() }\nproc go(w: W = W()) {\n  cnt = w.p.a\n}\nscene T {\n  race {\n    wait 1\n  } with {\n    wait 2\n  } finally {\n    go()\n  }\n  loop { yield }\n}\n";
    let d = based(src);
    assert!(codes(&d).contains(&"D-FINALLY-EFFECT".to_owned()), "{d:?}");
}

/// Matching a payload variant is no construction: no default runs.
#[test]
fn rv123_matching_a_payload_variant_runs_no_default() {
    let d = based(
        "union M { On(level: u8 = bump()), Off }\nfn f(m: M) -> u8 {\n  match m {\n    .On(l) => { return l }\n    .Off => { return 0 }\n  }\n}\nfn g(m: M) -> bool {\n  if let .On(l) = m {\n    return l > 1\n  }\n  return false\n}\n",
    );
    assert!(!codes(&d).contains(&"D-FN-IMPURE".to_owned()), "{d:?}");
}

/// A default reported where declared is not reported again in a fn that
/// leaves it out, beyond the one D-FN-IMPURE of that fn.
#[test]
fn rv123_one_construction_leaving_two_impure_defaults_is_one_report() {
    let d = based("record Q { a: u8 = bump(), b: u8 = bump() }\nfn mk() -> Q {\n  return Q()\n}\n");
    assert_eq!(codes(&d), ["D-FN-IMPURE"], "{d:?}");
}

/// A spawn's left-out field default, with the kind declared after the
/// spawning proc, and the spawn written in a `let`.
#[test]
fn rv123_a_spawn_expression_runs_the_kinds_defaults() {
    let src = "proc s(x: u8) {\n  let a = spawn A else {\n    return\n  }\n}\nproc u() {\n  s(cnt)\n}\nactor A 8x8 {\n  hp: u8 = bump()\n  loop { yield }\n}\n";
    let d = based(src);
    assert!(codes(&d).contains(&"D-EXCLUSIVITY".to_owned()), "{d:?}");
}

/// A default's own call that passes a place by value to a callee writing
/// it (03 ▸ Exclusivity) is judged nowhere: mod.rs skips default bodies
/// for by_value.rs ("judged where it is declared"), and decl_calls.rs
/// judges only procs. Removing that skip makes this green, and no other
/// test fails (the skip is unguarded). Present before leaf `Tm5MuV` too,
/// when a default was no body.
#[test]
#[ignore = "rv123 red probe: D-EXCLUSIVITY inside a field default is judged nowhere"]
fn rv123_exclusivity_inside_a_default_is_judged() {
    let d = based(
        "proc take(x: u8) -> u8 {\n  cnt += 1\n  return x\n}\nrecord Q { a: u8 = take(cnt) }\nproc mk() -> u8 {\n  let q = Q()\n  return q.a\n}\n",
    );
    assert!(codes(&d).contains(&"D-EXCLUSIVITY".to_owned()), "{d:?}");
}

/// A deep chain of nested defaults a body runs does not overflow the
/// checker's stack.
#[test]
fn rv123_a_deep_chain_of_defaults_built_in_a_body_does_not_overflow() {
    let n = 3000;
    let mut s = String::new();
    for i in 0..n {
        if i + 1 < n {
            s.push_str(&format!("record R{i} {{ n: R{} = R{}() }}\n", i + 1, i + 1));
        } else {
            s.push_str(&format!("record R{i} {{ x: u8 = 1 }}\n"));
        }
    }
    s.push_str("fn mk() -> u8 {\n  let r = R0()\n  return 1\n}\n");
    let _ = diags(&s);
}

fn wide(n: usize) -> String {
    let mut s = String::from(BASE);
    s.push_str("record Q {");
    for f in 0..40 {
        s.push_str(&format!(" f{f}: u8 = cnt + {f},"));
    }
    s.push_str(" z: u8 = 0 }\n");
    for i in 0..n {
        s.push_str(&format!(
            "proc mk{i}() -> u8 {{\n  let q = Q()\n  return q.z\n}}\n"
        ));
    }
    s
}

fn millis(src: &str) -> u128 {
    let parses = [ldh_syntax::check("t.ldh", src)];
    let start = std::time::Instant::now();
    let _ = ldh_check::check(&parses);
    start.elapsed().as_millis()
}

/// Many constructions of one record with many defaulted fields: linear.
#[test]
#[ignore = "pre-release: times the checker"]
fn prerelease_rv123_many_constructions_of_a_wide_record_are_linear() {
    let small = millis(&wide(500)).max(20);
    let big = millis(&wide(2000));
    eprintln!("wide record 500: {small} ms, 2000: {big} ms");
    assert!(big <= small * 8, "500: {small} ms, 2000: {big} ms");
}

// ---- D-LEGEND-SPAWN-SINGLE --------------------------------------------------

fn map(tiles: &str, entry: &str, rows: &str, extra: &str) -> String {
    format!(
        "game G {{ target: dmg, edition: 1 }}\ntiles ts ({tiles})\nmap field cell 8 ram legend {{ '.': empty, '@': {entry} }} \"\"\"\n{rows}\"\"\"\nactor Dot 8x8 {{\n  hp: u8 = 1\n  wait 99\n}}\n{extra}scene S {{\n  map field\n  wait 99\n}}\nstart S\n"
    )
}

const TWO: &str = "@.@\n...\n";

#[test]
fn rv123_legend_spawn_with_arguments_into_a_pool_is_clean() {
    let d = all(&map(
        "empty, wall",
        "empty spawn Dot(hp: 2) in dots",
        TWO,
        "pool dots: Dot[2]\n",
    ));
    assert!(
        !codes(&d).contains(&"D-LEGEND-SPAWN-SINGLE".to_owned()),
        "{d:?}"
    );
}

#[test]
fn rv123_legend_spawn_with_arguments_no_pool_is_refused() {
    let d = all(&map("empty, wall", "empty spawn Dot(hp: 2)", TWO, ""));
    assert!(
        codes(&d).contains(&"D-LEGEND-SPAWN-SINGLE".to_owned()),
        "{d:?}"
    );
}

/// The remedy's pool name must be one the program may declare: `Tick`
/// gives `ticks`, a built-in (D-SHADOWS-BUILTIN).
#[test]
fn rv123_the_remedys_pool_name_is_declarable() {
    let src = map("empty, wall", "empty spawn Dot", TWO, "").replace("Dot", "Tick");
    let d = diags(&src);
    let remedy = d
        .iter()
        .find(|d| d.code.name() == "D-LEGEND-SPAWN-SINGLE")
        .and_then(|d| d.remedy.clone())
        .unwrap_or_default();
    eprintln!("{remedy}");
    // Follow the remedy and check it.
    let fixed = map(
        "empty, wall",
        "empty spawn Tick in ticks",
        TWO,
        "pool ticks: Tick[2]\n",
    )
    .replace("Dot", "Tick");
    let after = all(&fixed);
    assert!(
        !(remedy.contains("pool ticks") && !after.is_empty()),
        "remedy {remedy} gives {after:?}"
    );
}

/// The `{c*n}` run of another character counts none of `@`, and a run of
/// `@` once each.
#[test]
fn rv123_runs_of_other_characters_count_none() {
    let d = all(&map(
        "empty, wall",
        "empty spawn Dot",
        "{.*5}@\n{.*6}\n",
        "",
    ));
    assert!(
        !codes(&d).contains(&"D-LEGEND-SPAWN-SINGLE".to_owned()),
        "{d:?}"
    );
}

/// Two legend entries spawning the same single kind, each on one cell:
/// the kind's one slot still takes only the first, and the second cell
/// makes nothing, silently, as 08 Revision 331's rationale describes.
#[test]
#[ignore = "rv123 red probe: two legend entries of one single kind, one cell each, are not counted together"]
fn rv123_two_entries_of_one_single_kind_on_one_cell_each() {
    let src = map(
        "empty, wall",
        "empty spawn Dot, '&': empty spawn Dot",
        "@.&\n...\n",
        "",
    );
    let d = all(&src);
    assert!(
        codes(&d).contains(&"D-LEGEND-SPAWN-SINGLE".to_owned()),
        "{d:?}"
    );
}

/// The diagnostic survives beside another error at the same map (a `cell`
/// other than 8 or 16, D-MAP-OPTION).
#[test]
fn rv123_reported_beside_an_unnamed_character() {
    let d =
        all(&map("empty, wall", "empty spawn Dot", "@.@\n...\n", "").replace("cell 8", "cell 9"));
    eprintln!("{d:?}");
    assert!(codes(&d).len() >= 2, "{d:?}");
    assert!(
        codes(&d).contains(&"D-LEGEND-SPAWN-SINGLE".to_owned()),
        "{d:?}"
    );
}

const PALS: &str = "palette plain (white, lightgray, darkgray, black)\n";

/// Control: a fn calling a fn whose write the facts cannot place is
/// impure (callables.rs ▸ impure_fn, through reach.rs ▸ unplaced_fns).
#[test]
fn rv123_control_a_fn_calling_an_unplaced_writer_is_impure() {
    let d = based(&format!(
        "{PALS}fn w() -> u8 {{\n  bg.pal = plain\n  return 1\n}}\nfn mk() -> u8 {{\n  return w()\n}}\n"
    ));
    let n = codes(&d).iter().filter(|c| *c == "D-FN-IMPURE").count();
    assert_eq!(n, 2, "{d:?}");
}

/// The same writer run through a left-out default: reach.rs follows only
/// calls of callables, and the default's closed writes hold no unplaced
/// write, so the building fn may check pure.
#[test]
fn rv123_a_fn_running_an_unplaced_writer_through_a_default_is_impure() {
    let d = based(&format!(
        "{PALS}fn w() -> u8 {{\n  bg.pal = plain\n  return 1\n}}\nrecord Q {{ a: u8 = w() }}\nfn mk() -> Q {{\n  return Q()\n}}\n"
    ));
    let n = codes(&d).iter().filter(|c| *c == "D-FN-IMPURE").count();
    assert_eq!(n, 2, "{d:?}");
}
