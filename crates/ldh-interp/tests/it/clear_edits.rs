//! `clear_edits(m)` (question 730 (b), applied provisionally, Ben leaning
//! (b), not yet ruled): an `edits` map's log, which outlives its scene, is
//! emptied, and each cell it held reads its map data again; where the
//! scene shows the map, each such cell the ring holds is queued as a
//! `settile` of its data's kind would be, and a cell off the ring is drawn
//! from the data when its line comes in. A map with no `edits N` log has
//! nothing to clear: D-MAP-NEEDS-STORAGE's kind, which the checker does
//! not build, so the run stops as for a `settile` on a map with neither.

use ldh_interp::{RunError, TestOutcome};

use crate::stream_view::{HEAD, error_of, frames_match, map_decl, pattern};
use crate::waits::outcomes;

/// A 64 × 17 map of the pattern as `map wide … STORAGE`, then `rest`.
fn wide(storage: &str, rest: &str) -> String {
    format!(
        "{HEAD}{}{rest}",
        map_decl("wide", storage, &pattern(64, 17))
    )
}

/// The kind word that turns cell (`c`, `r`) of the pattern over.
fn flipped(c: usize, r: usize) -> &'static str {
    if pattern(64, 17)[r][c] {
        "empty"
    } else {
        "wall"
    }
}

#[test]
fn a_cleared_log_reads_the_maps_data_again_and_has_its_room_back() {
    // `outcomes` gives the game its header.
    let rest = format!(
        "var k: u8 = 0
scene Level {{
  map wide
  settile(wide, 3, 1, ts.{a})
  settile(wide, 40, 2, ts.{b})
  clear_edits(wide)
  if tile_at(wide, 3, 1) == ts.{a} {{ k += 1 }}
  if tile_at(wide, 40, 2) == ts.{b} {{ k += 2 }}
  settile(wide, 5, 1, ts.wall)
  settile(wide, 6, 1, ts.wall)
  wait 99
}}
start Level
test T \"cleared\" in Level {{
  tick 1
  expect k == 0
}}
",
        a = flipped(3, 1),
        b = flipped(40, 2)
    );
    let map = map_decl("wide", "edits 2", &pattern(64, 17));
    let src = format!("tiles ts (empty, wall)\n{map}{rest}");
    for (name, outcome) in outcomes(&src) {
        assert_eq!(outcome, TestOutcome::Passed, "test {name}");
    }
}

#[test]
fn clearing_the_shown_maps_log_redraws_its_cells_on_and_off_the_ring() {
    // Cell (3, 1) is on the screen and (40, 2) off the ring when the log
    // is cleared in tick 3; the screen shows the data from then on, (40,
    // 2) once the camera brings its column in.
    let src = wide(
        "edits 4",
        &format!(
            "var t: u16 = 0
scene Level {{
  map wide
  settile(wide, 3, 1, ts.{a})
  settile(wide, 40, 2, ts.{b})
  wait 3
  clear_edits(wide)
  every frame {{
    t += 1
    if t <= 60 {{ camera.x += 4 }} else {{ camera.x -= 4 }}
  }}
  wait 999
}}
start Level
",
            a = flipped(3, 1),
            b = flipped(40, 2)
        ),
    );
    let mut edited = pattern(64, 17);
    edited[1][3] = !edited[1][3];
    let g = pattern(64, 17);
    frames_match(&src, 130, 17, &|t| {
        Some(if t < 3 { edited.clone() } else { g.clone() })
    });
}

#[test]
fn a_log_cleared_in_another_scene_gives_the_next_start_the_maps_data() {
    // The scroller's new game: GameOver, which shows no map, clears the
    // level's log before going back to Play.
    let src = wide(
        "edits 4",
        &format!(
            "var n: u8 = 0
scene Level {{
  map wide
  n += 1
  if n == 1 {{
    settile(wide, 3, 1, ts.{a})
    wait 2
    goto Over
  }}
  wait 999
}}
scene Over {{
  clear_edits(wide)
  wait 2
  goto Level
}}
start Level
",
            a = flipped(3, 1)
        ),
    );
    let mut edited = pattern(64, 17);
    edited[1][3] = !edited[1][3];
    let g = pattern(64, 17);
    // Level until tick 2, Over (no map drawn over the old one) until 5,
    // Level again from tick 6.
    frames_match(&src, 10, 17, &|t| match t {
        0..=1 => Some(edited.clone()),
        6.. => Some(g.clone()),
        _ => None,
    });
}

#[test]
fn clear_edits_on_a_map_with_no_log_stops() {
    for storage in ["", "ram"] {
        let src = format!(
            "{HEAD}{}scene Level {{\n  map small\n  wait 1\n  clear_edits(small)\n  wait 9\n}}\nstart Level\n",
            map_decl("small", storage, &pattern(20, 17))
        );
        match error_of(&src, 3) {
            Some(RunError::Unsupported(u)) if u.what.contains("clear_edits") => {}
            e => panic!("{storage:?}: expected the run to stop at clear_edits, got {e:?}"),
        }
    }
}
