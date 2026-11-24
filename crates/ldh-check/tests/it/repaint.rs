//! `repaint(m, x, y)` (05 ▸ Maps; 05-kernel-rogue ▸ std.bigsprite): puts the
//! map's own current tile for cell (x, y) back on the background, as
//! `settile(m, x, y, tile_at(m, x, y))` would, with no tile type: so it
//! checks through a bare `map` in a program of no, one or several
//! tilesets, where `tile_at` and `settile` need the handle's tileset.

use ldh_check::check;

fn all(src: &str) -> Vec<String> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    check(&parses)
        .diagnostics
        .iter()
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect()
}

/// Two tilesets, a map of each (one by its legend, one by `tiles`).
const TWO: &str = "tiles ts (empty, wall)
tiles other (rock, sand)
map level cell 8 ram legend { '.': empty, '#': wall } \"\"\"
#.
\"\"\"
map cave cell 8 ram tiles other legend { '.': rock } \"\"\"
.
\"\"\"
";

/// One tileset, one map.
const ONE: &str = "tiles ts (empty, wall)
map level cell 8 ram legend { '.': empty, '#': wall } \"\"\"
#.
\"\"\"
";

fn one(src: &str, starts: &str) {
    let got = all(src);
    assert_eq!(got.len(), 1, "{src}\n{got:#?}");
    assert!(got[0].starts_with(starts), "{got:#?}");
}

#[test]
fn repaint_takes_a_map_and_a_cell_and_has_no_result() {
    for decls in [ONE, TWO] {
        let src = format!("{decls}proc p() {{\n  repaint(level, 1, 0)\n}}\n");
        assert_eq!(all(&src), Vec::<String>::new(), "{src}");
    }
}

#[test]
fn repaint_through_a_bare_map_checks_with_one_tileset_and_with_several() {
    // `tile_at` and `settile` through a bare `map` are D-TILE-AT-TILESETS
    // where the program has several tilesets; `repaint` reads no tile kind.
    for decls in [ONE, TWO] {
        let src = format!(
            "{decls}proc p(m: map) {{\n  repaint(m, 1, 0)\n}}\nscene S {{\n  map level\n  repaint(map, 0, 0)\n  wait 1\n}}\nstart S\n"
        );
        let got = all(&src);
        assert!(
            !got.iter().any(|d| d.contains("D-TILE-AT-TILESETS")),
            "{got:#?}"
        );
        assert_eq!(got, Vec::<String>::new(), "{src}");
    }
    let settile = format!("{TWO}proc p(m: map) {{\n  settile(m, 1, 0, tile_at(m, 1, 0))\n}}\n");
    assert!(
        all(&settile)
            .iter()
            .any(|d| d.contains("D-TILE-AT-TILESETS")),
        "the statement repaint stands for is still refused"
    );
}

#[test]
fn repaint_through_a_bare_map_checks_in_a_program_of_no_tileset() {
    let src = "proc p(m: map) {\n  repaint(m, 1, 0)\n}\n";
    assert_eq!(all(src), Vec::<String>::new());
}

#[test]
fn repaint_takes_the_typed_handle_of_either_tileset() {
    let src = format!(
        "{TWO}proc p(m: ts.Map, n: other.Map) {{\n  repaint(m, 0, 0)\n  repaint(n, 0, 0)\n  repaint(cave, 0, 0)\n}}\n"
    );
    assert_eq!(all(&src), Vec::<String>::new(), "{src}");
}

#[test]
fn repaint_of_a_number_is_a_mismatch() {
    one(
        &format!("{ONE}proc p() {{\n  repaint(3, 1, 0)\n}}\n"),
        "D-TYPE-MISMATCH: expected map in argument m of repaint",
    );
}

#[test]
fn repaint_cells_are_integers() {
    one(
        &format!("{ONE}proc p() {{\n  repaint(level, true, 0)\n}}\n"),
        "D-TYPE-MISMATCH: expected i16 in argument x of repaint",
    );
}

#[test]
fn repaint_takes_three_arguments() {
    one(
        &format!("{ONE}proc p() {{\n  repaint(level, 1)\n}}\n"),
        "D-ARG-COUNT: repaint: nothing is passed for y: i16, declared without a default",
    );
    one(
        &format!("{ONE}proc p() {{\n  repaint(level, 1, 0, 0)\n}}\n"),
        "D-ARG-COUNT: repaint takes 3 arguments; this call passes 4",
    );
}

/// No result: the call is typed `()`, as `settile`'s is.
#[test]
fn repaint_has_no_result() {
    let src = format!(
        "{ONE}proc p() {{\n  let a = repaint(level, 1, 0)\n  let b = settile(level, 0, 0, ts.wall)\n}}\n"
    );
    let parses = [ldh_syntax::check("t.ldh", &src)];
    let c = ldh_check::check(&parses);
    let at = |needle: &str| {
        let off = src.find(needle).unwrap();
        c.program
            .expr_types
            .iter()
            .filter(|(k, _)| k.start == off && k.kind == ldh_syntax::NodeKind::CallExpr)
            .map(|(_, t)| t.to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(at("repaint(level"), vec!["()"]);
    assert_eq!(at("settile(level"), vec!["()"]);
}

#[test]
fn repaint_writes_the_background_so_a_fn_may_not_call_it() {
    one(
        &format!("{ONE}fn f() -> u8 {{\n  repaint(level, 1, 0)\n  return 1\n}}\n"),
        "D-FN-IMPURE: fn f writes field background",
    );
}

/// `repaint` queues one byte in one entry, as `settile` does
/// (effects/budget.rs ▸ size): the same statements overrun the same tick
/// budget.
#[test]
fn repaint_counts_against_the_tick_budget_as_settile_does() {
    let body = |call: &str| {
        let lines: String = (0..40).map(|_| format!("  {call}\n")).collect();
        format!("{ONE}scene S {{\n  map level\n  wait 1\n{lines}  wait 9\n}}\nstart S\n")
    };
    let settile = all(&body("settile(level, 1, 0, ts.wall)"));
    let repaint = all(&body("repaint(level, 1, 0)"));
    let budget = |v: &[String]| {
        v.iter()
            .filter(|d| d.starts_with("D-WRITES-EXCEED"))
            .count()
    };
    assert!(budget(&settile) > 0, "{settile:#?}");
    assert_eq!(budget(&repaint), budget(&settile), "{repaint:#?}");
}
