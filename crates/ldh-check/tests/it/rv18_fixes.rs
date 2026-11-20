//! The fixes for review rv18 (leaf `kjpIxc`), beyond its probes in
//! rv18_probes.rs: the exact wordings, and the cases the probes leave out.

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p]).diagnostics
}

/// Each diagnostic as `CODE: message :line`.
fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| format!("{}: {} :{}", d.code.name(), d.message, d.primary.line))
        .collect()
}

// ---- F4: a map's tileset is the one that declares all its legend's kinds ----

/// Two tilesets that both declare every kind of the map's legend: the map's
/// tileset is not known, so it is a bare `map` of any tileset, and
/// `settile` through it is D-TILE-AT-TILESETS, once for the handle (03 ▸
/// Asset handles, Revision 122; review rv60 F5). This test read the map
/// as untyped, and both calls clean, as Revision 42 had it; the elaborator
/// holds no untyped value, and typed the map a bare `map` already. Since
/// question 891 (b) the map itself is refused too, D-MAP-NO-TILESET; the
/// bare-map typing stays what the `settile` reads.
#[test]
fn a_map_whose_kinds_two_tilesets_both_declare_is_a_bare_map() {
    assert_eq!(
        all(
            "tiles a (x, y)\ntiles b (x, y)\nmap m cell 8 legend { '.': x } \"\"\"\n.\n\"\"\"\nproc p() {\n  settile(m, 0, 0, a.x)\n  settile(m, 0, 0, b.y)\n}\n",
        ),
        [
            "D-MAP-NO-TILESET: map m has no known tileset: a and b both declare every kind of its legend :3",
            "D-TILE-AT-TILESETS: settile(m, …): m is a map of any tileset (a, b); a tile kind needs one; and 1 more place in proc p :7"
        ]
    );
}

/// No tileset declares every kind of the legend (09 refuses that legend
/// elsewhere): the map is a bare `map`, as above (it was untyped).
#[test]
fn a_map_whose_kinds_no_one_tileset_declares_is_a_bare_map() {
    assert_eq!(
        all(
            "tiles ts (empty, wall)\ntiles other (rock)\nmap m cell 8 legend { '.': empty, '#': rock } \"\"\"\n#.\n\"\"\"\nproc p() {\n  settile(m, 0, 0, other.rock)\n  settile(m, 0, 0, ts.wall)\n}\n",
        ),
        [
            "D-MAP-NO-TILESET: map m has no known tileset: no one tileset declares every kind of its legend (empty, rock) :3",
            "D-TILE-AT-TILESETS: settile(m, …): m is a map of any tileset (ts, other); a tile kind needs one; and 1 more place in proc p :7"
        ]
    );
}

/// The one tileset that declares all of the kinds is the map's, even
/// when it is declared after another that has the first kind.
#[test]
fn the_tileset_with_every_kind_types_the_map() {
    let got = all(
        "tiles ts (empty, wall)\ntiles other (empty, rock)\nmap m cell 8 legend { '.': empty, '#': rock } \"\"\"\n#.\n\"\"\"\nproc p() {\n  settile(m, 0, 0, ts.wall)\n}\n",
    );
    assert_eq!(
        got,
        vec![
            "D-TYPE-MISMATCH: expected other.Tile in argument tile of settile, found ts.Tile (ts.wall) :7"
        ]
    );
}

// ---- F1: a literal index out of range wherever a value is checked ----------

#[test]
fn a_literal_index_out_of_range_as_an_argument_names_the_parameter() {
    let got = all(
        "record Foe { hp: u8 }\nvar foes: Foe[4]\nproc hit(t: foes.Index) {\n}\nproc p() {\n  hit(4)\n  hit(3)\n}\n",
    );
    assert_eq!(
        got,
        vec!["D-LITERAL-RANGE: 4 does not fit foes.Index (max 3) in argument t of hit :6"]
    );
}

// ---- F2: kinds of two tilesets compared --------------------------------------

#[test]
fn kinds_of_two_tilesets_compared_name_both() {
    let got = all(
        "tiles ts (empty, wall)\ntiles other (rock)\nmap cave cell 8 tiles other legend { '.': rock } \"\"\"\n.\n\"\"\"\nvar g: bool = false\nproc p() {\n  g = tile_at(cave, 0, 0) == ts.wall\n  g = other.rock != ts.empty\n  g = other.rock == tile_at(cave, 1, 1)\n}\n",
    );
    assert_eq!(
        got,
        vec![
            "D-TYPE-MISMATCH: expected other.Tile in a comparison with tile_at(cave, 0, 0), found ts.Tile (ts.wall) :8",
            "D-TYPE-MISMATCH: expected other.Tile in a comparison with other.rock, found ts.Tile (ts.empty) :9",
        ]
    );
}

// ---- F3: negating a typed index ------------------------------------------------

#[test]
fn negating_a_typed_index_names_it_a_u8() {
    let got = all(
        "record Foe { hp: u8 }\nvar foes: Foe[4]\nproc p() {\n  let i: foes.Index = 1\n  let k = -i\n}\n",
    );
    assert_eq!(
        got,
        vec!["D-NEGATE-UNSIGNED: -i negates an unsigned u8; write the widening out :5"]
    );
}

// ---- F5: an index into an array of no elements ----------------------------------

#[test]
fn an_index_into_an_empty_array_has_no_max() {
    let ds = checked("var e: u8[0]\nvar n: u8 = 0\nproc p() {\n  n = e[0]\n}\n");
    assert_eq!(ds.len(), 1, "{ds:#?}");
    assert_eq!(ds[0].message, "0 does not fit an index of e in e[0]");
    assert_eq!(
        ds[0].remedy.as_deref(),
        Some("the array has no elements to index")
    );
}

// ---- F7: a name the module lacks, declared and imported --------------------------

#[test]
fn declared_and_imported_name_the_module_lacks_says_so() {
    let ds = checked("use std.platformer { nosuch }\nvar nosuch: u8 = 0\n");
    let twice: Vec<_> = ds
        .iter()
        .filter(|d| d.code.name() == "D-MEMBER-TWICE")
        .collect();
    assert_eq!(twice.len(), 1, "{ds:#?}");
    assert_eq!(
        twice[0].remedy.as_deref(),
        Some("leave nosuch out of the braces of use std.platformer, which has no nosuch")
    );
}

// ---- F8: a scene field's typed index ----------------------------------------------

#[test]
fn a_scene_fields_typed_index_says_a_typed_index_is_top_level() {
    let ds = checked(
        "record Foe { hp: u8 }\nscene S {\n  squad: Foe[3] = [Foe(hp: 1), Foe(hp: 1), Foe(hp: 1)]\n  cur: squad.Index = 0\n  yield\n}\n",
    );
    assert_eq!(ds.len(), 1, "{ds:#?}");
    assert_eq!(ds[0].code.name(), "D-UNKNOWN-NAME");
    assert_eq!(ds[0].message, "squad.Index is not declared");
    assert_eq!(
        ds[0].remedy.as_deref(),
        // "of records" went with rulings ▸ Forty-eighth round 25: every
        // top-level array has a typed index.
        Some("a typed index is of a top-level array, and squad is none: use u8")
    );
}

/// A typo in a top-level array's name is still named by its head.
#[test]
fn an_undeclared_head_of_a_typed_index_is_not_declared() {
    let got = all("record Foe { hp: u8 }\nvar foes: Foe[4]\nvar i: fooes.Index = 0\n");
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].starts_with("D-UNKNOWN-NAME: fooes"), "{got:#?}");
}
