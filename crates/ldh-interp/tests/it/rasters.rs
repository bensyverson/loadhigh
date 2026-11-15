//! Raster bands (04 §7 ▸ Raster bands): a scene shows a band by naming
//! it, and each tick's phase 6 fills every shown band's lines, `line`
//! being the scanline, as the ROM's band fill does (06 ▸ Band fill). The
//! interpreter has no framebuffer yet (leaf 58DLpY), so what a band moves
//! is read through [`Interp::bands`], each screen line's `scroll.x`,
//! `scroll.y` and `show` (None: the scene's own, the camera's); a band's
//! debug fault stops the run at its tick.

use ldh_interp::{Bands, DebugCheck, Interp, RunError};

use crate::support::{check, input, parse_clean, run};

const HEAD: &str = "game T { target: dmg, edition: 1 }\n";
const ROAD: &str = "let ROAD: u8[4] = [1, 2, 3, 4]\nvar t: u8 = 0\n\
fn wob(l: u8) -> u8 {\n  return ROAD[l & 3] * 10\n}\n\
raster road scroll.x {\n  lines 0..16: ROAD[line & 3] +% t\n  lines 100..104: wob(line)\n}\n\
raster lift scroll.y {\n  lines 20..22: t\n}\n\
raster hide show {\n  lines 136..144: false\n}\n";

/// The bands after each of `ticks` ticks of `src`.
fn bands_after(src: &str, ticks: u32) -> Vec<Bands> {
    let files = parse_clean("t.ldh", &format!("{HEAD}{src}"));
    let checked = check(&files);
    let mut interp = Interp::new(&checked).unwrap_or_else(|e| panic!("{e:?}"));
    (0..ticks)
        .map(|_| {
            interp.tick(&[]).unwrap_or_else(|e| panic!("{e:?}"));
            interp.bands().clone()
        })
        .collect()
}

const SHOWS_ALL: &str = "scene S {\n  raster road\n  raster lift\n  raster hide\n  \
loop {\n    t = t + 1\n    yield\n  }\n}\nstart S\n";

/// Each shown band gives its lines their value, read at the end of the
/// tick (`t` is 1 after tick 0); a line no band names keeps the scene's
/// own scroll, None.
#[test]
fn a_shown_band_moves_its_lines_and_leaves_the_others() {
    let b = &bands_after(&format!("{ROAD}{SHOWS_ALL}"), 1)[0];
    assert_eq!(b.scroll_x.len(), 144);
    for l in 0..16 {
        assert_eq!(b.scroll_x[l], Some([1, 2, 3, 4][l & 3] + 1), "line {l}");
    }
    assert_eq!(b.scroll_x[16..100], [None; 84]);
    assert_eq!(
        b.scroll_x[100..104],
        [Some(10), Some(20), Some(30), Some(40)]
    );
    assert_eq!(b.scroll_y[20..22], [Some(1), Some(1)]);
    assert_eq!(b.scroll_y[19], None);
    assert_eq!(b.show[136..144], [Some(false); 8]);
    assert_eq!(b.show[135], None);
}

/// A band reads the program's state as it is at each tick's phase 6, so
/// what it gives follows the state.
#[test]
fn a_band_follows_the_state_it_reads_tick_by_tick() {
    let all = bands_after(&format!("{ROAD}{SHOWS_ALL}"), 3);
    let at = |b: &Bands| (b.scroll_x[0], b.scroll_y[20]);
    assert_eq!(
        all.iter().map(at).collect::<Vec<_>>(),
        [(Some(2), Some(1)), (Some(3), Some(2)), (Some(4), Some(3))]
    );
}

/// A band no scene shows moves nothing, and a scene with no `raster`
/// setting has no bands, after a `goto` from one that had them too.
#[test]
fn only_the_current_scenes_bands_move_lines() {
    let src = format!(
        "{ROAD}scene A {{\n  raster road\n  yield\n  goto B\n}}\n\
scene B {{\n  loop {{ yield }}\n}}\nstart A\n"
    );
    let all = bands_after(&src, 4);
    assert_eq!(all[0].scroll_x[0], Some(1));
    let last = &all[3];
    assert!(
        last.scroll_x
            .iter()
            .chain(&last.scroll_y)
            .all(Option::is_none)
            && last.show.iter().all(Option::is_none),
        "{last:?}"
    );
}

/// A band's value is evaluated as any expression is, so its debug checks
/// hold: an overflow on one of its lines stops the run at that tick.
#[test]
fn a_bands_debug_fault_stops_the_run_at_its_tick() {
    let src = format!(
        "{HEAD}var t: u8 = 0\nfn far(l: u8) -> u8 {{\n  return l + t\n}}\n\
raster road scroll.x {{\n  lines 0..8: far(line)\n}}\n\
scene S {{\n  raster road\n  loop {{\n    t = t + 125\n    yield\n  }}\n}}\nstart S\n"
    );
    let files = parse_clean("t.ldh", &src);
    match run(&files, &input(3, &[])) {
        Err(RunError::Debug {
            check: DebugCheck::Overflow { .. },
            tick: 1,
            ..
        }) => {}
        other => panic!("{other:?}"),
    }
}
