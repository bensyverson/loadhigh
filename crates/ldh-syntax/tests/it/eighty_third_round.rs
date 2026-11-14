//! Rulings ▸ Eighty-third round 1, syntax side (design part 02 Revision
//! 931): a `point` legend entry takes a tile kind before `point`, as a
//! spawn entry does before `spawn`, `'p': floor point Start`; the kind
//! stays optional in the grammar, and the checker refuses an entry
//! without one (D-LEGEND-NO-TILE).

fn errors(src: &str) -> Vec<String> {
    ldh_syntax::check("t.ldh", src)
        .errors()
        .iter()
        .map(|d| format!("{}:{}: {}", d.primary.line, d.primary.col, d.message))
        .collect()
}

fn map(legend: &str) -> String {
    format!("map m cell 8 ram legend {{ {legend} }} \"\"\"\np\n\"\"\"\n")
}

#[test]
fn a_point_entry_parses_with_and_without_its_tile_kind() {
    for legend in [
        "'p': floor point Start",
        "'p': point Start",
        "'.': floor, 'p': floor point Start, '@': floor spawn Hero",
    ] {
        let src = map(legend);
        assert_eq!(errors(&src), Vec::<String>::new(), "{src}");
    }
}

#[test]
fn a_point_entry_still_needs_its_name() {
    let src = map("'p': floor point");
    assert!(!errors(&src).is_empty(), "{src}");
}
