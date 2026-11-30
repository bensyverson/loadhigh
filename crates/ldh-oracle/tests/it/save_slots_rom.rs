//! `game { save_slots: N }` on the ROM (rulings ▸ Hundred-ninth round 1;
//! question 770 (b)) and the save's write order (review rv165 F4): slot k
//! at the same offset on both executors, a rebuild with a grown saved set
//! keeping slot 1's save when N is kept, and the slot's checksum zeroed
//! in SRAM before the ROM writes any record byte.

use std::path::Path;

use gbcli_protocol::{Op, PowerCycleArgs, RunArgs, SavArgs};
use ldh_interp::{Control, Interp, RunOptions, TraceShape};
use ldh_ir::sav::{HEADER_FIXED, Image, Layout};
use ldh_ir::{Input, TraceRecord};
use ldh_oracle::compare;
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

use crate::built_roms::build;
use crate::rv114_probes::ticks;
use crate::rv165_probes::batteries;
use crate::support::{gbcli, workdir};

/// A ROM of `source`, its plan and layout.
struct Rom {
    bin: std::path::PathBuf,
    work: std::path::PathBuf,
    rom: std::path::PathBuf,
    plan: Plan,
    layout: ldh_ir::Layout,
}

fn rom(name: &str, source: &str) -> Option<Rom> {
    let bin = gbcli()?;
    let parses = vec![ldh_syntax::check("p.ldh", source)];
    let checked = ldh_check::check(&parses);
    let lir = ldh_lower::lower(&checked).unwrap_or_else(|e| panic!("lowering: {e}"));
    let lir = crate::built_roms::optimized(lir);
    let asm = ldh_gb::emit(&lir).unwrap_or_else(|e| panic!("emitting: {e}"));
    let layout = ldh_lower::layout_map(&lir);
    let work = workdir("save-slots", name);
    let rom = build(&bin, &work, name, &asm)?;
    let sym = std::fs::read_to_string(rom.with_extension("sym")).expect("the ROM's .sym");
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).expect("the lowered layout");
    Some(Rom {
        bin,
        work,
        rom,
        plan,
        layout,
    })
}

fn rom_sav(serve: &mut Serve, at: &Path) -> Vec<u8> {
    serve
        .call(Op::Sav(SavArgs {
            path: at.display().to_string(),
        }))
        .expect("gbcli's sav");
    std::fs::read(at).expect("the .sav gbcli wrote")
}

fn interpret(source: &str, r: &Rom, input: &Input, battery: Vec<u8>) -> Vec<TraceRecord> {
    let parses = vec![ldh_syntax::check("p.ldh", source)];
    let checked = ldh_check::check(&parses);
    let options = RunOptions {
        battery: Some(battery),
        ..RunOptions::default()
    };
    let mut i = Interp::start(&checked, &options).expect("power-on");
    let mut shape = TraceShape::from_layout(&r.layout);
    shape.lines = shape.display;
    i.set_shape(shape);
    let mut out = Vec::new();
    ldh_interp::drive(&mut i, input, &mut |i| {
        out.push(i.record());
        Control::Go
    })
    .expect("the interpreter runs it");
    out
}

const WIDE: &str = r"game Wide { target: dmg, edition: 1, sram: 32768, save_slots: 6 }
var big: u8[2721] saved
var got: u8 = 0
scene S {
  on press a {
    big[0] = 11
    big[2719] = 22
    big[2720] = 33
    save(4)
  }
  on press b {
    big[0] = 0
    big[2719] = 0
    big[2720] = 0
    if restore(4) { got = 1 } else { got = 2 }
  }
  loop { yield }
}
start S
";

const WIDE_BEFORE: &str = r#"{"ticks": 8, "keys": [[2, ["a"]], [3, []]], "pokes": []}"#;
const WIDE_AFTER: &str = r#"{"ticks": 6, "keys": [[1, ["b"]], [2, []]], "pokes": []}"#;

/// Six slots of (32,768 − 20) / 6 = 5,458 bytes: slot 4 begins at 21,852,
/// in the third bank, and its 2,721-byte value crosses into the fourth at
/// its 2,721st byte. The ROM writes and restores it as the interpreter
/// does, and its whole `.sav` is the interpreter's bytes.
#[test]
fn a_slot_past_the_first_bank_and_a_record_straddling_one_agree_on_the_rom() {
    let Some(b) = crate::saves::built("wide32", WIDE) else {
        eprintln!("skipped wide save: no gbcli or RGBDS");
        return;
    };
    let before = Input::from_json(WIDE_BEFORE).unwrap();
    let after = Input::from_json(WIDE_AFTER).unwrap();
    let (i_before, battery) = crate::saves::interpret(WIDE, &b.layout, &before, None);
    let battery = battery.expect("the interpreter saved");
    assert_eq!(battery.len(), 32768);
    assert_eq!(
        u16::from_le_bytes([battery[6], battery[7]]),
        5458,
        "the stride is the whole RAM over six"
    );
    assert_eq!(
        &battery[24575..24577],
        &[22, 33],
        "the value's last byte of the third bank, then the fourth's first"
    );
    assert!(Image::from_bytes(battery.clone()).has_save(4));
    let mut serve = Serve::start(&b.bin, &b.work, Some(("wide32", &b.rom))).expect("serve");
    let r_before = run_rom(&mut serve, &b.plan, &before).expect("the ROM runs");
    crate::saves::agree("before the reset", &i_before, &r_before, &b);
    let sav = crate::saves::rom_sav(&mut serve, &b.work.join("wide.sav"));
    assert_eq!(sav, battery, "the whole save RAM is the interpreter's");

    serve
        .call(Op::PowerCycle(PowerCycleArgs::default()))
        .expect("gbcli's power_cycle");
    let r_after = run_rom(&mut serve, &b.plan, &after).expect("the ROM runs after the reset");
    let (i_after, _) = crate::saves::interpret(WIDE, &b.layout, &after, Some(battery));
    crate::saves::agree("after the reset", &i_after, &r_after, &b);
    let last = i_after.last().unwrap();
    assert_eq!(last.vars["got"], 1, "the restore found the save");
    assert_eq!(last.vars["big[2719]"], 22, "the last byte of bank 2");
    assert_eq!(last.vars["big[2720]"], 33, "the first byte of bank 3");
}

const FOUR: &str = r"game Four { target: dmg, edition: 1, sram: 8192, save_slots: 4 }
var a: u8 = 7 saved
var b: u16 = 513 saved
scene S {
  wait 2
  save(2)
  loop { yield }
}
start S
";

/// Slot 2 of four lies at the header plus two strides of (8192 − 16) / 4,
/// and both `.sav` files are the same bytes.
#[test]
fn both_executors_place_slot_k_at_k_strides() {
    let Some((interp, rom)) = batteries("slots4", FOUR, &ticks(6)) else {
        eprintln!("skipped save_slots: no gbcli or RGBDS");
        return;
    };
    assert_eq!(rom[5], 4, "the header's slot count");
    let layout = Layout::of(8192, Some(4), &[1, 2]).unwrap();
    assert_eq!(u16::from_le_bytes([rom[6], rom[7]]), layout.stride);
    let at = usize::from(layout.slot_at(2).unwrap());
    assert_eq!(at, usize::from(HEADER_FIXED) + 8 + 2 * 2044);
    assert!(Image::from_bytes(rom.clone()).has_save(2));
    assert_eq!(&rom[at + 4..at + 5], &[7], "a's value in slot 2");
    assert_eq!(interp, rom, "the ROM's .sav is the interpreter's");
}

const OLD: &str = r"game Grow { target: dmg, edition: 1, sram: 8192, save_slots: 3 }
var a: u8 = 7 saved
scene S {
  wait 2
  save(1)
  loop { yield }
}
start S
";

const NEW: &str = r"game Grow { target: dmg, edition: 1, sram: 8192, save_slots: 3 }
var a: u8 = 0 saved
var more: u8[20] saved
var ok: u8 = 9
var had: u8 = 9
scene S {
  wait 2
  save(0)
  if has_save(0) { had = 1 } else { had = 0 }
  a = 0
  if restore(1) { ok = 1 } else { ok = 0 }
  loop { yield }
}
start S
";

/// A rebuild that keeps N and grows the saved set: the new ROM, given
/// the old one's battery, saves slot 0 and still restores slot 1, as the
/// interpreter does.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_rebuild_with_a_grown_saved_set_restores_slot_1_on_the_rom() {
    let Some((_, old_sav)) = batteries("grow-old", OLD, &ticks(6)) else {
        eprintln!("skipped save_slots: no gbcli or RGBDS");
        return;
    };
    let Some(r) = rom("grow-new", NEW) else {
        return;
    };
    let file = r.work.join("old.sav");
    std::fs::write(&file, &old_sav).unwrap();
    let mut serve = Serve::start(&r.bin, &r.work, Some(("grow-new", &r.rom))).expect("serve");
    serve
        .call(Op::PowerCycle(PowerCycleArgs {
            sav: Some(file.display().to_string()),
            ..PowerCycleArgs::default()
        }))
        .expect("gbcli's power_cycle with the old build's .sav");
    let input = Input::from_json(&ticks(6)).unwrap();
    let on_rom = run_rom(&mut serve, &r.plan, &input).expect("the ROM runs");
    let on_interp = interpret(NEW, &r, &input, old_sav);
    let v = compare(&on_interp, &on_rom, &r.plan.scope(), "rom");
    assert!(v.fields > 0 && v.agrees(), "diverges:\n{v}");
    let last = on_rom.last().unwrap();
    assert_eq!(
        (last.vars["had"], last.vars["ok"], last.vars["a"]),
        (1, 1, 7)
    );
}

const TWICE: &str = r"game Twice { target: dmg, edition: 1, sram: 8192 }
var a: u8 = 1 saved
scene S {
  wait 2
  save(0)
  wait 2
  a = 2
  save(0)
  loop { yield }
}
start S
";

/// Stopped as the second save reaches its first record, the ROM's SRAM
/// holds slot 0's checksum zeroed and the first save's records whole: a
/// save cut off there reads as no save, never as a good one.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_rom_zeroes_the_slot_checksum_before_its_records() {
    let Some(r) = rom("twice", TWICE) else {
        eprintln!("skipped save order: no gbcli or RGBDS");
        return;
    };
    let mut serve = Serve::start(&r.bin, &r.work, Some(("twice", &r.rom))).expect("serve");
    let to = |serve: &mut Serve, at: &str| {
        serve
            .call(Op::Run(RunArgs {
                to: Some(at.to_owned()),
                frames: Some(30),
                ..RunArgs::default()
            }))
            .expect("the ROM reaches the save")
    };
    // The second call's entry, then its first record (`.record` is the
    // record loop's head, met once per var and once at its end).
    to(&mut serve, "SaveSlot");
    to(&mut serve, "SaveSlot");
    to(&mut serve, "SaveSlot.record");
    let sram = rom_sav(&mut serve, &r.work.join("mid.sav"));
    let s = usize::from(HEADER_FIXED);
    assert_eq!(
        &sram[s..s + 2],
        &[0, 0],
        "slot 0's checksum while its records are written"
    );
    let layout = Layout::new(8192, &[1]).unwrap();
    let at = usize::from(layout.slot_at(0).unwrap());
    assert_eq!(
        sram[at + 4],
        1,
        "the first save's value, not yet overwritten"
    );
    assert!(!Image::from_bytes(sram).has_save(0));
}

const WIDE_TEXT: &str = r#"game WideText { target: dmg, edition: 1, sram: 32768, save_slots: 6 }
var filler: u8[2694] saved
var s: text = "HELLO" saved
var got: u8 = 0
scene S {
  on press a {
    filler[0] = 1
    filler[2693] = 2
    save(1)
  }
  on press b {
    s = "ZZ"
    if restore(1) { got = 1 }
    save(2)
  }
  loop { yield }
}
start S
"#;

const WIDE_TEXT_KEYS: &str =
    r#"{"ticks": 12, "keys": [[2, ["a"]], [3, []], [6, ["b"]], [7, []]], "pokes": []}"#;

/// Six slots of (32,768 − 20) / 6 = 5,458 bytes: slot 1's filler record
/// puts the saved text's 257-byte record head just before the first bank's
/// end, so its value crosses into the second bank. The record is saved and
/// restored by both executors, and the restored text is saved again (slot
/// 2) with the same bytes.
#[test]
fn a_saved_text_whose_record_straddles_a_bank_round_trips_on_both() {
    let Some((interp, rom)) = batteries("wide-text", WIDE_TEXT, WIDE_TEXT_KEYS) else {
        eprintln!("skipped wide text: no gbcli or RGBDS");
        return;
    };
    assert_eq!(interp, rom, "the whole save RAM is the interpreter's");
    assert_eq!(
        u16::from_le_bytes([rom[6], rom[7]]),
        5458,
        "the stride is the whole RAM over six"
    );
    // The text's record: its tag and the length of 257 (1, 1), then its
    // value; slot 1's crosses the first bank's end.
    let tag = ldh_ir::sav::tag("s", "text128").to_le_bytes();
    let find = |from: usize, to: usize| {
        (from..to)
            .find(|&i| rom[i..i + 2] == tag && rom[i + 2] == 1 && rom[i + 3] == 1)
            .expect("the text's record")
    };
    let head1 = find(20, 10936);
    let head2 = find(10936, 32768);
    assert!(
        head1 + 4 < 8192 && head1 + 4 + 257 > 8192,
        "slot 1's text value crosses the bank"
    );
    assert_eq!(rom[head1 + 4], 5, "the text's count");
    assert_eq!(
        &rom[head1..head1 + 261],
        &rom[head2..head2 + 261],
        "the restored text saves as it was"
    );
}

const HEAD_AT_END: &str = r"game HeadAtEnd { target: dmg, edition: 1, sram: 32768, save_slots: 6 }
var a: u8[2708] saved
var b: u8 saved
var got: u8 saved
scene S {
  on press a {
    a[0] = 5
    b = 77
    save(1)
  }
  on press b {
    a[0] = 0
    b = 0
    if restore(1) { got = 1 } else { got = 2 }
    save(2)
  }
  loop { yield }
}
start S
";

/// Review rv-save F2: six slots of 5,458 bytes, slot 1 at 5,478, so `a`'s
/// 2,708-byte value ends at 8,190 and `b`'s record head begins there: its
/// tag is the first bank's last two bytes. SavWord pages only between a
/// word's two bytes, so after the tag its cursor stands at $C000 with no
/// bank paged, and SavHead reads the length from WRAM: the ROM's restore
/// misses a save the interpreter finds. Slot 2 is saved after the restore,
/// so the two `.sav`s differ when the restores do.
#[test]
fn a_record_head_that_ends_a_bank_restores_on_the_rom() {
    let Some((interp, rom)) = batteries("head-at-end", HEAD_AT_END, WIDE_TEXT_KEYS) else {
        eprintln!("skipped head at end: no gbcli or RGBDS");
        return;
    };
    let img = Image::from_bytes(interp.clone());
    let slot2 = img.restore(2).expect("the interpreter saved slot 2");
    assert_eq!(slot2[1].1, vec![77], "the interpreter restored b");
    assert_eq!(slot2[2].1, vec![1], "and its restore answered true");
    assert_eq!(
        Image::from_bytes(rom.clone()).restore(2),
        Some(slot2),
        "the ROM restored slot 1 as the interpreter did"
    );
    assert!(interp == rom, "the whole save RAM is the interpreter's");
}

const SKIP_PAST_BANK: &str = r"game SkipPast { target: dmg, edition: 1, sram: 32768, save_slots: 6 }
var big: u8[3000] saved
var b: u8 saved
var got: u8 saved
scene S {
  on press a {
    big[0] = 5
    big[2999] = 6
    b = 77
    save(4)
  }
  on press b {
    big[0] = 0
    big[2999] = 0
    b = 0
    if restore(4) { got = 1 } else { got = 2 }
    save(5)
  }
  loop { yield }
}
start S
";

/// Review rv-save F3: slot 4 begins at 21,852 with `b`'s record, so `big`'s
/// 3,000-byte value runs from 21,861 across the third bank's end at 24,576
/// to 24,861, 285 bytes into the fourth. SavFind walks past each record with SavSkip,
/// which pages the bank but keeps only the low byte of where it lands
/// (`ld h, HIGH(SAV_SRAM)`), so a skip that lands 256 bytes or more past a
/// bank's start reads `b`'s head from the wrong place, and the ROM finds
/// no save where the interpreter restores one.
#[test]
fn a_record_that_ends_far_into_the_next_bank_restores_on_the_rom() {
    let Some((interp, rom)) = batteries("skip-past-bank", SKIP_PAST_BANK, WIDE_TEXT_KEYS) else {
        eprintln!("skipped skip past bank: no gbcli or RGBDS");
        return;
    };
    let slot5 = Image::from_bytes(interp.clone())
        .restore(5)
        .expect("the interpreter saved slot 5");
    let lens: Vec<usize> = slot5.iter().map(|r| r.1.len()).collect();
    assert_eq!(
        lens,
        vec![1, 3000, 1],
        "b, big and got: the records go by name"
    );
    assert_eq!(
        Image::from_bytes(rom.clone()).restore(5),
        Some(slot5),
        "the ROM restored slot 4 as the interpreter did"
    );
    assert!(interp == rom, "the whole save RAM is the interpreter's");
}
