//! Rulings ▸ Eighty-second round 5, 6, 8 and 9 (questions 434, 435, 437
//! and 438; leaf `9qubaH`): a legend spawn entry that names no tile kind
//! is D-LEGEND-NO-TILE, an animation with no `every` is D-ANIM-NO-EVERY,
//! a map option written twice is D-MEMBER-TWICE, an empty map, `ram` with
//! `edits`, a `cell` other than 8 or 16 and an `edits` count past a `u16`
//! are D-MAP-OPTION, and an animation whose cycle (`every` × frames) is
//! past 65,535 ticks is D-COUNT-RANGE at its `every`. Each was a checker
//! gap (D-CHECKER-GAP) or a cell or rate no part gave a meaning.

use ldh_diag::{Code, Diagnostic, Severity};

const ASSETS: &str = "sprite hero 16x16 (idle, run1, run2)
tiles ts (empty, wall, coin)
actor Hero 16x16 sprite hero {
  every frame { }
}
actor Walker 16x16 sprite hero {
  every frame { }
}
pool walkers: Walker[2]
";

fn check(src: &str) -> ldh_check::Checked<'static> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let files: &'static [ldh_syntax::Parse] = Box::leak(Box::new([parse]));
    ldh_check::check(files)
}

fn errors(src: &str) -> Vec<Diagnostic> {
    check(src)
        .diagnostics
        .into_iter()
        .filter(|d| d.severity == Severity::Error)
        .collect()
}

/// The one error of `code` for `src`, after checking no D-CHECKER-GAP is
/// given and the program has no typed AST to run.
#[track_caller]
fn one(src: &str, code: Code) -> Diagnostic {
    let checked = check(src);
    assert!(checked.runnable().is_none(), "{:?}", checked.diagnostics);
    let all = &checked.diagnostics;
    assert!(
        all.iter().all(|d| d.code != Code::CheckerGap),
        "a gap: {all:?}"
    );
    let of: Vec<&Diagnostic> = all.iter().filter(|d| d.code == code).collect();
    assert_eq!(of.len(), 1, "{all:?}");
    of[0].clone()
}

#[track_caller]
fn at(src: &str, d: &Diagnostic, needle: &str) {
    let start = src.find(needle).expect("the needle");
    assert_eq!(d.primary.start, start, "{d:?}");
}

fn map(opts: &str, legend: &str, grid: &str) -> String {
    format!("{ASSETS}map level {opts} legend {{ {legend} }} \"\"\"\n{grid}\"\"\"\n")
}

// ---- 434: a legend entry that names no tile kind ------------------------

#[test]
fn a_spawn_entry_naming_no_tile_kind_is_d_legend_no_tile() {
    let src = map("cell 8 ram", "'.': empty, '@': spawn Hero", ".@\n");
    let d = one(&src, Code::LegendNoTile);
    assert_eq!(
        d.message,
        "legend entry '@' of map level names no tile kind, so no part says what its cells show"
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some("name the tile under it: '@': empty spawn Hero")
    );
    assert_eq!(d.item.as_deref(), Some("map level"));
    at(&src, &d, "'@'");
}

#[test]
fn the_remedy_keeps_the_spawns_pool_and_arguments() {
    let src = map(
        "cell 8 ram",
        "'#': wall, '.': empty, 'w': spawn Walker(pos: (4, 2)) in walkers",
        "#w\n",
    );
    let d = one(&src, Code::LegendNoTile);
    assert_eq!(
        d.remedy.as_deref(),
        Some("name the tile under it: 'w': wall spawn Walker(pos: (4, 2)) in walkers")
    );
}

// This was `a_named_point_is_not_judged_beside_a_refused_spawn`: 02's
// grammar gave a `point` entry no place for a tile kind, so the refusal
// reached spawns alone. Rulings ▸ Eighty-third round 1 (leaf `c5GAGs`)
// gives a point its kind, `'p': empty point Start`, and refuses one with
// none as a spawn entry is.
#[test]
fn a_point_entry_naming_no_tile_kind_is_d_legend_no_tile() {
    let src = map("cell 8 ram", "'.': empty, 'p': point Start", ".p\n");
    let d = one(&src, Code::LegendNoTile);
    assert_eq!(
        d.message,
        "legend entry 'p' of map level names no tile kind, so no part says what its cells show"
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some("name the tile under it: 'p': empty point Start")
    );
    at(&src, &d, "'p'");
}

#[test]
fn a_point_and_a_spawn_with_no_tile_kind_are_each_refused() {
    let src = map(
        "cell 8 ram",
        "'.': empty, 'p': point Start, '@': spawn Hero",
        ".p@\n",
    );
    let got: Vec<Diagnostic> = errors(&src)
        .into_iter()
        .filter(|d| d.code == Code::LegendNoTile)
        .collect();
    assert_eq!(got.len(), 2, "{got:?}");
    at(&src, &got[0], "'p'");
    at(&src, &got[1], "'@'");
}

#[test]
fn a_point_entry_naming_its_tile_kind_checks() {
    let src = map("cell 8 ram", "'.': empty, 'p': wall point Start", ".p\n");
    let checked = check(&src);
    assert!(checked.diagnostics.is_empty(), "{:?}", checked.diagnostics);
    assert!(checked.runnable().is_some());
}

/// A legend naming no kind, on a map with no `tiles` option, gives the
/// remedy no kind to offer: it withholds the entry and names the word the
/// kind goes before.
#[test]
fn a_point_entry_with_no_kind_to_offer_withholds_the_entry() {
    let src = map("cell 8 ram", "'p': point Start", "p\n");
    let d = one(&src, Code::LegendNoTile);
    assert_eq!(
        d.remedy.as_deref(),
        Some("name the tile under it: write a tile kind before point")
    );
    let src = map("cell 8 ram tiles ts", "'p': point Start", "p\n");
    let d = one(&src, Code::LegendNoTile);
    assert_eq!(
        d.remedy.as_deref(),
        Some("name the tile under it: 'p': empty point Start")
    );
}

#[test]
fn a_spawn_entry_with_no_tile_kind_is_refused_beside_another_error() {
    let src = format!(
        "{}var x: u8 = true\n",
        map("cell 8 ram", "'.': empty, '@': spawn Hero", ".@\n")
    );
    let codes: Vec<Code> = errors(&src).iter().map(|d| d.code).collect();
    assert!(codes.contains(&Code::LegendNoTile), "{codes:?}");
    assert!(codes.contains(&Code::TypeMismatch), "{codes:?}");
}

// ---- 435: an animation with no `every` ----------------------------------

#[test]
fn an_animation_with_no_every_is_d_anim_no_every() {
    let src = format!("{ASSETS}sprite runner 16x16 (a, b) {{\n  go: [b, a]\n}}\n");
    let d = one(&src, Code::AnimNoEvery);
    assert_eq!(
        d.message,
        "animation go of sprite runner has no every, and an animation has no default rate"
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some("give it a rate: go: [b, a] every 8, the ticks each frame shows")
    );
    assert_eq!(d.item.as_deref(), Some("sprite runner"));
    at(&src, &d, "go:");
}

// ---- 438: an animation cycle past 65,535 ticks --------------------------

#[test]
fn an_animation_cycle_past_65535_ticks_is_d_count_range_at_its_every() {
    let src = format!(
        "{ASSETS}sprite runner 16x16 (a, b) {{\n  slow: [a, b] every 40000\n  ok: [a, b] every 32767\n}}\n"
    );
    let d = one(&src, Code::CountRange);
    assert_eq!(
        d.message,
        "every 40000 is out of range: it counts ticks from 1 to 32767"
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some(
            "write a count from 1 to 32767: slow's 2 frames of every N ticks are one cycle, which the animation counter holds up to 65535 ticks"
        )
    );
    assert_eq!(d.item.as_deref(), Some("sprite runner"));
    at(&src, &d, "40000");
}

#[test]
fn every_0_and_every_past_a_u16_are_d_count_range() {
    let src = format!("{ASSETS}sprite runner 16x16 (a) {{\n  still: [a] every 0\n}}\n");
    let d = one(&src, Code::CountRange);
    assert_eq!(
        d.message,
        "every 0 is out of range: it counts ticks from 1 to 65535"
    );
    let src = format!("{ASSETS}sprite runner 16x16 (a) {{\n  still: [a] every 70000\n}}\n");
    let d = one(&src, Code::CountRange);
    assert_eq!(
        d.message,
        "every 70000 is out of range: it counts ticks from 1 to 65535"
    );
}

// ---- 437: map options ---------------------------------------------------

#[test]
fn a_map_option_written_twice_is_d_member_twice() {
    let src = map("cell 8 cell 16", "'.': empty", "..\n");
    let d = one(&src, Code::MemberTwice);
    assert_eq!(d.message, "cell is named twice in map level");
    assert_eq!(d.item.as_deref(), Some("map level"));
    at(&src, &d, "cell 16");
    let src = map("ram double double", "'.': empty", "..\n");
    let d = one(&src, Code::MemberTwice);
    assert_eq!(d.message, "double is named twice in map level");
}

#[test]
fn ram_with_edits_is_d_map_option() {
    let src = map("cell 8 ram edits 4", "'.': empty", "..\n");
    let d = one(&src, Code::MapOption);
    assert_eq!(d.message, "map level declares both ram and edits 4");
    assert_eq!(
        d.remedy.as_deref(),
        Some("keep one: ram keeps every cell in RAM, edits 4 logs up to 4 changes to a ROM map")
    );
    assert_eq!(d.item.as_deref(), Some("map level"));
    at(&src, &d, "edits");
}

#[test]
fn a_cell_other_than_8_or_16_is_d_map_option() {
    let src = map("cell 12 ram", "'.': empty", "..\n");
    let d = one(&src, Code::MapOption);
    assert_eq!(
        d.message,
        "map level is cell 12, and a map's cells are 8 or 16 pixels"
    );
    assert_eq!(d.remedy.as_deref(), Some("write cell 8 or cell 16"));
    at(&src, &d, "12");
}

#[test]
fn an_edits_count_past_a_u16_is_d_map_option() {
    let src = map("cell 8 edits 70000", "'.': empty", "..\n");
    let d = one(&src, Code::MapOption);
    assert_eq!(
        d.message,
        "map level logs edits 70000, past the 65535 a map can log"
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some("write an edits count up to 65535, or ram")
    );
    at(&src, &d, "70000");
}

#[test]
fn a_map_of_no_cells_is_d_map_option() {
    let src = map("cell 8 ram", "'.': empty", "");
    let d = one(&src, Code::MapOption);
    assert_eq!(d.message, "map level has no cells");
    assert_eq!(
        d.remedy.as_deref(),
        Some("write at least one row of cells between its \"\"\" lines")
    );
    at(&src, &d, "\"\"\"");
}

#[test]
fn a_map_option_is_refused_beside_another_error() {
    let src = format!(
        "{}var x: u8 = true\n",
        map("cell 12 ram", "'.': empty", "..\n")
    );
    let codes: Vec<Code> = errors(&src).iter().map(|d| d.code).collect();
    assert!(codes.contains(&Code::MapOption), "{codes:?}");
    assert!(codes.contains(&Code::TypeMismatch), "{codes:?}");
}

/// A point's kind is judged as a spawn's is: one its map's tileset lacks
/// is D-UNKNOWN-NAME, once (legend_kinds.rs reads each entry's first word,
/// which a point's kind now is; leaf `c5GAGs`).
#[test]
fn a_point_entrys_unknown_tile_kind_is_unknown_once() {
    let src = map(
        "cell 8 ram tiles ts",
        "'.': empty, 'p': lava point Start",
        ".p\n",
    );
    let got: Vec<String> = errors(&src)
        .iter()
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect();
    assert_eq!(got, ["D-UNKNOWN-NAME ts.lava is not declared"], "{src}");
}

#[test]
fn a_sprite_animations_every_out_of_range_suggests_the_nearest_bound() {
    // Diagnostics audit ▸ Part 1: the clamp is a suggestion, not a fix.
    for (every, clamped) in [("0", "1"), ("70000", "65535")] {
        let src = format!("{ASSETS}sprite runner 16x16 (a) {{\n  still: [a] every {every}\n}}\n");
        let d = one(&src, Code::CountRange);
        assert!(d.fixes.is_empty());
        let edits: Vec<(&str, &str)> = d
            .suggestions
            .iter()
            .map(|e| (e.old.as_str(), e.replacement.as_str()))
            .collect();
        assert_eq!(edits, [(every, clamped)]);
    }
}
