//! The typed AST carries what the program reads from its assets as it runs
//! (leaf JOXGM2; design part 12 ▸ The typed AST 7): a sprite's animations
//! with their frames and rate, a tileset's `tileprops`, and a map's cells,
//! options and legend spawns, read from the map's text literal through its
//! legend and `{c*n}` runs (09 ▸ Map). A grid the elaborator cannot read
//! (a character the legend lacks, rows of two widths, a malformed run) or
//! a legend spawn with arguments is a checker defect, never a guess.

use super::core_elab_stmts::{probe, typed};

#[track_caller]
fn has(t: &str, want: &str) {
    assert!(t.contains(want), "wanted {want:?} in:\n{t}");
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

#[test]
fn a_spawn_only_legend_entry_leaves_its_cell_without_a_tile_kind() {
    // No part gives `'@': spawn Hero`'s cell a tile (question 434): the
    // typed AST says none, and the interpreter stops if it is read.
    let t = typed(&format!(
        "{ASSETS}map level cell 8 ram legend {{ '.': empty, '@': spawn Hero }} \"\"\"\n.@\n\"\"\"\n"
    ));
    has(&t, "    row 0: empty, -\n    spawn Hero at r0c1\n");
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

#[test]
fn a_legend_spawn_with_arguments_is_a_defect() {
    defect(
        &format!(
            "{ASSETS}map level cell 8 ram legend {{ '.': empty, 'w': empty spawn Walker() in walkers }} \"\"\"\n.w\n\"\"\"\n"
        ),
        "a legend spawn with arguments: level",
    );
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

#[test]
fn an_animation_with_no_rate_says_none() {
    // `every` is optional in the grammar and no part gives a default
    // (question 435).
    let t = typed(&format!(
        "{ASSETS}sprite runner 16x16 (a, b) {{\n  go: [b, a]\n}}\n"
    ));
    has(&t, "    anim go: [b, a]\n");
}
