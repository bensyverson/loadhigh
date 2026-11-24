//! A `show` band on the cartridge (04 §7 ▸ The `show` target; 05 Revision
//! 1790; leaf s8iaXZ): the lowering no longer refuses one. It gives the
//! scene's stretches a `show` source of their own, fills a show page with
//! a byte per line and one for the whole band (the idle flag), and refuses
//! the one combination that does not fit, a `show` band by line over lines
//! where both scroll bands are by line.

use ldh_ir::lir::{Axis, Op, Program, SHOW_ALL_SHOWN_AT, Source, Stretch};

use crate::support::lower_text;

const WIPE: &str = "use std.wipes\nvar veil: u8 = 0\n";

fn program(bands: &str, names: &str) -> String {
    format!(
        "game P {{ target: dmg, edition: 1 }}\n{WIPE}let W: u8[8] = [0, 1, 2, 3, 4, 5, 6, 7]\n{bands}scene S {{\n{names}  loop {{ yield }}\n}}\nstart S\n"
    )
}

fn stretches(p: &Program) -> &[Stretch] {
    &p.raster.as_ref().expect("a raster program").scenes[0]
}

fn ops(p: &Program) -> Vec<Op> {
    p.routines
        .iter()
        .flat_map(|r| &r.blocks)
        .flat_map(|b| b.ops.clone())
        .collect()
}

#[test]
fn a_show_band_by_line_is_a_stretch_with_a_show_source_and_a_page() {
    let p = lower_text(
        "p",
        &program(
            "raster curtain show {\n  lines 8..136: wipes.SHUTTER[line >> 3] >= veil\n}\n",
            "  raster curtain\n",
        ),
    )
    .unwrap();
    let st = stretches(&p);
    assert_eq!(
        st.iter()
            .map(|s| (s.first, s.end, s.show))
            .collect::<Vec<_>>(),
        [
            (0, 8, Source::Camera),
            (8, 136, Source::Lines),
            (136, 144, Source::Camera)
        ]
    );
    assert!(
        st.iter()
            .all(|s| s.x == Source::Camera && s.y == Source::Camera)
    );
    assert_eq!(p.raster.as_ref().unwrap().axes, [false, false, true]);
    assert!(
        p.memory.symbols.iter().any(|s| s.name == "wRasterS"),
        "a page pair for the show band"
    );
}

#[test]
fn the_fill_stores_a_byte_a_line_and_notes_whether_every_line_is_shown() {
    let p = lower_text(
        "p",
        &program(
            "raster curtain show {\n  lines 8..136: wipes.SHUTTER[line >> 3] >= veil\n}\n",
            "  raster curtain\n",
        ),
    )
    .unwrap();
    let stores: Vec<Axis> = ops(&p)
        .into_iter()
        .filter_map(|o| match o {
            Op::BandStore { axis, .. } => Some(axis),
            _ => None,
        })
        .collect();
    assert!(
        stores.contains(&Axis::Show { scene: 0 }),
        "a byte for each line: {stores:?}"
    );
    assert!(
        stores.contains(&Axis::ShowAllShown),
        "and the idle flag: {stores:?}"
    );
    let flag = ops(&p).into_iter().any(|o| {
        matches!(
            o,
            Op::BandStore { axis: Axis::ShowAllShown, line: ldh_ir::lir::Operand::Imm { value, .. }, .. }
                if value == i64::from(SHOW_ALL_SHOWN_AT)
        )
    });
    assert!(flag, "the flag is the page's byte at {SHOW_ALL_SHOWN_AT}");
}

#[test]
fn a_fixed_show_band_is_one_value_a_stretch() {
    let p = lower_text(
        "p",
        &program(
            "raster bar show {\n  lines 16..40: false\n  lines 56..60: veil == 0\n}\n",
            "  raster bar\n",
        ),
    )
    .unwrap();
    let shows: Vec<(u8, u8, Source)> = stretches(&p)
        .iter()
        .map(|s| (s.first, s.end, s.show))
        .collect();
    assert!(shows.contains(&(16, 40, Source::Fixed)), "{shows:?}");
    assert!(shows.contains(&(56, 60, Source::Fixed)), "{shows:?}");
}

#[test]
fn a_top_huds_objects_line_is_a_cut_of_a_scene_with_a_show_band() {
    let p = lower_text(
        "p",
        &program(
            "raster curtain show {\n  lines 0..144: wipes.SHUTTER[line >> 3] >= veil\n}\n",
            "  hud top 2\n  raster curtain\n",
        ),
    )
    .unwrap();
    let firsts: Vec<u8> = stretches(&p).iter().map(|s| s.first).collect();
    assert_eq!(
        firsts,
        [0, 16],
        "objects come on at line 16, a cut of the band"
    );
}

#[test]
fn show_beside_one_scroll_band_by_line_lowers() {
    for target in ["scroll.x", "scroll.y"] {
        let src = program(
            &format!(
                "raster curtain show {{\n  lines 8..136: wipes.SHUTTER[line >> 3] >= veil\n}}\nraster w {target} {{\n  lines 8..136: W[line & 7]\n}}\n"
            ),
            "  raster curtain\n  raster w\n",
        );
        let p = lower_text("p", &src).unwrap_or_else(|e| panic!("{target}: {e:?}"));
        assert!(stretches(&p).iter().any(|s| s.by_line()), "{target}");
    }
}

#[test]
fn show_beside_both_scroll_bands_by_line_is_refused_by_name() {
    let src = program(
        "raster curtain show {\n  lines 8..136: wipes.SHUTTER[line >> 3] >= veil\n}\nraster a scroll.x {\n  lines 8..136: W[line & 7]\n}\nraster b scroll.y {\n  lines 8..136: W[(line + 1) & 7]\n}\n",
        "  raster curtain\n  raster a\n  raster b\n",
    );
    let e = lower_text("p", &src).unwrap_err();
    let text = format!("{e:?}");
    assert!(
        text.contains("show") && text.contains("scroll.x") && text.contains("scroll.y"),
        "{text}"
    );
}

#[test]
fn show_beside_both_scroll_bands_over_different_lines_lowers() {
    // The three are never by line on one stretch.
    let src = program(
        "raster curtain show {\n  lines 8..72: wipes.SHUTTER[line >> 3] >= veil\n}\nraster a scroll.x {\n  lines 72..136: W[line & 7]\n}\nraster b scroll.y {\n  lines 72..136: W[(line + 1) & 7]\n}\n",
        "  raster curtain\n  raster a\n  raster b\n",
    );
    lower_text("p", &src).expect("lowers");
}
