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
