//! Leaf wahleh: spawn points on the ROM (05 ▸ Spawn points in maps,
//! Revisions 565 and 568). In a map larger than the screen each legend
//! spawn is a point, armed, live or spent: it spawns when its cell enters
//! the activation band as the camera moves (those in the band at camera 0
//! at the scene's start, live at once), its actor is despawned once
//! wholly 4 tiles past a scrolled edge and the point armed again, a
//! `kill` spends it, and a full pool makes nothing and leaves it armed.
//! Each program is compared with the interpreter (crates/ldh-interp/src/
//! stream.rs) by trace, every tick; two built ROMs cover the cases, to
//! keep the warm suite cheap.

use crate::rv114_probes::{must_agree, ticks};

/// A 64 × 18 ROM map (ringed) scrolled right at 4 px a tick to 300 and
/// back, then again after column 2's walker kills itself. Row 0 holds `W`
/// points at columns 2, 21, 22 and 40, row 1 one at column 22, for a pool
/// of 3: the start makes columns 2 and 21; at camera 4 columns 22 enter
/// together, in legend order, and row 1's finds the pool full and stays
/// armed until its cell leaves the band and enters again. Column 2's
/// actor is despawned behind the left edge on the way right and made
/// again on the way back, then spent by its `kill`, so the second trip
/// back leaves it gone. The `R` points (columns 30 and 50) are a
/// `recycle` pool of 2, which they cannot fill; each walks left 3 pixels a
/// tick, so the despawn reads the actor's position, past 0 too, the camera
/// held at 0 for the last 80 ticks.
pub(crate) const WIDE: &str = "game Spawns { target: dmg, edition: 1 }
tiles ts (empty)
var cull: bool = false
var t: u16 = 0
actor W 8x8 {
  wait until cull && pos.x == 16
  kill
}
pool ws: W[3]
actor R 8x8 {
  loop {
    pos.x -= 3
    yield
  }
}
pool rs: R[2] recycle
map wide cell 8 legend { '.': empty, 'w': empty spawn W in ws, 'r': empty spawn R in rs } \"\"\"
@ROWS@
\"\"\"
scene Level {
  map wide
  every frame {
    t += 1
    if t <= 75 {
      camera.x += 4
    } else if t <= 150 {
      camera.x -= 4
    } else if t == 160 {
      cull = true
    } else if t > 170 && t <= 245 {
      camera.x += 4
    } else if t > 245 && t <= 320 {
      camera.x -= 4
    }
  }
  wait 9999
}
start Level
";

pub(crate) fn rows(first: &[&str], cols: usize, n: usize) -> String {
    let mut grid: Vec<String> = first.iter().map(|r| format!("{r:.<cols$}")).collect();
    while grid.len() < n {
        grid.push(".".repeat(cols));
    }
    grid.join("\n")
}

#[test]
fn spawn_points_scrolled_right_and_left_agree() {
    let src = WIDE.replace(
        "@ROWS@",
        &rows(
            &[
                "..w..................ww.......r.........w.........r",
                "......................w",
            ],
            64,
            18,
        ),
    );
    must_agree("spawn-wide", &src, &ticks(400));
}

/// A 20 × 24 map, taller than the screen but within the hardware map, so
/// unringed: the camera runs down 2 px a tick to its end (48) and back,
/// twice. A `W` at row 0 is despawned above the top edge and made again
/// as its cell re-enters the band; two at row 22 enter at the bottom
/// together into one free slot of a pool of 2; `K`, a kind's one actor,
/// falls a pixel a tick from row 5 and is despawned below the bottom
/// edge, its cell staying in the band so it is not made again. The map is
/// chosen from an array at the scene's start, and the scene starts again
/// at tick 131 on a one-screen map, whose legend spawns the start makes
/// with no points shown, then again on the tall one, every point armed
/// anew.
const TALL: &str = "game Spawns { target: dmg, edition: 1 }
tiles ts (empty)
var t: u16 = 0
var level_no: u8 = 0
actor W 8x8 {}
pool ws: W[2]
actor K 8x8 {
  loop {
    pos.y += 1
    yield
  }
}
map tall cell 8 legend { '.': empty, 'w': empty spawn W in ws, 'k': empty spawn K } \"\"\"
@ROWS@
\"\"\"
map flat cell 8 legend { '.': empty, 'w': empty spawn W in ws } \"\"\"
.....w
\"\"\"
let LEVELS: map[2] = [tall, flat]
scene Level {
  map LEVELS[level_no]
  every frame {
    t += 1
    if t <= 24 || (t > 60 && t <= 84) {
      camera.y += 2
    } else if (t > 30 && t <= 54) || (t > 90 && t <= 114) {
      camera.y -= 2
    }
  }
  wait 130
  t = 0
  level_no = 1 - level_no
  goto Level
}
start Level
";

#[test]
#[ignore = "pre-release: about 1 s alone; spawn_points_scrolled_right_and_left_agree keeps spawn points warm"]
fn prerelease_spawn_points_scrolled_down_and_up_agree() {
    let mut first = vec!["..w", "", "", "", "", ".....k"];
    first.extend(std::iter::repeat_n("", 16));
    first.push("w...w");
    let src = TALL.replace("@ROWS@", &rows(&first, 20, 24));
    must_agree("spawn-tall", &src, &ticks(400));
}
