//! Review rv149's probes of the camera streamer on the ROM (ff7eba1d) and
//! the register-shadow block and Timer audio tick (6917f2c7). Each runs a
//! program on both executors through streamer.rs's comparison: by trace,
//! and by the hardware tile map's bytes at chosen ticks.

use crate::streamer::{every, program, streams_as_the_interpreter};

/// A map one line past the hardware map on both axes (33 × 33): the
/// ring's last start is 1, so every move past column or row 13's camera
/// tile is held at it, and a line gained at the far edge is line 32,
/// which lands on ring slot 0. Diagonal at 1 and 2 px a tick to the end,
/// then back at 7 and 5: the clamp at the map's far edge and the wrap of
/// line 32 to slot 0, on both axes at once, at the smallest ringed size.
const EDGE: &str = "var t: u16 = 0
scene Level {
  map big
  every frame {
    t += 1
    if t <= 110 {
      camera.x += 1
      camera.y += 2
    } else if t <= 135 {
      camera.x -= 7
      camera.y -= 5
    }
  }
  wait 9999
}
start Level
";

#[test]
#[ignore = "pre-release: about 1 s alone; the streamer's warm tests stay warm"]
fn prerelease_rv149_a_map_one_past_the_hardware_map_streams_at_its_edges() {
    let src = program(33, 33, "", EDGE);
    let at = every(9, 150, &[1, 2, 104, 105, 106, 111, 112, 113, 136]);
    streams_as_the_interpreter("rv149-edge33", &src, 150, &at);
}

/// A tall `edits` map, whose lines are rows, so StreamLog's swap of a
/// row's column and row runs (every `edits` test in streamer.rs is wide,
/// whose lines are columns), MapEditQueue's row test against the ring,
/// and MapPictureEdits' skip of a logged row past 31 when the scene comes
/// back from Away. Settiles in the ring and past it, scroll down, a
/// settile the ring then holds, scroll up past it, a clear, and back.
/// Kills the mutant that never swaps in StreamLog (`jr z, .along` to
/// `jr .along`: 24 cells differ, from tick 45), which every streamer.rs
/// test survives.
const TALL_EDITS: &str = "var t: u16 = 0
scene Level {
  map big
  every frame {
    t += 1
    if t == 2 {
      settile(big, 3, 2, ts.d)
      settile(big, 4, 40, ts.d)
      settile(big, 19, 63, ts.c)
    }
    if t > 5 && t <= 60 { camera.y += 4 }
    if t == 70 {
      settile(big, 5, 50, ts.a)
      settile(big, 3, 2, ts.b)
      settile(big, 6, 45, ts.b)
    }
    if t > 80 && t <= 135 { camera.y -= 4 }
    if t == 140 { goto Away }
    if t > 150 && t <= 205 { camera.y += 4 }
    if t == 210 { clear_edits(big) }
    if t > 215 && t <= 270 { camera.y -= 4 }
  }
  wait 9999
}
scene Away {
  every frame {
    t += 1
    if t == 143 { settile(big, 7, 20, ts.c) }
    if t == 145 { goto Level }
  }
}
start Level
";

#[test]
#[ignore = "pre-release: about 1.7 s alone; streamer.rs's an_edits_maps_picture_draws_the_logged_cells_the_ring_holds keeps a streamed edits log warm"]
fn prerelease_rv149_a_tall_edits_map_streams_its_logged_rows_as_the_interpreter() {
    let src = program(20, 64, "edits 8", TALL_EDITS);
    let at = every(
        15,
        285,
        &[
            3, 4, 61, 71, 72, 136, 141, 142, 146, 147, 148, 206, 211, 212, 271,
        ],
    );
    streams_as_the_interpreter("rv149-talledits", &src, 285, &at);
}

/// A burst of settiles past B, in a scene that allows tearing, while the
/// camera crawls right: the backlog leaves the streamer no room for some
/// ticks (its lines stay due, the camera far enough behind that none is
/// shown), its room then what the backlog leaves, in a scene that allows
/// tearing. StreamTear's opt-in is not observable here: the mutant that
/// never opts in survives, since the streamer's writes always fit the
/// tick's drain and so never tear (an equivalent mutant today).
const BURST: &str = "var t: u16 = 0
var c: u8 = 0
scene Level allow tear {
  map big
  every frame {
    t += 1
    camera.x += 2
    if t == 10 || t == 40 || t == 70 {
      c = (t / 4) as u8
      repeat 30 {
        settile(big, c, 5, ts.d)
        c += 1
      }
    }
  }
  wait 9999
}
start Level
";

#[test]
#[ignore = "pre-release: about 1.4 s alone; the streamer's warm tests and rv149_two_scenes_with_maps_build stay warm"]
fn prerelease_rv149_a_settile_burst_past_b_starves_the_streamer_as_the_interpreter() {
    let src = program(64, 18, "edits 100", BURST);
    let at: Vec<u32> = (1..110).collect();
    streams_as_the_interpreter("rv149-burst", &src, 110, &at);
}

/// shadows_timer.rs's `a_camera_publishes_its_scroll_through_the_shadow_block`
/// asserts `call ShadowsPublish` in its program's assembly, but that text
/// is in runtime.asm and queue.asm for every program, behind IF DEF
/// (QUEUE), and its program (a camera, no text, map or sprite) has no
/// write queue: SHADOWS is defined and ShadowsPublish assembled, yet
/// nothing calls it, so the ROM never writes SCX or SCY. The test passes
/// whatever the block does; a camera program it would exercise needs a
/// queue.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv149_the_shadow_tests_camera_program_reaches_its_shadow_block() {
    let src = "game Cam { target: dmg, edition: 1 }
var seen: px = 0
scene Room {
  loop {
    camera.x += 3
    seen = camera.x
    yield
  }
}
start Room
";
    let parses = vec![ldh_syntax::check("cam.ldh", src)];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    let asm = ldh_gb::emit(&lir).expect("emits");
    assert!(asm.contains("DEF SHADOWS EQU 1"), "no shadow block");
    assert!(
        asm.contains("DEF QUEUE EQU 1"),
        "a shadow block with no write queue: ShadowsPublish is never called"
    );
}

/// Two scenes each showing a fixed map of 18 rows: ScenePicture's
/// dispatch reaches each scene's picture by `jr z` (ldh-gb maps.rs ▸
/// picture), but the first picture alone is 18 rows × 12 bytes, so the
/// second is out of a `jr`'s reach and rgblink refuses the build. Not
/// the streamer's (since 4b930f30), but a streamed map's 32-row picture
/// makes it likelier; found while probing it.
#[test]
fn rv149_two_scenes_with_maps_build() {
    let rows: Vec<String> = (0..18).map(|_| "abababababababababab".to_owned()).collect();
    let src = format!(
        "game Two {{ target: dmg, edition: 1 }}\ntiles ts (a, b)\nmap m cell 8 legend {{ 'a': a, 'b': b }} \"\"\"\n{}\n\"\"\"\nvar t: u8 = 0\nscene A {{\n  map m\n  every frame {{\n    t += 1\n    if t == 5 {{ goto B }}\n  }}\n  wait 9999\n}}\nscene B {{\n  map m\n  wait 9999\n}}\nstart A\n",
        rows.join("\n")
    );
    crate::rv114_probes::must_agree("rv149-twopics", &src, &crate::rv114_probes::ticks(12));
}
