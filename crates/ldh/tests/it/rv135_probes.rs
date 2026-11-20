//! Review rv135's probes of `ldh measure`'s display-off ticks (ad2f22ec,
//! question 640 (a)): ldh-gbcli measure/report.rs ▸ classes.

use ldh_gbcli::measure::{TickCost, report};

const FRAME_M: u64 = 17_556;

fn t(tick: u32, scene: u8, next: u8, off: bool, m: u64) -> TickCost {
    TickCost {
        tick,
        scene: Some(scene),
        next: Some(next),
        scene_started: scene != next,
        display_off: Some(off),
        cut_wait: 0,
        m,
    }
}

/// S1: a tick that ran with the display off and made a seamless change
/// (the next tick has the display on) was classed `Gated` by the seamless
/// arm, though 640 (a) exempts every display-off tick; since leaf DAUc4P
/// the seamless arm needs the change's own tick to run with the display
/// on. Unreachable on a built ROM today (ldh-lower refuses `goto …
/// seamless`), so tested on the report alone.
#[test]
fn rv135_a_display_off_tick_making_a_seamless_change_is_exempt() {
    let costs = [t(0, 0, 1, true, 20_000), t(1, 1, 1, false, 3_000)];
    let r = report(&costs, &["A".to_owned(), "B".to_owned()], FRAME_M);
    let a = &r.scenes[0];
    assert_eq!(a.ticks, 0, "{r:?}");
    assert_eq!(a.overran, 0, "{r:?}");
}

/// A cut change from power-on's display-off first tick: listed as the
/// change, never gated (green: the classes agree).
#[test]
fn rv135_a_cut_from_the_first_tick_is_exempt() {
    let costs = [
        t(0, 0, 1, true, 20_000),
        t(1, 1, 1, true, 21_000),
        t(2, 1, 1, false, 3_000),
    ];
    let r = report(&costs, &["A".to_owned(), "B".to_owned()], FRAME_M);
    assert_eq!(r.scenes[0].ticks, 0, "{r:?}");
    assert_eq!(r.scenes[0].changes.len(), 1, "{r:?}");
    assert_eq!(r.scenes[1].ticks, 1, "{r:?}");
    assert_eq!(r.scenes[1].display_off.len(), 1, "{r:?}");
    assert!(r.overruns().is_empty(), "{r:?}");
}
