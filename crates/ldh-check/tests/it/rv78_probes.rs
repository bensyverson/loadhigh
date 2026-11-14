//! Review rv78's probes of the checker after d7f15032 and fbcc86d8 (12
//! Revisions 73 and 74). Each is red until its finding is fixed.

/// Every diagnostic of `src`, as `CODE :line message`.
fn diags(src: &str) -> Vec<String> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let files = [parse];
    let checked = ldh_check::check(&files);
    checked
        .diagnostics
        .iter()
        .map(|d| format!("{} :{} {}", d.code.name(), d.primary.line, d.message))
        .collect()
}

/// F1: symbols.rs ▸ fill still makes a kind of a word a pool names when
/// that word is `Def::Imported`, though the module is embedded and the
/// name is a record (`Cell` of std.grid). So the pool of a record is not
/// poison: a use is judged against a made-up kind, `c.x` is "Cell.x is
/// not declared" though `Cell` has `x`, and that false report hides the
/// pool's own (a D-CHECKER-GAP, which is not reported beside an error).
#[test]
#[ignore = "rv78 F1: a pool of an imported std record makes a kind of it; its uses are judged against that kind"]
fn a_pool_of_an_imported_record_is_poison_at_every_use() {
    let src = "game T { target: dmg, edition: 1 }\nuse std.grid { Cell }\npool cs: Cell[2]\nvar n: i8 = 0\nproc p() {\n  for c in cs { n = c.x }\n  spawn Cell() in cs\n}\nscene S { loop { yield } }\nstart S\n";
    let ds = diags(src);
    let wrong: Vec<&String> = ds
        .iter()
        .filter(|d| d.contains("Cell.x is not declared") || d.contains("Cell is not declared"))
        .collect();
    assert!(wrong.is_empty(), "judged against a made-up kind: {ds:?}");
    assert!(
        ds.iter().any(|d| d.contains(":3 ")),
        "the pool's own report is lost: {ds:?}"
    );
}
