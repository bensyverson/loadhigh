//! The camera streamer on the S4 corpus's scroller (examples/scroller/scroller.ldh,
//! through its byte copy in fixtures/parse/s4): held right, the hero runs
//! level 1 to its end and back with every column, spawn and despawn the
//! streamer makes fitting the write budget, no tear. The scroller's own
//! hero dies at the first walker it meets when no one jumps (its tests'
//! `hold right` runs; leaf 2fr9u5's report), so here its hazards are solid
//! and its walkers harmless: what is tested is the streamer, not the run.

use ldh_interp::Interp;
use ldh_ir::Button;

use crate::support::{check, fixtures, parse_clean};

/// The scroller with water and spikes solid and a walker's touch harmless.
fn safe_scroller() -> String {
    let src = std::fs::read_to_string(fixtures().join("parse/s4/scroller.ldh")).unwrap();
    let safe = src
        .replace(
            "tileprops level_tiles { solid: [wall], oneway: [ledge], hazard: [spike, water1],",
            "tileprops level_tiles { solid: [wall, spike, water1], oneway: [ledge], hazard: [door],",
        )
        .replace("      killed = true\n", "      vel.y = vel.y\n");
    assert!(
        safe.contains("solid: [wall, spike, water1]") && !safe.contains("      killed = true\n")
    );
    safe
}

/// Each tick's camera x and the x of every walker, in whole pixels.
fn run(ticks: u32, turn: u32) -> Vec<(i64, Vec<i64>)> {
    let files = parse_clean("scroller.ldh", &safe_scroller());
    let checked = check(&files);
    let mut interp = Interp::new(&checked).unwrap_or_else(|e| panic!("{e:?}"));
    let mut out = Vec::new();
    for t in 0..ticks {
        let held = if t < turn {
            Button::Right
        } else {
            Button::Left
        };
        interp
            .tick(&[held])
            .unwrap_or_else(|e| panic!("tick {t}: {e}"));
        let r = interp.record();
        let walkers = r
            .actors
            .iter()
            .filter(|a| a.kind == "Walker")
            .map(|a| a.fields["pos.x"] >> 8)
            .collect();
        out.push((r.camera.x >> 8, walkers));
    }
    out
}

#[test]
fn level_one_streams_right_to_its_end_and_back_without_a_tear() {
    // Held right the camera reaches the level's end, 128 × 8 − 160 = 864,
    // by tick 645, short of the door; held left it comes back to 0.
    let r = run(1350, 645);
    let cams: Vec<i64> = r.iter().map(|(c, _)| *c).collect();
    assert_eq!(cams[644], 864, "{:?}", &cams[600..645]);
    assert_eq!(cams.last(), Some(&0));
    // The walker of column 12 (x 96) is despawned once the camera is past
    // it, and made at its cell again on the way back.
    let near = |w: &Vec<i64>| w.iter().any(|&x| x <= 160);
    assert!(near(&r[0].1));
    assert!(!near(&r[644].1), "{:?}", r[644].1);
    assert!(r[645..].iter().any(|(_, w)| w.contains(&96)));
}
