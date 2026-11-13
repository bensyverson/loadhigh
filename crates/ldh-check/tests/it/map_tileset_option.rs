//! A map's tileset read from every file of the game (tiles.rs ▸ TileIndex;
//! review rv60 F1, F2): its `tiles NAME` option where that names a
//! tileset, and a name declared twice keeps its first declaration.

fn today(files: &[(&str, &str)]) -> Vec<String> {
    let parses: Vec<_> = files.iter().map(|(n, s)| ldh_syntax::check(n, s)).collect();
    for p in &parses {
        assert!(p.errors().is_empty(), "{:?}", p.errors());
    }
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .filter(|d| d.code.name().starts_with("D-"))
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

#[track_caller]
fn has(d: &[String], want: &str) {
    assert!(d.iter().any(|x| x.contains(want)), "wanted {want}: {d:?}");
}

const SETS: &str = "tiles forest (grass, tree)\ntiles cave (rock, mud)\n";

/// `tiles NAME` naming no tileset gives the map none, so it is a bare `map`
/// in a program of several tilesets, never a handle of a type that is no
/// tileset's.
#[test]
fn an_option_naming_no_tileset_gives_a_bare_map() {
    let src = format!(
        "{SETS}map lv cell 8 ram tiles nosuch legend {{ '.': rock }} \"\"\"\n.\n\"\"\"\nproc p() {{\n  let k = tile_at(lv, 0, 0)\n}}\n"
    );
    has(&today(&[("t.ldh", &src)]), "D-TILE-AT-TILESETS");
}

/// The elaborator's errors and defects.
fn core(files: &[(&str, &str)]) -> Vec<String> {
    let parses: Vec<_> = files.iter().map(|(n, s)| ldh_syntax::check(n, s)).collect();
    let p = ldh_check::core_lang::debug::elaborated(&parses);
    p.diags
        .into_iter()
        .chain(p.earlier)
        .chain(p.defects.into_iter().map(|d| format!("DEFECT {d}")))
        .collect()
}

fn option_map(set: &str) -> String {
    format!(
        "{SETS}sprite hero 8x8 (a)\nmap lv cell 8 ram tiles {set} legend {{ '.': rock }} \"\"\"\n.\n\"\"\"\n"
    )
}

/// `tiles NAME` naming nothing declared is D-UNKNOWN-NAME at the name, with
/// the nearest tileset, in both checkers (review rv60 follow-up).
#[test]
fn an_option_naming_nothing_is_an_unknown_name() {
    let src = option_map("forst");
    let files = [("t.ldh", src.as_str())];
    let want = "D-UNKNOWN-NAME forst is not declared; nearest: forest";
    assert_eq!(today(&files), [want]);
    let c = core(&files);
    assert!(
        c.len() == 1
            && c[0].starts_with("D-UNKNOWN-NAME [forst] forst is not declared; nearest: forest"),
        "{c:?}"
    );
}

/// `tiles NAME` naming a declaration that is no tileset (a sprite, an
/// `animtiles`) is D-UNKNOWN-NAME for the tileset of that name.
#[test]
fn an_option_naming_no_tileset_is_an_unknown_name() {
    let src = option_map("hero");
    let files = [("t.ldh", src.as_str())];
    assert_eq!(
        today(&files),
        ["D-UNKNOWN-NAME tileset hero is not declared"]
    );
    let c = core(&files);
    assert!(
        c.len() == 1 && c[0].starts_with("D-UNKNOWN-NAME [hero] tileset hero is not declared"),
        "{c:?}"
    );
}

/// A tileset declared twice, in two files, keeps the first's kinds: the
/// second's are not its members.
#[test]
fn a_tileset_declared_twice_keeps_the_first_kinds() {
    let d = today(&[
        ("a.ldh", "tiles forest (grass, tree)\n"),
        (
            "b.ldh",
            "tiles forest (rock, mud)\nproc p() {\n  let k = forest.rock\n}\n",
        ),
    ]);
    has(&d, "D-UNKNOWN-NAME");
}
