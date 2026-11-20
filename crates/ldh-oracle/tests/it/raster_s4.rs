//! Leaf 7IKhyR: spike S4's game 9 (spikes/s4/raster.ldh), built to a ROM
//! and compared with the interpreter tick by tick, in its title scene (the
//! water band, `WAVE` from std.bands' `sin`) and, past Start, its race (the
//! road band, `segment_curve`'s walk of the `track` table, three rival
//! kinds each drawn by a `for (i, r)` walk of the `rivals` pool). Frozen
//! with the art left out, as the other corpus programs are: the lowering
//! takes no art here.
//!
//! RED PROBE: the ROM refuses `segment_curve`'s `for s in track` (a `for`
//! over a table), the status bar's `{mins}` (a `u32` hole), `{secs:02}`
//! and `{car_speed:.1}` (a template format other than a width); each is
//! its own leaf's feature, not this one's.

use crate::rv114_probes::must_agree;
use crate::support::mutate;

fn source() -> String {
    std::fs::read_to_string(crate::support::repo().join("spikes/s4/raster.ldh")).unwrap()
}

/// 90 ticks, Start at tick 20 (into the race) and Up held from tick 30.
fn input() -> String {
    r#"{"ticks": 90, "keys": [[20, ["start"]], [21, []], [30, ["up"]]], "pokes": []}"#.to_owned()
}

#[test]
#[ignore = "red probe: the ROM has no `for` over a table, `u32` text holes or `{v:02}` / `{v:.1}` formats (see the module doc)"]
fn raster_agrees_with_the_interpreter_on_the_rom() {
    must_agree("raster-s4", &source(), &input());
}

/// raster.ldh with the three unbuilt forms written out by hand: the track
/// walk unrolled, the status bar's `u32` terms cast to `u16` and its
/// formats dropped. What is left is this leaf's: `sin` in std.bands' two
/// tables, the road band, and the three kinds' `for (i, r) in rivals`.
fn without_the_unbuilt_forms() -> String {
    let s = mutate(
        &source(),
        "  for s in track {\n    acc += s.length\n    if d < (acc as px) { return s.curve }\n  }\n",
        "  acc += track[0].length\n  if d < (acc as px) { return track[0].curve }\n  acc += track[1].length\n  if d < (acc as px) { return track[1].curve }\n  acc += track[2].length\n  if d < (acc as px) { return track[2].curve }\n  acc += track[3].length\n  if d < (acc as px) { return track[3].curve }\n",
    );
    let s = mutate(
        &s,
        "let hund = (frames * 100 / 60) % 100",
        "let hund = ((frames * 100 / 60) % 100) as u16",
    );
    let s = mutate(
        &s,
        "let secs = (frames / 60) % 60",
        "let secs = ((frames / 60) % 60) as u16",
    );
    let s = mutate(
        &s,
        "let mins = frames / 3600",
        "let mins = (frames / 3600) as u16",
    );
    mutate(
        &s,
        "{mins}'{secs:02}\\\"{hund:02}  {car_speed:.1}",
        "{mins}'{secs}\\\"{hund}",
    )
}

#[test]
fn raster_without_the_unbuilt_forms_agrees_with_the_interpreter_on_the_rom() {
    must_agree("raster-s4-reduced", &without_the_unbuilt_forms(), &input());
}
