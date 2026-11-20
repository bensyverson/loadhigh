//! Review rv169's probes of the checker's work of 2026-11-19 (d9ce4235,
//! cf856f1d, f69b89cc): neighbors of D-INDEX-OF-EMPTY, the index
//! comparison of question 785 and D-DEFAULT-SPAWNS-OWN-KIND.

use super::rv101_probes::diags_files;

fn shown(src: &str) -> Vec<String> {
    diags_files(&[("t.ldh", src)])
        .iter()
        .map(|d| format!("{} {}: {}", d.primary.line, d.code.name(), d.message))
        .collect()
}

/// F1 (HIGH): an actor field of a record type written with no default
/// takes the record's defaults at the spawn (04 ▸ Power-on: "a record's
/// fields at their defaults, recursively"), so a record field default
/// that calls a spawning proc runs while the actor is half made, exactly
/// as `r: Rec = Rec()` would. The checker accepts it; `ldh run` gives the
/// inner spawn `none` in a full one-slot recycle pool (vars.made stays 1,
/// rv109 F3's case) and `ldh build` fails with "internal lowering error:
/// the checker's waits fact is Timed, the code's Untimed" (leaf i1OUnK's).
#[test]
#[ignore = "rv169 red probe"]
fn a_record_field_with_no_default_reaches_the_records_spawning_default() {
    let src = "game T { target: dmg, edition: 1 }\nvar made: u8 = 0\nscene S {\n  spawn Shot(hp: 1) in shots\n  loop { yield }\n}\nstart S\nproc more() -> u8 {\n  made = made + 1\n  if made < 3 {\n    spawn Shot() in shots\n  }\n  return 3\n}\nrecord Rec {\n  k: u8 = more()\n}\nactor Shot 8x8 {\n  hp: u8 = 0\n  r: Rec\n  loop { yield }\n}\npool shots: Shot[1] recycle\n";
    let got = shown(src);
    assert!(
        got.iter().any(|d| d.contains("D-DEFAULT-SPAWNS-OWN-KIND")),
        "{got:#?}"
    );
    // An array of such records, `r: Rec[2]`, likewise.
    let arr = src.replace("  r: Rec\n", "  r: Rec[2]\n");
    let got = shown(&arr);
    assert!(
        got.iter().any(|d| d.contains("D-DEFAULT-SPAWNS-OWN-KIND")),
        "{got:#?}"
    );
}

/// F2 (MEDIUM): a `var` of an empty table's `Row` with no initializer is
/// the same type with no value D-INDEX-OF-EMPTY refuses for `tb.Index`
/// (question 786; open question 856): the checker accepts it and `ldh run` stops at tick 0,
/// "debug check in tick 0: index 0 is outside an array of 0".
#[test]
#[ignore = "rv169 red probe"]
fn an_empty_tables_row_with_no_initializer_is_refused() {
    let src = "game T { target: dmg, edition: 1 }\nrecord R { a: u8 }\ntable tb: R (a) {\n}\nvar h: tb.Row\nvar g: u8 = 0\nscene S {\n  g = tb[h].a\n  loop { yield }\n}\nstart S\n";
    let got = shown(src);
    assert!(
        !got.is_empty(),
        "accepted, and the interpreter stops: {src}"
    );
}

/// F3 (LOW): question 785 (a) refuses an index beside another
/// collection's index or a row, "one rule for places and comparisons",
/// but only `==` and `!=` refuse: `<`, `>=` and an index beside a row in
/// an ordering check clean.
#[test]
#[ignore = "rv169 red probe"]
fn an_ordering_of_two_collections_indexes_is_a_mismatch() {
    let head = "record R { a: u8 }\ntable tb: R (a) {\n  X: 1\n  Y: 2\n}\ntable other: R (a) {\n  P: 1\n  Q: 2\n}\nvar arr: u8[2] = [0, 0]\nvar brr: u8[2] = [0, 0]\nvar ai: arr.Index = 0\nvar bi: brr.Index = 0\nvar oi: other.Index = 0\nvar ti: tb.Index = 0\nvar g: u8 = 0\n";
    for cond in ["ti < oi", "ai >= bi", "ti < tb.Y"] {
        let src = format!("{head}proc p() {{\n  if {cond} {{\n    g = 1\n  }}\n}}\n");
        let got = shown(&src);
        assert!(
            got.iter().any(|d| d.contains("D-TYPE-MISMATCH")),
            "{cond}: {got:#?}"
        );
    }
}
