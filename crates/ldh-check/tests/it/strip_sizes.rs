//! D-TILES-STRIP-SIZE (08; 09 ▸ Tileset): a `tiles` strip whose size does
//! not fit its maps' cell size. The strip's size is its file's, which only
//! a host reads, so the rule is `ldh_check::strip_size_faults` over the
//! checked program and each strip's size; `ldh_check::check` reads no
//! asset (leaf nAfYnz).

use ldh_ir::lir::StripSize;

fn strip(name: &str, width: u32, height: u32) -> StripSize {
    StripSize {
        name: name.to_owned(),
        file: format!("assets/tiles/{name}.png"),
        width,
        height,
    }
}

fn faults(src: &str, strips: &[StripSize]) -> Vec<ldh_diag::Diagnostic> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    let checked = ldh_check::check(&parses);
    let errors: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect();
    assert!(errors.is_empty(), "the program checks: {errors:?}");
    ldh_check::strip_size_faults(&checked, strips)
}

/// A `cell` map of tileset `world` (line 1), a second tileset `cave` with
/// a map of its own (line 4), and a scene.
fn game(cell: u8, cave_cell: u8) -> String {
    format!(
        "tiles world (grass, wall)\n\
         map field cell {cell} tiles world legend {{ '.': grass }} \"\"\"\n..\n\"\"\"\n\
         tiles cave (rock, mud)\n\
         map deep cell {cave_cell} tiles cave legend {{ '.': rock }} \"\"\"\n..\n\"\"\"\n\
         scene S {{\n  loop {{ yield }}\n}}\nstart S\n"
    )
}

#[test]
fn a_strip_not_whole_cells_is_08s_example() {
    let d = faults(&game(16, 8), &[strip("world", 56, 8)]);
    assert_eq!(d.len(), 1, "{d:?}");
    assert_eq!(d[0].code.name(), "D-TILES-STRIP-SIZE");
    assert_eq!(
        d[0].message,
        "tiles world: assets/tiles/world.png is 56x8; its maps are cell 16, so its kinds are 16x16 and both sides are whole kinds, multiples of 16"
    );
    assert_eq!(
        d[0].remedy.as_deref(),
        Some("draw assets/tiles/world.png as 64x16, in whole 16x16 kinds side by side")
    );
    // At the `tiles` declaration.
    assert_eq!((d[0].primary.line, d[0].primary.col), (1, 1));
}

#[test]
fn either_side_alone_not_a_whole_number_of_cells_is_refused() {
    let wide = faults(&game(16, 8), &[strip("world", 48, 24)]);
    assert_eq!(wide.len(), 1, "{wide:?}");
    assert!(wide[0].message.contains("is 48x24"), "{}", wide[0].message);
    assert!(
        wide[0].remedy.as_deref().unwrap().contains("48x32"),
        "{:?}",
        wide[0].remedy
    );
    let tall = faults(&game(16, 8), &[strip("world", 64, 8)]);
    assert_eq!(tall.len(), 1, "{tall:?}");
}

#[test]
fn a_strip_of_whole_cells_is_clean() {
    // One row of three kinds, and two rows of two.
    assert!(faults(&game(16, 8), &[strip("world", 48, 16)]).is_empty());
    assert!(faults(&game(16, 8), &[strip("world", 32, 32)]).is_empty());
    // A cell 8 map fits any strip of whole tiles.
    assert!(faults(&game(8, 8), &[strip("world", 56, 8)]).is_empty());
}

#[test]
fn an_empty_strip_is_refused() {
    assert_eq!(faults(&game(8, 8), &[strip("world", 0, 8)]).len(), 1);
}

#[test]
fn each_tileset_is_judged_by_its_own_maps_cell() {
    // `world` is cell 16 and fits; `cave` is cell 16 and does not.
    let d = faults(
        &game(16, 16),
        &[strip("world", 32, 16), strip("cave", 24, 8)],
    );
    assert_eq!(d.len(), 1, "{d:?}");
    assert!(d[0].message.starts_with("tiles cave: "), "{}", d[0].message);
    assert_eq!(d[0].primary.line, 5);
}

#[test]
fn a_strip_nobody_read_a_size_of_is_left_alone() {
    assert!(faults(&game(16, 16), &[]).is_empty());
}

#[test]
fn a_tileset_no_map_draws_has_no_cell_to_fit() {
    let src = "tiles loose (a, b)\nscene S {\n  loop { yield }\n}\nstart S\n";
    assert!(faults(src, &[strip("loose", 56, 8)]).is_empty());
}

/// A PNG header can claim any width: rounding it up to whole cells must
/// not overflow (review rv271 F2). A size with no multiple of the cell
/// above it gets the one below as its remedy.
#[test]
fn a_header_width_near_u32_max_gives_a_remedy_not_a_panic() {
    for (w, h) in [(u32::MAX, u32::MAX), (0xFFFF_FFF9, 16), (16, 0xFFFF_FFF9)] {
        let d = faults(&game(16, 8), &[strip("world", w, h)]);
        assert_eq!(d.len(), 1, "{w}x{h}: {d:?}");
        assert!(
            d[0].message.contains(&format!("is {w}x{h}")),
            "{}",
            d[0].message
        );
        let fix = d[0].remedy.clone().expect("a remedy");
        // Both sides of the remedy are whole 16-pixel kinds, 16 or more.
        let size = fix
            .split_whitespace()
            .find(|t| t.contains('x') && t.chars().next().unwrap().is_ascii_digit())
            .unwrap_or_else(|| panic!("no size in {fix:?}"));
        let (fw, fh) = size.trim_end_matches(',').split_once('x').unwrap();
        let (fw, fh): (u32, u32) = (fw.parse().unwrap(), fh.parse().unwrap());
        assert!(
            fw >= 16 && fw % 16 == 0 && fh >= 16 && fh % 16 == 0,
            "{fix}"
        );
    }
}
