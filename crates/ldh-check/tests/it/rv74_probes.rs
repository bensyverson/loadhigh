//! Review rv74's probes of commit 76f6a101 (leaf JOXGM2: asset data in the
//! typed AST). Each is marked `#[ignore = "rv74 F<n>: ..."]` and fails
//! under `--include-ignored` while its finding stands.

use super::core_elab_stmts::probe;

const ASSETS: &str = "sprite hero 16x16 (idle, run1, run2)
tiles ts (empty, wall, coin)
actor Hero 16x16 sprite hero {
  every frame { }
}
pool heroes: Hero[2]
";

/// Whether the checker refuses `src` (an error, or no typed AST).
fn refused(src: &str) -> bool {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let files = [parse];
    let checked = ldh_check::check(&files);
    checked
        .diagnostics
        .iter()
        .any(|d| d.severity == ldh_diag::Severity::Error)
        || checked.runnable().is_none()
}

/// The source text a scene's typed origin starts at.
fn scene_origin(src: &str) -> String {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let files = [parse];
    let checked = ldh_check::check(&files);
    let typed = checked.runnable().expect("a typed AST");
    let o = typed.scenes[0].origin;
    src[o.span.start as usize..].chars().take(20).collect()
}

/// A legend that gives one character two meanings is ambiguous; the
/// elaborator takes the first entry (asset_data.rs ▸ read_map's `find`)
/// and neither checker refuses it, so `'.'` silently means `empty` here
/// and `wall` is dropped. Fail-closed would be a refusal (a gap at least).
#[test]
#[ignore = "rv74 F3: a legend with one character twice is accepted, the first entry silently winning"]
fn rv74_a_legend_character_written_twice_is_refused() {
    let src = format!(
        "{ASSETS}map level cell 8 ram legend {{ '.': empty, '.': wall }} \"\"\"\n..\n\"\"\"\n"
    );
    let p = probe(&src);
    assert!(
        refused(&src),
        "accepted; typed: {}",
        p.program.unwrap_or_default()
    );
}

/// 09 and the typed AST's own doc (`MapData::cell`: "`cell 8` or `cell
/// 16`") allow two cell sizes. asset_data.rs ▸ options reads `cell 256`
/// as 8 (`u8::try_from` failing to `unwrap_or(8)`) and keeps `cell 12`
/// as 12, and neither checker refuses either: the interpreter then places
/// legend spawns on a grid no part defines.
#[test]
#[ignore = "rv74 F4: `cell 12` is accepted as 12 and `cell 256` silently becomes `cell 8`"]
fn rv74_a_cell_size_other_than_8_or_16_is_refused() {
    let twelve =
        format!("{ASSETS}map level cell 12 ram legend {{ '.': empty }} \"\"\"\n..\n\"\"\"\n");
    let big =
        format!("{ASSETS}map level cell 256 ram legend {{ '.': empty }} \"\"\"\n..\n\"\"\"\n");
    let shown = |s: &str| {
        probe(s)
            .program
            .unwrap_or_default()
            .lines()
            .filter(|l| l.contains("cell "))
            .collect::<Vec<_>>()
            .join("; ")
    };
    assert!(
        refused(&twelve) && refused(&big),
        "cell 12 typed as {:?}, cell 256 typed as {:?}",
        shown(&twelve),
        shown(&big)
    );
}

/// `edits 70000` overflows the `u16` the elaborator reads it as, and
/// asset_data.rs ▸ options then drops the option, typing the map as ROM
/// (or `ram`), with no refusal.
#[test]
#[ignore = "rv74 F4: `edits 70000` silently becomes a ROM map"]
fn rv74_an_edits_count_past_u16_is_refused() {
    let src = format!(
        "{ASSETS}map level cell 8 edits 70000 legend {{ '.': empty }} \"\"\"\n..\n\"\"\"\n"
    );
    let p = probe(&src);
    assert!(
        refused(&src),
        "accepted; typed: {:?}",
        p.program
            .unwrap_or_default()
            .lines()
            .filter(|l| l.contains("cell "))
            .collect::<Vec<_>>()
    );
}

/// `ram double` (spikes/s4/blocks.ldh's `map well … ram double`) is typed
/// as `double` alone: `MapStorage` has no room for both, so the typed AST
/// says the map has no shadow, and the interpreter's `settile` stops on
/// it as "not `ram`".
#[test]
#[ignore = "rv74 F5: `ram double` is typed as `double`, losing `ram`"]
fn rv74_ram_double_keeps_ram() {
    let src =
        format!("{ASSETS}map level cell 8 ram double legend {{ '.': empty }} \"\"\"\n..\n\"\"\"\n");
    let t = probe(&src).program.expect("a typed AST");
    let line = t.lines().find(|l| l.contains("cell 8")).unwrap().to_owned();
    assert!(line.contains("ram"), "{line:?}");
}

/// The skeleton's origin fix (program_decls.rs) leaves out `start`,
/// `tileprops` and `tilepal`, but a `test` is an item with a name too, in
/// a namespace of its own, so `test Level "…"` after `scene Level` still
/// takes the scene's origin.
#[test]
#[ignore = "rv74 F6: a test named like a scene takes the scene's origin"]
fn rv74_a_test_named_like_a_scene_leaves_its_origin_alone() {
    let src = "scene Level {\n  wait 1\n}\nstart Level\ntest Level \"x\" in Level {\n  tick 1\n}\n";
    let at = scene_origin(src);
    assert!(at.starts_with("scene Level"), "{at:?}");
}

/// The same for `game Level { … }` written after the scene.
#[test]
#[ignore = "rv74 F6: a game named like a scene takes the scene's origin"]
fn rv74_a_game_named_like_a_scene_leaves_its_origin_alone() {
    let src = "scene Level {\n  wait 1\n}\nstart Level\ngame Level { target: dmg, edition: 1 }\n";
    let at = scene_origin(src);
    assert!(at.starts_with("scene Level"), "{at:?}");
}
