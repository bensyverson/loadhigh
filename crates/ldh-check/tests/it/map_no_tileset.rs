//! D-MAP-NO-TILESET (rulings ▸ Hundred-fourteenth round 2, question 891
//! (b)): a map whose tileset is not known (no `tiles NAME` option, and no
//! one tileset declares every kind of its legend) is refused at its name, so
//! no checked program has a map whose legend's spawns the typed AST lost.
//! A `tiles NAME` that names no tileset is D-UNKNOWN-NAME's.

fn all(src: &str) -> Vec<String> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .map(|d| {
            let at = src.get(d.primary.start..d.primary.end).unwrap_or("?");
            format!(
                "{} [{at}] {} | {}",
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

fn refused(src: &str) -> Vec<String> {
    all(src)
        .into_iter()
        .filter(|d| d.starts_with("D-MAP-NO-TILESET"))
        .collect()
}

const SPRITE: &str = "sprite lead 32x32 (rest)\n";

fn program(decls: &str) -> String {
    format!(
        "{SPRITE}actor A 32x32 sprite lead {{ }}\n{decls}scene Stage {{\n  map stage1\n  wait 100\n}}\nstart Stage\n"
    )
}

const MAP: &str = "map stage1 legend { '.': floor, 'a': floor spawn A } \"\"\"\n.a\n\"\"\"\n";

#[test]
fn a_map_in_a_program_with_no_tileset_is_refused() {
    let src = program(MAP);
    assert_eq!(
        refused(&src),
        [
            "D-MAP-NO-TILESET [stage1] map stage1 has no known tileset: no tileset declares floor, its legend's first kind | declare a tileset of the legend's kinds, tiles NAME (floor), and write tiles NAME in the map's options"
        ]
    );
}

#[test]
fn a_legend_no_one_tileset_covers_is_refused() {
    let src = program(
        "tiles ts (floor)\ntiles us (wall)\nmap stage1 legend { '.': floor, '#': wall } \"\"\"\n.#\n\"\"\"\n",
    );
    assert_eq!(
        refused(&src),
        [
            "D-MAP-NO-TILESET [stage1] map stage1 has no known tileset: no one tileset declares every kind of its legend (floor, wall) | write tiles NAME in the map's options, naming one of ts or us, or declare every kind in one tileset"
        ]
    );
}

#[test]
fn a_legend_two_tilesets_cover_is_refused() {
    let src = program(&format!("tiles ts (floor)\ntiles us (floor)\n{MAP}"));
    assert_eq!(
        refused(&src),
        [
            "D-MAP-NO-TILESET [stage1] map stage1 has no known tileset: ts and us both declare every kind of its legend | write tiles ts or tiles us in the map's options"
        ]
    );
}

#[test]
fn a_legend_of_one_tileset_is_clean() {
    let src = program(&format!("tiles ts (floor)\ntiles us (wall)\n{MAP}"));
    assert_eq!(refused(&src), Vec::<String>::new(), "{:#?}", all(&src));
}

#[test]
fn a_tiles_option_is_clean_whatever_the_legend() {
    let src = program(
        "tiles ts (floor)\ntiles us (floor)\nmap stage1 tiles us legend { '.': floor, 'a': floor spawn A } \"\"\"\n.a\n\"\"\"\n",
    );
    assert_eq!(refused(&src), Vec::<String>::new(), "{:#?}", all(&src));
}

#[test]
fn a_tiles_option_naming_no_tileset_is_unknown_name_alone() {
    let src = program(
        "tiles ts (floor)\nmap stage1 tiles nosuch legend { '.': floor, 'a': floor spawn A } \"\"\"\n.a\n\"\"\"\n",
    );
    assert_eq!(refused(&src), Vec::<String>::new());
    assert!(
        all(&src).iter().any(|d| d.starts_with("D-UNKNOWN-NAME")),
        "{:#?}",
        all(&src)
    );
}

/// An unrelated error elsewhere does not hide it (owners.rs ▸ merge keeps
/// only the codes it is told to beside a pass's error).
#[test]
fn the_refusal_stands_beside_another_error() {
    let src = program(&format!("{MAP}proc p() {{ wait 1 }}\n"));
    let got = all(&src);
    assert!(
        got.iter().any(|d| d.starts_with("D-MAP-NO-TILESET")),
        "{got:#?}"
    );
    assert!(got.len() > 1, "{got:#?}");
}

/// A map declared in a second file is judged there.
#[test]
fn a_map_of_a_second_file_is_refused() {
    let a = ldh_syntax::check("a.ldh", &program(""));
    let b = ldh_syntax::check("b.ldh", MAP);
    let parses = [a, b];
    let d = ldh_check::check(&parses);
    assert!(
        d.diagnostics
            .iter()
            .any(|d| d.code.name() == "D-MAP-NO-TILESET"),
        "{:#?}",
        d.diagnostics
    );
}
