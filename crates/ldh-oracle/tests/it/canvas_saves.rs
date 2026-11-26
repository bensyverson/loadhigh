//! A `saved` canvas on the cartridge (05 ▸ Save/SRAM, Revisions 1544 and
//! 1626; leaf rGCEBO slice c): its record is its buffer, tagged by its
//! name and size, after every saved var's, in the canvases' declaration
//! order; a restore that finds it marks every tile dirty, and the trickle
//! lands them from that tick. The ROM agrees with the interpreter tick by
//! tick (each record's `canvases.<name>.sum` and `.dirty`), and its save
//! RAM is the interpreter's byte for byte.

use gbcli_protocol::{Op, PowerCycleArgs};
use ldh_ir::Input;
use ldh_oracle::gbcli::{Serve, run_rom};

use crate::rv114_probes::must_agree;
use crate::saves::{agree, built, interpret, rom_sav};

/// Within one run: a restore with no save marks nothing; a save, a
/// redraw, then a restore brings the saved pixels back and marks every
/// tile, which trickle at 7 a tick from that tick on; the scene's own
/// canvas, not saved, keeps what it holds.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_restore_brings_a_saved_canvas_back_and_trickles_it_whole() {
    must_agree(
        "cvsave-run",
        "game G { target: dmg, edition: 1, sram: 8192 }
canvas pad 64x16 saved
canvas own 8x8
var n: u8 = 0 saved
var got: u8 = 9
var early: u8 = 9
var k: u8 = 9
scene S {
  if restore(0) { early = 1 } else { early = 2 }
  plot(own, 1, 1, 2)
  fill(pad, 1)
  plot(pad, 5, 5, 3)
  n = 4
  wait 4
  save(0)
  fill(pad, 2)
  plot(own, 2, 2, 3)
  n = 0
  wait 4
  if restore(0) { got = 1 } else { got = 2 }
  k = ink_at(pad, 5, 5)
  wait 4
  fill(pad, 0)
  restore(0)
  loop { yield }
}
start S
",
        &crate::rv114_probes::ticks(20),
    );
}

/// A restore in a scene that does not name the canvas marks it all the
/// same; the scene that names it trickles it from its first tick.
#[test]
fn a_restore_in_another_scene_lands_when_the_naming_scene_starts() {
    must_agree(
        "cvsave-scenes",
        "game G { target: dmg, edition: 1, sram: 8192 }
canvas pad 16x16 saved
var turn: u8 = 0
scene Draw {
  if turn == 0 {
    fill(pad, 3)
    wait 2
    save(0)
    fill(pad, 1)
    wait 2
    turn = 1
    goto Away
  }
  loop { yield }
}
scene Away {
  restore(0)
  wait 1
  goto Draw
}
start Draw
",
        &crate::rv114_probes::ticks(14),
    );
}

const PAINT: &str = "game Paint { target: dmg, edition: 1, sram: 8192 }
canvas pad 32x16 saved
canvas rear 8x8 saved
var strokes: u8 = 0 saved
var got: u8 = 9
actor K 8x8 {
  on press a {
    plot(pad, strokes, 3, 2)
    hline(rear, 0, 7, 7, 1)
    strokes += 1
    save(0)
  }
  on press b {
    fill(pad, 0)
    fill(rear, 3)
    strokes = 0
    if restore(0) { got = 1 } else { got = 2 }
  }
}
scene S {
  spawn K
  loop { yield }
}
start S
";

const BEFORE: &str = r#"{"ticks": 14, "keys": [[1, ["b"]], [2, []], [4, ["a"]], [5, []], [7, ["a"]], [8, []], [10, ["b"]], [11, []]], "pokes": []}"#;
const AFTER: &str = r#"{"ticks": 8, "keys": [[3, ["b"]], [4, []]], "pokes": []}"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_saved_canvas_survives_a_power_cycle_and_its_sav_is_the_interpreters() {
    let Some(b) = built("canvases", PAINT) else {
        eprintln!("skipped canvas saves: no gbcli or RGBDS");
        return;
    };
    let before = Input::from_json(BEFORE).unwrap();
    let after = Input::from_json(AFTER).unwrap();
    let (i_before, battery) = interpret(PAINT, &b.layout, &before, None);
    let battery = battery.expect("the interpreter saved");
    let mut serve = Serve::start(&b.bin, &b.work, Some(("cvsave-cycle", &b.rom))).expect("serve");
    let r_before = run_rom(&mut serve, &b.plan, &before).expect("the ROM runs");
    agree("before the reset", &i_before, &r_before, &b);
    let sav = rom_sav(&mut serve, &b.work.join("rom.sav"));
    assert!(sav == battery, "the ROM's save RAM is the interpreter's");

    serve
        .call(Op::PowerCycle(PowerCycleArgs::default()))
        .expect("gbcli's power_cycle");
    let r_after = run_rom(&mut serve, &b.plan, &after).expect("the ROM runs after the reset");
    let (i_after, _) = interpret(PAINT, &b.layout, &after, Some(battery));
    agree("after the reset", &i_after, &r_after, &b);
    let at = |t: usize, c: &str| i_after[t].canvases.as_ref().expect("canvases")[c];
    // Record 3 is the restore's tick: pad's 8 tiles and rear's 1 marked,
    // 7 landed in declaration order.
    assert_eq!(i_after[3].vars["got"], 1, "the restore found the save");
    assert_eq!((at(3, "pad").dirty, at(3, "rear").dirty), (1, 1));
    assert_ne!(at(2, "pad").sum, at(3, "pad").sum, "the pixels came back");
}

/// A save from a build with no canvas holds no canvas record: the restore
/// takes the var's and leaves the canvases alone, nothing marked.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_save_without_the_canvas_record_marks_nothing() {
    let Some(b) = built("canvas_less", PAINT) else {
        eprintln!("skipped canvas saves: no gbcli or RGBDS");
        return;
    };
    let older = "game Paint { target: dmg, edition: 1, sram: 8192 }
var strokes: u8 = 0 saved
actor K 8x8 {
  on press a {
    strokes = 5
    save(0)
  }
}
scene S {
  spawn K
  loop { yield }
}
start S
";
    let press =
        Input::from_json(r#"{"ticks": 4, "keys": [[1, ["a"]], [2, []]], "pokes": []}"#).unwrap();
    let (_, battery) = interpret(older, &b.layout, &press, None);
    let battery = battery.expect("the older build saved");
    let file = b.work.join("older.sav");
    std::fs::write(&file, &battery).unwrap();
    let after = Input::from_json(AFTER).unwrap();
    let mut serve = Serve::start(&b.bin, &b.work, Some(("cvsave-older", &b.rom))).expect("serve");
    serve
        .call(Op::PowerCycle(PowerCycleArgs {
            sav: Some(file.display().to_string()),
            ..PowerCycleArgs::default()
        }))
        .expect("gbcli's power_cycle with the older .sav");
    let r_after = run_rom(&mut serve, &b.plan, &after).expect("the ROM runs");
    let (i_after, _) = interpret(PAINT, &b.layout, &after, Some(battery));
    agree("from the older build's .sav", &i_after, &r_after, &b);
    let last = i_after.last().unwrap();
    assert_eq!(last.vars["strokes"], 5, "the var's record restored");
    assert_eq!(last.vars["got"], 1);
    // fill(pad, 0) of a blank pad changes no tile: only a restore that
    // found its record could mark one.
    for r in &i_after {
        assert_eq!(r.canvases.as_ref().expect("canvases")["pad"].dirty, 0);
    }
}
