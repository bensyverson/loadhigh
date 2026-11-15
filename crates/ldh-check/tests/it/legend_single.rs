//! D-LEGEND-SPAWN-SINGLE (leaf `6YbD35`): a legend entry that spawns a
//! kind with no pool makes the kind's one actor, so on more than one cell
//! of its map every cell past the first made nothing, silently (the
//! interpreter's `legend_spawn` finds the single slot taken). A map's
//! cells are its declaration's text, so the checker counts them.

use ldh_diag::Diagnostic;

use super::rv101_probes::diags_files;

fn diags(src: &str) -> Vec<Diagnostic> {
    diags_files(&[("t.ldh", src)])
}

fn shown(src: &str) -> Vec<String> {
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

/// A map whose legend gives `entry` for `@`, with `rows`, a kind `Dot`
/// and `extra` declarations. The legend is on line 3.
fn program(entry: &str, rows: &str, extra: &str) -> String {
    format!(
        "game G {{ target: dmg, edition: 1 }}\ntiles ts (empty, wall)\nmap field cell 8 ram legend {{ '.': empty, '@': {entry} }} \"\"\"\n{rows}\"\"\"\nactor Dot 8x8 {{\n  wait 99\n}}\n{extra}scene S {{\n  map field\n  wait 99\n}}\nstart S\n"
    )
}

const ELEVEN: &str = "@@@@@@@@@@.\n..........@\n";

#[test]
fn a_single_kind_on_eleven_cells_is_refused_at_the_entry() {
    let d = diags(&program("empty spawn Dot", ELEVEN, ""));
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
        [
            "3:43 D-LEGEND-SPAWN-SINGLE: legend entry '@' of map field spawns Dot on 11 cells, but Dot with no pool is one actor, so only one cell would make it"
        ]
    );
    assert_eq!(
        d[0].remedy.as_deref(),
        Some("declare a pool, pool dots: Dot[11], and spawn into it: spawn Dot in dots")
    );
}

#[test]
fn an_existing_pool_of_the_kind_is_named() {
    let d = diags(&program("empty spawn Dot", ELEVEN, "pool spots: Dot[12]\n"));
    assert_eq!(
        d.iter().map(|d| d.code.name()).collect::<Vec<_>>(),
        ["D-LEGEND-SPAWN-SINGLE"]
    );
    assert_eq!(
        d[0].remedy.as_deref(),
        Some("spawn into a pool of Dot: spawn Dot in spots")
    );
}

#[test]
fn a_single_kind_on_one_cell_is_clean() {
    assert_eq!(
        shown(&program(
            "empty spawn Dot",
            "@..........\n...........\n",
            ""
        )),
        Vec::<String>::new()
    );
}

#[test]
fn a_pooled_spawn_on_eleven_cells_is_clean() {
    assert_eq!(
        shown(&program(
            "empty spawn Dot in dots",
            ELEVEN,
            "pool dots: Dot[11]\n"
        )),
        Vec::<String>::new()
    );
}

#[test]
fn a_run_counts_its_cells() {
    let d = shown(&program(
        "empty spawn Dot",
        "{@*2}.........\n...........\n",
        "",
    ));
    assert_eq!(d.len(), 1, "{d:?}");
    assert!(d[0].contains("spawns Dot on 2 cells"), "{d:?}");
}

#[test]
fn reported_beside_another_error() {
    // A refusal the elaborator reports survives a CST pass's error
    // elsewhere (project/gotchas.md: route through report_moved).
    let d = shown(&program(
        "empty spawn Dot",
        ELEVEN,
        "var x: u8 = 0\nfn bad() -> u8 {\n  x = 1\n  return 1\n}\n",
    ));
    assert!(
        d.iter().any(|d| d.contains("D-LEGEND-SPAWN-SINGLE")),
        "{d:?}"
    );
    assert!(d.len() >= 2, "{d:?}");
}
