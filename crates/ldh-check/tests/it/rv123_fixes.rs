//! Leaf `EAPOna`'s fixes of review rv123's findings: a proc a left-out
//! default calls makes the building fn impure whatever it writes (F1),
//! D-LEGEND-SPAWN-SINGLE counts a kind's cells across a map's entries
//! (F2), and the rules on a call's arguments judge a default's calls where
//! the default is declared (F3).

use ldh_diag::Diagnostic;

use super::rv101_probes::diags_files;

/// Lines 1 to 10: a scene, a counter and a proc that bumps it. A test's
/// own declarations start on line 11.
const BASE: &str = "scene S {\n  level: u8 = 1\n  loop { yield }\n}\nstart S\nvar cnt: u8 = 0\nproc bump() -> u8 {\n  cnt += 1\n  return cnt\n}\n";

/// Lines 11 to 13: a proc that writes nothing.
const ONE: &str = "proc one() -> u8 {\n  return 1\n}\n";

fn diags(src: &str) -> Vec<Diagnostic> {
    diags_files(&[("t.ldh", src)])
}

/// Each diagnostic as `line:col CODE: message`.
fn shown(d: &[Diagnostic]) -> Vec<String> {
    d.iter()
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
    shown(&diags(&format!("{BASE}{decls}")))
}

fn with_code<'s>(v: &'s [String], code: &str) -> Vec<&'s str> {
    let tag = format!(" {code}: ");
    v.iter()
        .filter(|s| s.contains(&tag))
        .map(String::as_str)
        .collect()
}

// ---- F1: a proc through a default -------------------------------------------

#[test]
fn a_nonwriting_proc_through_a_default_is_reported_at_the_construction() {
    let d = diags(&format!(
        "{BASE}{ONE}record Q {{ a: u8 = one() }}\nfn mk() -> Q {{\n  return Q()\n}}\n"
    ));
    assert_eq!(
        shown(&d),
        ["16:10 D-FN-IMPURE: fn mk writes field one() at :16, through the default of Q.a"]
    );
    // The fix makes it a proc, as for a proc it calls itself.
    assert!(!d[0].fixes.is_empty(), "{:?}", d[0]);
}

#[test]
fn a_nonwriting_proc_through_a_nested_default_is_reported() {
    let d = based(&format!(
        "{ONE}record Q {{ a: u8 = one() }}\nrecord R {{ q: Q = Q() }}\nfn mk() -> R {{\n  return R()\n}}\n"
    ));
    assert_eq!(
        d,
        ["17:10 D-FN-IMPURE: fn mk writes field one() at :17, through the default of R.q"]
    );
}

#[test]
fn a_nonwriting_proc_through_a_parameter_default_is_reported() {
    let d = based(&format!(
        "{ONE}fn f(n: u8 = one()) -> u8 {{\n  return n\n}}\nfn g() -> u8 {{\n  return f()\n}}\n"
    ));
    assert!(
        d.contains(
            &"18:10 D-FN-IMPURE: fn g writes field one() at :18, through the default of parameter n of fn f"
                .to_owned()
        ),
        "{d:?}"
    );
    // f, which only declares the default, stays pure.
    assert_eq!(with_code(&d, "D-FN-IMPURE").len(), 1, "{d:?}");
}

#[test]
fn a_default_calling_a_pure_fn_leaves_the_fn_pure() {
    let d = based(
        "fn two() -> u8 {\n  return 2\n}\nrecord Q { a: u8 = two() }\nfn mk() -> Q {\n  return Q()\n}\n",
    );
    assert_eq!(d, Vec::<String>::new());
}

#[test]
fn a_proc_building_the_value_is_not_judged_as_a_fn() {
    let d = based(&format!(
        "{ONE}record Q {{ a: u8 = one() }}\nproc mk() -> Q {{\n  return Q()\n}}\n"
    ));
    assert_eq!(d, Vec::<String>::new());
}

#[test]
fn two_procs_through_one_construction_are_one_report() {
    let d = based(&format!(
        "{ONE}proc two() -> u8 {{\n  return 2\n}}\nrecord Q {{ a: u8 = one(), b: u8 = two() }}\nfn mk() -> Q {{\n  return Q()\n}}\n"
    ));
    assert_eq!(with_code(&d, "D-FN-IMPURE").len(), 1, "{d:?}");
}

/// A default that reaches itself is D-RECURSION, and the search for a proc
/// through the defaults still ends and finds the one beside it.
#[test]
fn a_cycle_through_a_default_ends_the_search() {
    let d = based(&format!(
        "{ONE}record R {{ x: u8 = R().x, y: u8 = one() }}\nfn mk() -> u8 {{\n  return R().x\n}}\n"
    ));
    assert!(!with_code(&d, "D-RECURSION").is_empty(), "{d:?}");
    assert_eq!(with_code(&d, "D-FN-IMPURE").len(), 1, "{d:?}");
}

// ---- F2: cells per kind -------------------------------------------------------

fn map(entry: &str, rows: &str, extra: &str) -> String {
    format!(
        "game G {{ target: dmg, edition: 1 }}\ntiles ts (empty, wall)\nmap field cell 8 ram legend {{ '.': empty, '@': {entry} }} \"\"\"\n{rows}\"\"\"\nactor Dot 8x8 {{\n  hp: u8 = 1\n  wait 99\n}}\n{extra}scene S {{\n  map field\n  wait 99\n}}\nstart S\n"
    )
}

#[test]
fn two_entries_of_one_kind_are_one_report_at_the_first_naming_both() {
    let d = shown(&diags(&map(
        "empty spawn Dot, '&': empty spawn Dot",
        "@.&\n...\n",
        "",
    )));
    assert_eq!(
        d,
        [
            "3:43 D-LEGEND-SPAWN-SINGLE: legend entry '@' of map field spawns Dot on 2 cells, but Dot with no pool is one actor, so only one cell would make it; entries '@' and '&' each spawn it"
        ]
    );
}

#[test]
fn three_entries_of_one_kind_name_each_and_count_every_cell() {
    let d = shown(&diags(&map(
        "empty spawn Dot, '&': empty spawn Dot, '%': empty spawn Dot",
        "@&%\n%..\n",
        "",
    )));
    assert_eq!(
        d,
        [
            "3:43 D-LEGEND-SPAWN-SINGLE: legend entry '@' of map field spawns Dot on 4 cells, but Dot with no pool is one actor, so only one cell would make it; entries '@', '&' and '%' each spawn it"
        ]
    );
}

#[test]
fn an_entry_into_a_pool_does_not_count_with_one_into_the_single_slot() {
    let d = shown(&diags(&map(
        "empty spawn Dot in dots, '&': empty spawn Dot",
        "@@&\n...\n",
        "pool dots: Dot[2]\n",
    )));
    assert_eq!(d, Vec::<String>::new());
}

#[test]
fn an_entry_on_no_cell_counts_nothing_and_is_not_named() {
    let d = shown(&diags(&map(
        "empty spawn Dot, '&': empty spawn Dot",
        "@.@\n...\n",
        "",
    )));
    assert_eq!(
        d,
        [
            "3:43 D-LEGEND-SPAWN-SINGLE: legend entry '@' of map field spawns Dot on 2 cells, but Dot with no pool is one actor, so only one cell would make it"
        ]
    );
}

#[test]
fn two_kinds_on_one_cell_each_are_clean() {
    let d = shown(&diags(&map(
        "empty spawn Dot, '&': empty spawn Bot",
        "@.&\n...\n",
        "actor Bot 8x8 {\n  wait 99\n}\n",
    )));
    assert_eq!(d, Vec::<String>::new());
}

/// The remedy's pool name for `kind` on two cells.
fn remedy_pool(kind: &str, extra: &str) -> String {
    let src = map("empty spawn Dot", "@.@\n...\n", extra).replace("Dot", kind);
    let d = diags(&src);
    let remedy = d
        .iter()
        .find(|d| d.code.name() == "D-LEGEND-SPAWN-SINGLE")
        .and_then(|d| d.remedy.clone())
        .unwrap_or_default();
    let start = remedy.find("pool ").expect("a pool in the remedy") + 5;
    let end = start + remedy[start..].find(':').expect("a colon after the pool");
    remedy[start..end].to_owned()
}

#[test]
fn the_remedys_pool_is_a_plural_a_program_may_declare() {
    assert_eq!(remedy_pool("Dot", ""), "dots");
    assert_eq!(remedy_pool("Boss", ""), "bosses");
    assert_eq!(remedy_pool("Box", ""), "boxes");
    assert_eq!(remedy_pool("Bush", ""), "bushes");
    assert_eq!(remedy_pool("Torch", ""), "torches");
    // `tiles` is a reserved word, `ticks` a built-in, and `dots` taken.
    assert_eq!(remedy_pool("Tile", ""), "tile_pool");
    assert_eq!(remedy_pool("Tick", ""), "tick_pool");
    assert_eq!(remedy_pool("Dot", "var dots: u8 = 0\n"), "dot_pool");
}

/// The remedy, followed, checks clean.
#[test]
fn the_fallback_pool_name_checks_clean_once_declared() {
    let src = map(
        "empty spawn Tile in tile_pool",
        "@.@\n...\n",
        "pool tile_pool: Tile[2]\n",
    )
    .replace("Dot", "Tile");
    assert_eq!(shown(&diags(&src)), Vec::<String>::new());
}

// ---- F3: a call's arguments inside a default --------------------------------

/// Lines 11 to 14: a proc that writes `cnt` and returns its argument.
const TAKE: &str = "proc take(x: u8) -> u8 {\n  cnt += 1\n  return x\n}\n";

#[test]
fn exclusivity_in_a_record_default_is_reported_once_at_the_default() {
    let d = based(&format!(
        "{TAKE}record Q {{ a: u8 = take(cnt) }}\nproc mk() -> u8 {{\n  let q = Q()\n  return q.a\n}}\nproc mk2() -> u8 {{\n  let q = Q()\n  return q.a\n}}\n"
    ));
    let ex = with_code(&d, "D-EXCLUSIVITY");
    assert_eq!(ex.len(), 1, "{d:?}");
    assert!(ex[0].starts_with("15:20 "), "{d:?}");
}

#[test]
fn exclusivity_in_an_actor_field_default_is_reported() {
    let d = based(&format!(
        "{TAKE}actor A 8x8 {{\n  hp: u8 = take(cnt)\n  wait 99\n}}\n"
    ));
    let ex = with_code(&d, "D-EXCLUSIVITY");
    assert_eq!(ex.len(), 1, "{d:?}");
    assert!(ex[0].starts_with("16:12 "), "{d:?}");
}

/// A default no construction runs is still judged where it is declared.
#[test]
fn exclusivity_in_a_default_nothing_runs_is_reported() {
    let d = based(&format!("{TAKE}record Q {{ a: u8 = take(cnt) }}\n"));
    assert_eq!(with_code(&d, "D-EXCLUSIVITY").len(), 1, "{d:?}");
}

#[test]
fn a_default_passing_a_place_its_callee_does_not_write_is_clean() {
    let d = based(&format!(
        "{TAKE}var other: u8 = 0\nrecord Q {{ a: u8 = take(other) }}\n"
    ));
    assert_eq!(d, Vec::<String>::new());
}

/// D-INOUT-UNMARKED's fix (`&`) is withheld where the marked call would be
/// D-EXCLUSIVITY (by_value.rs ▸ lent_overlaps), inside a default too.
#[test]
fn the_inout_fix_is_withheld_in_a_default_where_the_callee_writes_the_place() {
    let src = format!(
        "{BASE}proc t(inout x: u8) -> u8 {{\n  x += 1\n  cnt += 1\n  return x\n}}\nrecord Q {{ a: u8 = t(cnt) }}\n"
    );
    let d = diags(&src);
    let unmarked: Vec<&Diagnostic> = d
        .iter()
        .filter(|d| d.code.name() == "D-INOUT-UNMARKED")
        .collect();
    assert_eq!(unmarked.len(), 1, "{:?}", shown(&d));
    assert!(unmarked[0].fixes.is_empty(), "{:?}", unmarked[0]);
}

/// The first wording, two `inout` arguments that may alias, is the
/// elaborator's (call_facts.rs), which judged a default already: once.
#[test]
fn overlapping_inout_arguments_in_a_default_are_reported_once() {
    let d = based(
        "proc two(inout a: u8, inout b: u8) -> u8 {\n  a += 1\n  return b\n}\nrecord Q { a: u8 = two(&cnt, &cnt) }\nproc mk() -> u8 {\n  let q = Q()\n  return q.a\n}\n",
    );
    assert_eq!(with_code(&d, "D-EXCLUSIVITY").len(), 1, "{d:?}");
}
