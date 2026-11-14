//! The typed AST carries what the program reads from its assets as it runs
//! (leaf JOXGM2; design part 12 ▸ The typed AST 7): a sprite's animations
//! with their frames and rate, a tileset's `tileprops`, and a map's cells,
//! options and legend spawns, read from the map's text literal through its
//! legend and `{c*n}` runs (09 ▸ Map), and a legend spawn's arguments. A
//! grid the elaborator cannot read (a character the legend lacks, rows of
//! two widths, a malformed run) is a checker defect, never a guess; the
//! forms the checker refuses (map_anim_refusals.rs) leave no data and no
//! defect.

use super::core_elab_stmts::{probe, typed};

#[track_caller]
fn has(t: &str, want: &str) {
    assert!(t.contains(want), "wanted {want:?} in:\n{t}");
}

/// The program has no typed AST, and no checker defect: a diagnostic
/// refuses it.
#[track_caller]
fn refused_without_a_defect(src: &str) {
    let p = probe(src);
    assert!(p.program.is_none(), "{p:?}");
    assert!(p.defects.is_empty(), "{p:?}");
}

#[track_caller]
fn defect(src: &str, want: &str) {
    let p = probe(src);
    assert!(p.program.is_none(), "{p:?}");
    assert!(
        p.defects.iter().any(|d| d.contains(want)),
        "wanted a defect {want:?}: {p:?}"
    );
}

fn checked_typed(src: &str) -> (ldh_syntax::Parse, String) {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    (parse, src.to_owned())
}

const ASSETS: &str = "sprite hero 16x16 (idle, run1, run2)
sprite walker 16x16 (walk1, walk2) {
  walk: [walk1, walk2] every 6
}
tiles ts (empty, wall, coin)
tileprops ts { solid: [wall], pickup: [coin] }
actor Hero 16x16 sprite hero {
  every frame { }
}
actor Walker 16x16 sprite walker {
  every frame { }
}
pool walkers: Walker[2]
";

#[test]
fn a_sprites_animations_carry_their_frames_and_rate() {
    let t = typed(&format!(
        "{}sprite runner 16x16 (a, b, c) {{\n  go: [b, c, a] every 8\n  ago: [c, b] every 3\n}}\n",
        ASSETS
    ));
    // Animations are in name order (`AssetDecl::anims`).
    has(&t, "anim ago: [c, b] every 3\n");
    has(&t, "anim go: [b, c, a] every 8\n");
    has(&t, "anim walk: [walk1, walk2] every 6\n");
}

#[test]
fn a_tilesets_properties_are_its_tileprops() {
    let t = typed(ASSETS);
    has(
        &t,
        "tiles ts kinds empty, wall, coin\n    prop solid: [wall]\n    prop pickup: [coin]\n",
    );
}

#[test]
fn a_maps_options_rows_and_legend_spawns_are_typed() {
    let t = typed(&format!(
        "{ASSETS}map level cell 8 ram legend {{ '.': empty, '#': wall, 'o': coin, '@': empty spawn Hero, 'w': empty spawn Walker in walkers }} \"\"\"\n{{#*4}}\n#w@#\n#o.w\n\"\"\"\n"
    ));
    has(&t, "map level\n    cell 8 ram tiles ts 4x3\n");
    has(
        &t,
        "    row 0: wall*4\n    row 1: wall, empty*2, wall\n    row 2: wall, coin, empty*2\n",
    );
    // Reading order: row 1's walker, then its hero, then row 2's walker.
    has(
        &t,
        "    spawn Walker in walkers at r1c1\n    spawn Hero at r1c2\n    spawn Walker in walkers at r2c3\n",
    );
}

#[test]
fn a_maps_tiles_option_names_its_tileset() {
    let t = typed(&format!(
        "{ASSETS}tiles other (empty, wall)\nmap level cell 16 tiles other legend {{ '.': empty }} \"\"\"\n..\n\"\"\"\n"
    ));
    has(&t, "    cell 16 tiles other 2x1\n    row 0: empty*2\n");
}

// This was `a_spawn_only_legend_entry_leaves_its_cell_without_a_tile_kind`:
// `'@': spawn Hero` is now D-LEGEND-NO-TILE (rulings ▸ Eighty-second round
// 5), so the typed AST never holds its cell. It was then
// `a_named_points_cell_has_no_tile_kind`: a named point gave its cell no
// kind until rulings ▸ Eighty-third round 1 (leaf `c5GAGs`) gave a point
// entry its tile, `'p': wall point Start`.
#[test]
fn a_named_points_cell_has_its_tile_kind() {
    let t = typed(&format!(
        "{ASSETS}map level cell 8 ram legend {{ '.': empty, 'p': wall point Start }} \"\"\"\n.p\n\"\"\"\n"
    ));
    has(&t, "    row 0: empty, wall\n");
}

#[test]
fn a_point_entry_with_no_tile_kind_is_refused_without_a_defect() {
    refused_without_a_defect(&format!(
        "{ASSETS}map level cell 8 ram legend {{ '.': empty, 'p': point Start }} \"\"\"\n.p\n\"\"\"\n"
    ));
}

#[test]
fn a_spawn_only_legend_entry_is_refused_without_a_defect() {
    refused_without_a_defect(&format!(
        "{ASSETS}map level cell 8 ram legend {{ '.': empty, '@': spawn Hero }} \"\"\"\n.@\n\"\"\"\n"
    ));
}

#[test]
fn a_grid_character_the_legend_lacks_is_a_defect() {
    defect(
        &format!("{ASSETS}map level cell 8 ram legend {{ '.': empty }} \"\"\"\n.x\n\"\"\"\n"),
        "a map cell whose character the legend lacks: level",
    );
}

#[test]
fn rows_of_two_widths_are_a_defect() {
    defect(
        &format!("{ASSETS}map level cell 8 ram legend {{ '.': empty }} \"\"\"\n..\n.\n\"\"\"\n"),
        "a map whose rows differ in width: level",
    );
}

#[test]
fn a_malformed_run_is_a_defect() {
    defect(
        &format!("{ASSETS}map level cell 8 ram legend {{ '.': empty }} \"\"\"\n{{.*x}}\n\"\"\"\n"),
        "a map cell whose character the legend lacks: level",
    );
}

// This was `a_legend_spawn_with_arguments_is_a_defect`: 05 ▸ Spawn points
// in maps lets a legend entry's `pos:` and `cell:` arguments override the
// legend's values, so a legend spawn's arguments are typed as a spawn
// statement's are and carried by every cell of the entry (leaf x8F39B).
#[test]
fn a_legend_spawns_arguments_are_typed_and_carried_by_each_cell() {
    let t = typed(&format!(
        "{ASSETS}map level cell 8 ram legend {{ '.': empty, 'w': empty spawn Walker(pos: (4, 2)) in walkers, 'v': empty spawn Walker() in walkers }} \"\"\"\n.wv\nw..\n\"\"\"\n"
    ));
    has(
        &t,
        "    spawn Walker(pos: v2(4.0px, 2.0px)) in walkers at r0c1\n",
    );
    has(&t, "    spawn Walker in walkers at r0c2\n");
    has(
        &t,
        "    spawn Walker(pos: v2(4.0px, 2.0px)) in walkers at r1c0\n",
    );
}

#[test]
fn a_legend_spawn_argument_of_the_wrong_type_is_refused() {
    let src = format!(
        "{ASSETS}map level cell 8 ram legend {{ '.': empty, 'w': empty spawn Walker(pos: true) in walkers }} \"\"\"\n.w\n\"\"\"\n"
    );
    let codes = codes(&src);
    assert!(codes.contains(&ldh_diag::Code::TypeMismatch), "{codes:?}");
}

#[test]
fn a_legend_spawn_argument_naming_no_field_is_refused() {
    let src = format!(
        "{ASSETS}map level cell 8 ram legend {{ '.': empty, 'w': empty spawn Walker(zz: 1) in walkers }} \"\"\"\n.w\n\"\"\"\n"
    );
    let codes = codes(&src);
    assert!(
        codes.iter().any(|c| *c != ldh_diag::Code::CheckerGap),
        "{codes:?}"
    );
}

/// The error codes `ldh_check::check` gives `src`.
fn codes(src: &str) -> Vec<ldh_diag::Code> {
    let (parse, _) = checked_typed(src);
    let files = [parse];
    ldh_check::check(&files)
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| d.code)
        .collect()
}

#[test]
fn a_legend_character_written_twice_is_d_member_twice() {
    let src = format!(
        "{ASSETS}map level cell 8 ram legend {{ '.': empty, '.': wall }} \"\"\"\n..\n\"\"\"\n"
    );
    let (parse, _) = checked_typed(&src);
    let files = [parse];
    let checked = ldh_check::check(&files);
    let d: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.code == ldh_diag::Code::MemberTwice)
        .collect();
    assert_eq!(d.len(), 1, "{:?}", checked.diagnostics);
    assert_eq!(
        d[0].message,
        "'.' is named twice in the legend of map level"
    );
    // At the second entry's character.
    let at = src.find("'.': wall").unwrap();
    assert_eq!(d[0].primary.start, at, "{:?}", d[0]);
}

#[test]
fn ram_double_is_typed_as_both() {
    let t = typed(&format!(
        "{ASSETS}map level cell 8 ram double legend {{ '.': empty }} \"\"\"\n..\n\"\"\"\n"
    ));
    has(&t, "    cell 8 ram double tiles ts 2x1\n");
    let t = typed(&format!(
        "{ASSETS}map level cell 8 double legend {{ '.': empty }} \"\"\"\n..\n\"\"\"\n"
    ));
    has(&t, "    cell 8 double tiles ts 2x1\n");
}

// This was `map_options_the_typed_ast_cannot_hold_are_defects`: each is now
// D-MAP-OPTION or D-MEMBER-TWICE (rulings ▸ Eighty-second round 8).
#[test]
fn refused_map_options_leave_no_defect() {
    let map = |opts: &str| {
        format!("{ASSETS}map level {opts} legend {{ '.': empty }} \"\"\"\n..\n\"\"\"\n")
    };
    for opts in [
        "cell 12 ram",
        "cell 256 ram",
        "cell 8 edits 70000",
        "cell 8 cell 16",
        "cell 8 ram edits 4",
    ] {
        refused_without_a_defect(&map(opts));
    }
}

#[test]
fn a_crlf_maps_rows_lose_their_carriage_returns() {
    let t = typed(&format!(
        "{ASSETS}map level cell 8 ram legend {{ '.': empty, '#': wall }} \"\"\"\r\n.#\r\n#.\r\n\"\"\"\r\n"
    ));
    has(
        &t,
        "    cell 8 ram tiles ts 2x2\n    row 0: empty, wall\n    row 1: wall, empty\n",
    );
}

// This was `a_map_with_no_cells_is_a_defect`: it is now D-MAP-OPTION.
#[test]
fn a_map_with_no_cells_leaves_no_defect() {
    refused_without_a_defect(&format!(
        "{ASSETS}map level cell 8 ram legend {{ '.': empty }} \"\"\"\n\"\"\"\n"
    ));
}

#[test]
fn a_scenes_origin_is_its_own_declaration_not_start() {
    // The skeleton's origins were keyed by name, so `start Level`, a later
    // item named `Level`, took the scene's origin, and the interpreter
    // named "start Level" for the scene's setting.
    let (parse, src) = checked_typed("scene Level {\n  wait 1\n}\nstart Level\n");
    let files = [parse];
    let checked = ldh_check::check(&files);
    let typed = checked.runnable().expect("a typed AST");
    let o = typed.scenes[0].origin;
    let text = &src[o.span.start as usize..o.span.end as usize];
    assert!(text.starts_with("scene Level"), "{text:?}");
}

#[test]
fn a_tileprops_leaves_its_tilesets_file_alone() {
    // `tileprops ts` is an item named `ts` too, and set the tileset's path
    // to its own, none.
    let (parse, _) = checked_typed(
        "tiles ts from \"assets/tiles/ts.png\" (empty, wall)\ntileprops ts { solid: [wall] }\n",
    );
    let files = [parse];
    let checked = ldh_check::check(&files);
    let typed = checked.runnable().expect("a typed AST");
    let ts = typed.assets.iter().find(|a| a.name == "ts").unwrap();
    assert_eq!(ts.path.as_deref(), Some("assets/tiles/ts.png"));
    let o = ts.origin;
    assert_eq!(
        &files[0].source()[o.span.start as usize..o.span.start as usize + 8],
        "tiles ts"
    );
}

#[test]
fn a_legend_spawn_of_no_actor_kind_is_a_defect() {
    // Neither checker refuses it, so the elaborator does not skip it.
    defect(
        &format!(
            "{ASSETS}map level cell 8 ram legend {{ '.': empty, 'z': empty spawn Zed }} \"\"\"\n.z\n\"\"\"\n"
        ),
        "a legend spawn of no actor kind: level",
    );
}

#[test]
fn a_legend_spawn_into_a_pool_of_another_kind_is_a_defect() {
    defect(
        &format!(
            "{ASSETS}map level cell 8 ram legend {{ '.': empty, 'h': empty spawn Hero in walkers }} \"\"\"\n.h\n\"\"\"\n"
        ),
        "a legend spawn into no pool of its kind: level",
    );
}

// This was `an_animation_with_no_rate_says_none`: an animation with no
// `every` is now D-ANIM-NO-EVERY (rulings ▸ Eighty-second round 6).
#[test]
fn an_animation_with_no_rate_leaves_no_defect() {
    refused_without_a_defect(&format!(
        "{ASSETS}sprite runner 16x16 (a, b) {{\n  go: [b, a]\n}}\n"
    ));
}
