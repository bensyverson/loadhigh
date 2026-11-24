//! Review rv251's probes of 86ecfa00 (StreamDirect: a display-off tick's
//! due lines written straight to the hardware map). Each shape is compared
//! with the interpreter by trace and by the hardware tile map cell by cell;
//! each needs gbcli and fails without it.

use crate::support::gbcli;

fn need_gbcli() {
    assert!(gbcli().is_some(), "rv251 probes need gbcli (set LDH_GBCLI)");
}

/// A first-tick jump to the far corner of a 50 × 50 `cell 8` map: the
/// ring starts at cell 18, so every gained column wraps the hardware map's
/// last row to its first ($9BFF to $9800) mid-line, and every gained row
/// wraps column 31 to 0.
const CORNER50: &str = "var t: u16 = 0
scene Level {
  map big
  camera = (240, 256)
  every frame {
    t += 1
    if t <= 12 {
      camera.x -= 5
      camera.y -= 3
    }
  }
  wait 9999
}
start Level
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv251_a_cell_8_corner_jump_that_wraps_mid_line_agrees() {
    need_gbcli();
    let src = crate::streamer::program(50, 50, "", CORNER50);
    crate::streamer::streams_as_the_interpreter("rv251-c50", &src, 16, &[1, 2, 3, 8, 15]);
}

/// A map narrower than the ring (20 columns) and taller (64 rows): its
/// rows are whole, not ringed across, and a first-tick jump down gains
/// 32 of them, each 20 cells from column 0.
const TALL: &str = "var t: u16 = 0
scene Level {
  map big
  camera = (0, 360)
  every frame {
    t += 1
    if t <= 12 { camera.y -= 4 }
  }
  wait 9999
}
start Level
";

#[test]
fn rv251_a_narrow_tall_map_jumped_in_its_first_tick_agrees() {
    need_gbcli();
    let src = crate::streamer::program(20, 64, "", TALL);
    crate::streamer::streams_as_the_interpreter("rv251-tall", &src, 16, &[1, 2, 3, 8, 15]);
}

/// An `edits` map: in its start body (the display-off tick) cells are set
/// in the columns the jump gains and in the picture's, before and after the
/// camera's write, so the tick's queued `settile` records land before the
/// streamer's direct writes of the same cells.
const EDITS_JUMP: &str = "var t: u16 = 0
scene Level {
  map big
  settile(big, 50, 3, ts.d)
  settile(big, 40, 0, ts.c)
  camera = (256, 0)
  settile(big, 60, 17, ts.a)
  settile(big, 33, 5, ts.b)
  every frame {
    t += 1
    if t == 3 { settile(big, 45, 4, ts.b) }
    if t > 4 && t <= 20 { camera.x -= 4 }
  }
  wait 9999
}
start Level
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv251_settiles_in_a_display_off_tick_with_a_jump_agree() {
    need_gbcli();
    let src = crate::streamer::program(64, 18, "edits 8", EDITS_JUMP);
    crate::streamer::streams_as_the_interpreter("rv251-edits", &src, 24, &[1, 2, 3, 4, 10, 23]);
}

/// A cut whose body sets cells and moves the camera far over an `edits`
/// map on both axes: CutBetween's first StreamStep lands the armed
/// tick's due lines, the body's `settile`s are queued, then its second
/// StreamStep flushes them and writes the lines the move gains.
const CUT_EDITS: &str = r#"var n: u8 = 0
actor Hero 8x8 {
  wait 3
  camera.x = 40
  cut fade 2 {
    settile(big, 50, 40, ts.a)
    settile(big, 10, 50, ts.b)
    camera = (300, 280)
    settile(big, 52, 45, ts.c)
  }
  n = 1
  wait 9999
}
scene Level {
  map big
  spawn Hero()
  wait 9999
}
start Level
"#;

#[test]
#[ignore = "red probe: leaf OcJKf2"]
fn rv251_a_cut_body_that_sets_cells_and_jumps_agrees() {
    need_gbcli();
    let src = crate::streamer::program(64, 64, "edits 8", CUT_EDITS);
    crate::streamer::streams_as_the_interpreter("rv251-cut", &src, 24, &[3, 4, 5, 6, 8, 12, 23]);
}

/// A `cell 16` 25 × 25 map's corner in the first tick: the ring starts at
/// cell 9 (hardware line 18), and a whole-ring line wraps both axes.
const CORNER25: &str = "var t: u16 = 0
scene Level {
  map big
  camera = (240, 256)
  every frame {
    t += 1
    if t <= 12 {
      camera.x -= 3
      camera.y -= 5
    }
  }
  wait 9999
}
start Level
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv251_a_cell_16_odd_ring_start_corner_agrees() {
    need_gbcli();
    let src = crate::streamer_cell16::program(25, 25, CORNER25);
    crate::streamer_cell16::streams_as_the_interpreter("rv251-c25", &src, 16, &[1, 2, 3, 8, 15]);
}

/// A `cell 16` map 10 cells wide (narrower than the ring's 16) and 40
/// tall, jumped down in its first tick.
const TALL16: &str = "var t: u16 = 0
scene Level {
  map big
  camera = (0, 500)
  every frame {
    t += 1
    if t <= 12 { camera.y -= 7 }
  }
  wait 9999
}
start Level
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv251_a_narrow_cell_16_map_jumped_in_its_first_tick_agrees() {
    need_gbcli();
    let src = crate::streamer_cell16::program(10, 40, TALL16);
    crate::streamer_cell16::streams_as_the_interpreter("rv251-tall16", &src, 16, &[1, 2, 3, 8, 15]);
}

/// CUT_EDITS without the `edits` log or the `settile`s: the body's camera
/// jump alone.
const CUT_JUMP: &str = r#"var n: u8 = 0
actor Hero 8x8 {
  wait 3
  camera.x = 40
  cut {
    camera = (300, 280)
  }
  n = 1
  wait 9999
}
scene Level {
  map big
  spawn Hero()
  wait 9999
}
start Level
"#;

#[test]
#[ignore = "red probe: leaf OcJKf2"]
fn rv251_a_cut_body_that_jumps_the_whole_ring_agrees() {
    need_gbcli();
    let src = crate::streamer::program(64, 64, "", CUT_JUMP);
    crate::streamer::streams_as_the_interpreter("rv251-cutjump", &src, 24, &[6, 8, 12, 23]);
}

/// CUT_JUMP's shape with a jump the boundary's frames (120; 10 before leaf ld7Mtd) hold: eight
/// gained columns. After 5 ticks the ROM's map was read past the body,
/// which the interpreter runs in its sixth tick: the reader's, not the
/// ROM's (streamer.rs ▸ hardware_maps; leaf 8zxx6Z).
const CUT_SMALL: &str = r#"var n: u8 = 0
actor Hero 8x8 {
  wait 3
  camera.x = 40
  cut {
    camera = (104, 0)
  }
  n = 1
  wait 9999
}
scene Level {
  map big
  spawn Hero()
  wait 9999
}
start Level
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv251_a_cut_body_that_jumps_eight_columns_agrees() {
    need_gbcli();
    let src = crate::streamer::program(64, 64, "", CUT_SMALL);
    crate::streamer::streams_as_the_interpreter(
        "rv251-cutsmall",
        &src,
        24,
        &[3, 4, 5, 6, 8, 12, 23],
    );
}
