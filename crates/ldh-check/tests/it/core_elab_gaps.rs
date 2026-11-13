//! Expression forms that kept corpus programs from a typed AST (leaf
//! Gq9lnJ), each built as 03/04/05 state it.

use super::core_elab_stmts::{refused, typed};

#[track_caller]
fn has(t: &str, want: &str) {
    assert!(t.contains(want), "wanted {want} in:\n{t}");
}

#[test]
fn dir_written_with_its_enum_name_is_the_built_in_dir() {
    // fixtures/parse/checker/TwelfthRound.optional_dir.ldh; topdown.ldh.
    let t = typed(
        "var d: Dir = Dir.down\nfn behind() -> Dir? {\n  if d == Dir.up { return Dir.down }\n  return none\n}",
    );
    has(&t, "var d: Dir = Dir.down");
}

#[test]
fn a_qualified_dir_member_in_a_table_cell_is_a_dir() {
    // Review rv48 F5 (probe rv48_red_a_qualified_dir_member_is_a_dir).
    let p =
        super::core_elab_stmts::probe("record R { d: Dir }\ntable t: R (d) {\n  TWO: Dir.up\n}");
    assert!(p.diags.is_empty(), "{:?}", p.diags);
}

#[test]
fn a_value_that_needs_its_place_says_nothing_after_the_place_fails() {
    // plat.ldh's `set walkers[0]?.pos = (64, 120)` (review rv48 F4): the
    // place's own failure is the one report; the tuple, which only its
    // place could type, adds no D-ANNOTATION-NEEDED.
    for src in [
        "proc go() {\n  nosuch = (1, 2)\n}",
        "proc go() {\n  nosuch.pos = (1, 2)\n}",
    ] {
        let p = super::core_elab_stmts::probe(src);
        assert!(p.diags.is_empty(), "{src}\n{:?}", p.diags);
    }
}

#[test]
fn a_dir_member_that_is_none_is_refused() {
    let d = refused("var d: Dir = Dir.north");
    assert!(
        d.starts_with("D-UNKNOWN-MEMBER") || d.contains("north"),
        "{d}"
    );
}
