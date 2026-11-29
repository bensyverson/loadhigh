//! Review rv82's probes of commits 6a34e0dc (map and animation refusals)
//! and 75b5d178 (the per-file CST index).

use super::core_elab_stmts::{probe, typed};
use ldh_diag::{Code, Diagnostic};

const ASSETS: &str = "sprite hero 16x16 (idle, run1, run2)
tiles ts (empty, wall, coin)
actor Hero 16x16 sprite hero {
  every frame { }
}
";

fn check(src: &str) -> ldh_check::Checked<'static> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let files: &'static [ldh_syntax::Parse] = Box::leak(Box::new([parse]));
    ldh_check::check(files)
}

fn diags(src: &str) -> Vec<Diagnostic> {
    check(src).diagnostics
}

fn map(opts: &str, legend: &str, grid: &str) -> String {
    format!("{ASSETS}map level {opts} legend {{ {legend} }} \"\"\"\n{grid}\"\"\"\n")
}

// ---- a map of no cells written as a zero run ---------------------------

/// `{.*0}` expands to no cells, so this map has none (09 ▸ Map gives it no
/// meaning); the old read refused it from its expanded rows, the new
/// no_cells reads the raw text, which is not empty.
#[test]
fn rv82_a_map_of_one_zero_run_has_no_cells_and_is_refused() {
    let src = map("cell 8 ram", "'.': empty", "{.*0}\n");
    let p = probe(&src);
    assert!(
        p.program.is_none(),
        "accepted a map of no cells: {:?}\n{}",
        diags(&src),
        typed(&src)
    );
}

/// A blank first row before cells is not a map "of no cells".
#[test]
fn rv82_a_blank_first_row_is_not_reported_as_no_cells() {
    let src = map("cell 8 ram", "'.': empty", "\n..\n");
    let all = diags(&src);
    assert!(
        all.iter().all(|d| !d.message.contains("has no cells")),
        "{all:?}"
    );
}

// ---- the fixes' own tests (leaf bucm8r) ---------------------------------

#[track_caller]
fn no_cells_once(src: &str) {
    let all = diags(src);
    let d: Vec<_> = all.iter().filter(|d| d.code == Code::MapOption).collect();
    assert_eq!(d.len(), 1, "{all:?}");
    assert_eq!(d[0].message, "map level has no cells", "{all:?}");
    assert_eq!(d[0].primary.start, src.find("\"\"\"").unwrap());
    assert!(probe(src).defects.is_empty(), "{:?}", probe(src));
}

/// Rows that are all zero runs hold no cell, however many there are.
#[test]
fn bucm8r_several_rows_of_zero_runs_have_no_cells() {
    no_cells_once(&map("cell 8 ram", "'.': empty", "{.*0}\n{.*0}{.*0}\n"));
}

/// Blank rows and zero runs together hold no cell either.
#[test]
fn bucm8r_blank_rows_between_zero_runs_have_no_cells() {
    no_cells_once(&map("cell 8 ram", "'.': empty", "{.*0}\n\n{.*0}\n"));
}

/// A blank row before real rows: no part says what a blank row is, so the
/// map keeps the reading it had before the no-cells check moved, rows of two
/// widths, now refused at the narrow row (D-MAP-ROW-WIDTH; 02 says only that
/// a raw string's newlines are significant).
#[test]
fn bucm8r_a_blank_first_row_is_rows_of_two_widths() {
    let src = map("cell 8 ram", "'.': empty", "\n..\n");
    let p = probe(&src);
    assert!(p.program.is_none(), "{p:?}");
    assert!(p.defects.is_empty(), "{p:?}");
    let all = diags(&src);
    let d: Vec<_> = all.iter().filter(|d| d.code == Code::MapRowWidth).collect();
    assert_eq!(d.len(), 1, "{all:?}");
    assert_eq!(
        d[0].message,
        "map level row 1 is 0 cells wide, and the map's width is 2 cells"
    );
}

/// With no kind to offer, the remedy says what to write and offers no
/// entry text.
#[test]
fn bucm8r_a_spawn_only_legend_with_no_known_tileset_withholds_the_entry() {
    let src = format!(
        "{ASSETS}tiles other (sky, rock)\nmap level cell 8 ram legend {{ '@': spawn Hero }} \"\"\"\n@\n\"\"\"\n"
    );
    let all = diags(&src);
    let d: Vec<_> = all
        .iter()
        .filter(|d| d.code == Code::LegendNoTile)
        .collect();
    assert_eq!(d.len(), 1, "{all:?}");
    assert_eq!(
        d[0].message,
        "legend entry '@' of map level names no tile kind, so no part says what its cells show"
    );
    assert_eq!(
        d[0].remedy.as_deref(),
        Some("name the tile under it: write a tile kind before spawn"),
        "{all:?}"
    );
}

// ---- animations ---------------------------------------------------------

/// every_token takes the first `every` word of an animation; `every` is
/// reserved, so no animation or frame name can stand before the rate.
#[test]
fn rv82_every_cannot_name_an_animation_or_a_frame() {
    for src in [
        format!("{ASSETS}sprite runner 16x16 (a, b) {{\n  every: [a, b] every 4\n}}\n"),
        format!("{ASSETS}sprite runner 16x16 (a, every) {{\n  go: [a, every] every 4\n}}\n"),
    ] {
        let parse = ldh_syntax::check("t.ldh", &src);
        assert!(
            parse.errors().iter().any(|d| d.code == Code::ReservedName),
            "{:?}",
            parse.errors()
        );
    }
}

/// An animation of no frames would have no cycle (max_every takes 0
/// frames as 1, and the interpreter indexes `frames[0]`); the grammar
/// refuses `[]`, so neither is reached.
#[test]
fn rv82_an_animation_of_no_frames_is_a_syntax_error() {
    let src = format!("{ASSETS}sprite runner 16x16 (a, b) {{\n  go: [] every 4\n}}\n");
    let parse = ldh_syntax::check("t.ldh", &src);
    assert!(
        parse.errors().iter().any(|d| d.code == Code::Syntax),
        "{:?}",
        parse.errors()
    );
}

// ---- cycle boundaries ---------------------------------------------------

#[test]
fn rv82_a_cycle_of_exactly_65535_ticks_is_accepted() {
    let src = format!(
        "{ASSETS}sprite runner 16x16 (a, b, c) {{\n  go: [a, b, c] every 21845\n  one: [a] every 65535\n}}\n"
    );
    let t = typed(&src);
    assert!(t.contains("anim go: [a, b, c] every 21845"), "{t}");
    assert!(t.contains("anim one: [a] every 65535"), "{t}");
}

#[test]
fn rv82_a_cycle_of_65536_or_more_ticks_is_d_count_range() {
    let src =
        format!("{ASSETS}sprite runner 16x16 (a, b, c) {{\n  go: [a, b, c] every 21846\n}}\n");
    let all = diags(&src);
    let d: Vec<_> = all.iter().filter(|d| d.code == Code::CountRange).collect();
    assert_eq!(d.len(), 1, "{all:?}");
    assert!(d[0].message.contains("from 1 to 21845"), "{all:?}");
    assert_eq!(d[0].primary.start, src.find("21846").unwrap());
}

/// A repeated frame counts toward the cycle as the interpreter steps it.
#[test]
fn rv82_a_repeated_frame_counts_toward_the_cycle() {
    let src = format!("{ASSETS}sprite runner 16x16 (a, b) {{\n  go: [a, a, b] every 21846\n}}\n");
    let all = diags(&src);
    assert!(all.iter().any(|d| d.code == Code::CountRange), "{all:?}");
}

// ---- legends ------------------------------------------------------------

/// A legend of spawns alone: the remedy names the tileset's first kind.
#[test]
fn rv82_a_spawn_only_legend_remedy_names_the_tilesets_first_kind() {
    let src = map("cell 8 ram tiles ts", "'@': spawn Hero", "@\n");
    let all = diags(&src);
    let d: Vec<_> = all
        .iter()
        .filter(|d| d.code == Code::LegendNoTile)
        .collect();
    assert_eq!(d.len(), 1, "{all:?}");
    assert_eq!(
        d[0].remedy.as_deref(),
        Some("name the tile under it: '@': empty spawn Hero"),
        "{all:?}"
    );
}

/// A spawn-only legend in a map whose tileset is not known (two tilesets,
/// no `tiles`): the remedy has no kind to offer.
#[test]
fn rv82_a_spawn_only_legend_with_no_known_tileset_offers_no_placeholder() {
    let src = format!(
        "{ASSETS}tiles other (sky, rock)\nmap level cell 8 ram legend {{ '@': spawn Hero }} \"\"\"\n@\n\"\"\"\n"
    );
    let all = diags(&src);
    let d: Vec<_> = all
        .iter()
        .filter(|d| d.code == Code::LegendNoTile)
        .collect();
    assert_eq!(d.len(), 1, "{all:?}");
    let remedy = d[0].remedy.as_deref().unwrap_or("");
    assert!(!remedy.contains("KIND"), "{remedy}");
}

/// Every refusal of 6a34e0dc in one program is given once each, and the
/// legend-char-twice check is not doubled.
#[test]
fn rv82_each_refusal_is_given_once_in_one_program() {
    let src = format!(
        "{ASSETS}sprite runner 16x16 (a, b) {{\n  go: [a, b]\n  slow: [a, b] every 40000\n}}\nmap level cell 9 ram edits 4 cell 8 legend {{ '.': empty, '@': spawn Hero }} \"\"\"\n.@\n\"\"\"\n"
    );
    let all = diags(&src);
    let count = |c: Code| all.iter().filter(|d| d.code == c).count();
    assert_eq!(count(Code::AnimNoEvery), 1, "{all:?}");
    assert_eq!(count(Code::CountRange), 1, "{all:?}");
    assert_eq!(count(Code::MemberTwice), 1, "{all:?}");
    assert_eq!(count(Code::MapOption), 2, "{all:?}");
    assert_eq!(count(Code::LegendNoTile), 1, "{all:?}");
    assert_eq!(count(Code::CheckerGap), 0, "{all:?}");
}
