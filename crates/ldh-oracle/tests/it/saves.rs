//! Leaf YIZDr7: `saved` vars, `save`, `restore` and `has_save` on the ROM,
//! in the SRAM `sram:` declares, in the `.sav` format the interpreter's
//! save memory shares (ldh-ir sav.rs; 05 ▸ Save/SRAM, Revision 690). A
//! program saves, is power-cycled with its battery kept (gbcli's
//! `power_cycle`), and restores; the ROM agrees with the interpreter on
//! both sides of the reset, and the ROM's SRAM, read as gbcli's `.sav`,
//! holds the interpreter's header and slot bytes. A `.sav` the
//! interpreter wrote restores on the ROM the same way.

use std::path::{Path, PathBuf};

use gbcli_protocol::{Op, PowerCycleArgs, SavArgs};
use ldh_interp::{Control, Interp, RunOptions, TraceShape};
use ldh_ir::sav::{HEADER_FIXED, Image};
use ldh_ir::{Input, Layout, TraceRecord};
use ldh_oracle::compare;
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

use crate::built_roms::build;
use crate::support::{gbcli, workdir};

const SAVES: &str = r"game Saves { target: dmg, edition: 1, sram: 8192 }
record P { x: u8 = 1, y: i16 = -3 }
var best: u8 = 1 saved
var p: P = P() saved
var xs: u8[3] = [1, 2, 3] saved
var v: vel2 = (0.5, -1) saved
var plain: u8 = 1
var x1: u8 = 0
var got: u8 = 9
var seen: u8 = 0
actor K 8x8 {
  every frame {
    x1 = xs[1]
    if has_save(0) { seen +%= 1 }
  }
  on press a {
    best += 3
    p.x += 1
    p.y -= 7
    xs[1] += 5
    v.x += 0.25
    plain += 1
    save(0)
  }
  on press b {
    best = 0
    p = P(x: 0, y: 0)
    xs[1] = 0
    v = (0, 0)
    plain = 0
    if restore(0) { got = 1 } else { got = 2 }
  }
  on press select {
    plain = 0
    best = 0
    restore(0)
  }
  on press start {
    save(255)
    if has_save(255) || restore(255) { got = 5 }
  }
}
scene S {
  spawn K
  loop { yield }
}
start S
";

/// Before the reset: a restore with no save, two saves, a restore of the
/// second within the run, then a save to slot 255, past the 255 slots
/// this record lays out (0 to 254), which saves nothing.
const BEFORE: &str = r#"{"ticks": 16, "keys": [[1, ["b"]], [2, []], [4, ["a"]], [5, []], [7, ["a"]], [8, []], [10, ["b"]], [11, []], [12, ["start"]], [13, []]], "pokes": []}"#;
/// After it: `has_save` from power-on, a restore, then a restore as a
/// statement.
const AFTER: &str =
    r#"{"ticks": 10, "keys": [[3, ["b"]], [4, []], [6, ["select"]], [7, []]], "pokes": []}"#;

struct Built {
    bin: PathBuf,
    work: PathBuf,
    rom: PathBuf,
    plan: Plan,
    layout: Layout,
}

fn built(name: &str, source: &str) -> Option<Built> {
    let bin = gbcli()?;
    let parses = vec![ldh_syntax::check("saves.ldh", source)];
    let checked = ldh_check::check(&parses);
    let lir = ldh_lower::lower(&checked).unwrap_or_else(|e| panic!("lowering: {e}"));
    let lir = crate::built_roms::optimized(lir);
    let asm = ldh_gb::emit(&lir).unwrap_or_else(|e| panic!("emitting: {e}"));
    let layout = ldh_lower::layout_map(&lir);
    let work = workdir("saves", name);
    let rom = build(&bin, &work, name, &asm)?;
    let sym = std::fs::read_to_string(rom.with_extension("sym")).expect("the ROM's .sym");
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).expect("the lowered layout");
    Some(Built {
        bin,
        work,
        rom,
        plan,
        layout,
    })
}

/// The interpreter's records of `input` from power-on with `battery`, and
/// its battery after.
fn interpret(
    source: &str,
    layout: &Layout,
    input: &Input,
    battery: Option<Vec<u8>>,
) -> (Vec<TraceRecord>, Option<Vec<u8>>) {
    let parses = vec![ldh_syntax::check("saves.ldh", source)];
    let checked = ldh_check::check(&parses);
    let options = RunOptions {
        battery,
        ..RunOptions::default()
    };
    let mut i = Interp::start(&checked, &options).expect("power-on");
    let mut shape = TraceShape::from_layout(layout);
    shape.lines = shape.display;
    i.set_shape(shape);
    let mut out = Vec::new();
    ldh_interp::drive(&mut i, input, &mut |i| {
        out.push(i.record());
        Control::Go
    })
    .expect("the interpreter runs it");
    (out, i.battery().map(<[u8]>::to_vec))
}

fn agree(what: &str, interp: &[TraceRecord], rom: &[TraceRecord], b: &Built) {
    let v = compare(interp, rom, &b.plan.scope(), "rom");
    assert!(v.fields > 0, "{what}: nothing compared");
    assert!(v.agrees(), "{what} diverges:\n{v}");
}

/// The ROM's battery, as gbcli writes it.
fn rom_sav(serve: &mut Serve, at: &Path) -> Vec<u8> {
    serve
        .call(Op::Sav(SavArgs {
            path: at.display().to_string(),
        }))
        .expect("gbcli's sav");
    std::fs::read(at).expect("the .sav gbcli wrote")
}

/// The header and slot 0 of an image: what one save defines.
fn defined(bytes: &[u8]) -> Vec<u8> {
    let slots = usize::from(bytes[5]);
    let stride = usize::from(u16::from_le_bytes([bytes[6], bytes[7]]));
    let header = usize::from(HEADER_FIXED) + 2 * slots;
    bytes[..header + stride].to_vec()
}

#[test]
fn a_save_survives_a_power_cycle_and_agrees_with_the_interpreter() {
    let Some(b) = built("cycle", SAVES) else {
        eprintln!("skipped saves: no gbcli or RGBDS");
        return;
    };
    let before = Input::from_json(BEFORE).unwrap();
    let after = Input::from_json(AFTER).unwrap();
    let (i_before, battery) = interpret(SAVES, &b.layout, &before, None);
    let battery = battery.expect("the interpreter saved");
    let mut serve = Serve::start(&b.bin, &b.work, Some(("saves-cycle", &b.rom))).expect("serve");
    let r_before = run_rom(&mut serve, &b.plan, &before).expect("the ROM runs");
    agree("before the reset", &i_before, &r_before, &b);

    let sav = rom_sav(&mut serve, &b.work.join("rom.sav"));
    assert_eq!(sav.len(), battery.len(), "the whole save RAM");
    assert_eq!(
        defined(&sav),
        defined(&battery),
        "the ROM's header and slot 0 are the interpreter's"
    );
    assert!(Image::from_bytes(sav.clone()).has_save(0));
    assert_eq!(
        i_before.last().unwrap().vars["got"],
        1,
        "slot 255 held nothing"
    );
    assert!(
        sav == battery,
        "the whole save RAM, its unsaved bytes $FF on both sides"
    );

    serve
        .call(Op::PowerCycle(PowerCycleArgs::default()))
        .expect("gbcli's power_cycle");
    let r_after = run_rom(&mut serve, &b.plan, &after).expect("the ROM runs after the reset");
    let (i_after, _) = interpret(SAVES, &b.layout, &after, Some(battery));
    agree("after the reset", &i_after, &r_after, &b);
    let last = i_after.last().unwrap();
    assert_eq!(
        last.vars["got"], 1,
        "the restore after the reset found the save"
    );
    assert_eq!(
        last.vars["best"], 6,
        "the second save's, restored by the statement"
    );
    assert_eq!(last.vars["plain"], 0, "not in the record");
    assert!(i_after[2].vars["seen"] > 0, "has_save held from power-on");
}

#[test]
fn a_sav_the_interpreter_wrote_restores_on_the_rom() {
    let Some(b) = built("from_interp", SAVES) else {
        eprintln!("skipped saves: no gbcli or RGBDS");
        return;
    };
    let before = Input::from_json(BEFORE).unwrap();
    let after = Input::from_json(AFTER).unwrap();
    let (_, battery) = interpret(SAVES, &b.layout, &before, None);
    let battery = battery.expect("the interpreter saved");
    let file = b.work.join("interp.sav");
    std::fs::write(&file, &battery).unwrap();
    let mut serve = Serve::start(&b.bin, &b.work, Some(("saves-in", &b.rom))).expect("serve");
    serve
        .call(Op::PowerCycle(PowerCycleArgs {
            sav: Some(file.display().to_string()),
            ..PowerCycleArgs::default()
        }))
        .expect("gbcli's power_cycle with the interpreter's .sav");
    let r_after = run_rom(&mut serve, &b.plan, &after).expect("the ROM runs");
    let (i_after, _) = interpret(SAVES, &b.layout, &after, Some(battery));
    agree("from the interpreter's .sav", &i_after, &r_after, &b);
}

/// Leaf deEv0H: saved unions in the `.sav` (05 ▸ Save/SRAM, Revision 751;
/// patterns.md Errata 173): a union's record value is its layout image, the
/// tag byte then the largest payload's bytes, zero past the variant's
/// fields, on both sides; a record holding one, and an array of such
/// records, the same within theirs. The tag's type form spells the
/// variants and their payloads.
const UNIONS: &str = r"game UnionSaves { target: dmg, edition: 1, sram: 8192 }
union Shape { Dot, Box(w: u8, h: u8), Tone(f: u16) }
record Slot { hp: u8 = 3, shape: Shape = .Dot }
var s: Shape = .Box(w: 1, h: 2) saved
var r: Slot = Slot() saved
var cells: Slot[2] saved
var kind: u8 = 0
var w: u8 = 0
var f: u16 = 0
var hp: u8 = 0
var got: u8 = 9
actor K 8x8 {
  every frame {
    match s {
      .Dot => { kind = 0 }
      .Box(bw, bh) => {
        kind = 1
        w = bw +% bh
      }
      .Tone(tf) => {
        kind = 2
        f = tf
      }
    }
    match cells[1].shape {
      .Tone(cf) => { f = f +% cf }
      _ => { f = f +% 1 }
    }
    hp = r.hp +% cells[1].hp
  }
  on press a {
    s = .Tone(f: 4660)
    r.hp += 1
    r.shape = .Box(w: 7, h: 9)
    cells[1] = Slot(hp: 5, shape: .Tone(f: 300))
    save(0)
  }
  on press b {
    s = .Dot
    r = Slot()
    cells[1] = Slot()
    if restore(0) { got = 1 } else { got = 2 }
  }
}
scene S {
  spawn K
  loop { yield }
}
start S
";

#[test]
fn a_saved_union_survives_a_power_cycle_and_its_sav_is_the_interpreters() {
    let Some(b) = built("unions", UNIONS) else {
        eprintln!("skipped saves: no gbcli or RGBDS");
        return;
    };
    let before =
        Input::from_json(r#"{"ticks": 8, "keys": [[2, ["a"]], [3, []]], "pokes": []}"#).unwrap();
    let after =
        Input::from_json(r#"{"ticks": 6, "keys": [[2, ["b"]], [3, []]], "pokes": []}"#).unwrap();
    let (i_before, battery) = interpret(UNIONS, &b.layout, &before, None);
    let battery = battery.expect("the interpreter saved");
    let mut serve = Serve::start(&b.bin, &b.work, Some(("saves-unions", &b.rom))).expect("serve");
    let r_before = run_rom(&mut serve, &b.plan, &before).expect("the ROM runs");
    agree("before the reset", &i_before, &r_before, &b);
    let sav = rom_sav(&mut serve, &b.work.join("rom.sav"));
    assert!(sav == battery, "the ROM's save RAM is the interpreter's");

    serve
        .call(Op::PowerCycle(PowerCycleArgs::default()))
        .expect("gbcli's power_cycle");
    let r_after = run_rom(&mut serve, &b.plan, &after).expect("the ROM runs after the reset");
    let (i_after, _) = interpret(UNIONS, &b.layout, &after, Some(battery));
    agree("after the reset", &i_after, &r_after, &b);
    let last = i_after.last().unwrap();
    assert_eq!(last.vars["got"], 1, "the restore found the save");
    assert_eq!(last.vars["kind"], 2, "`s` restored as its `.Tone`");
    assert_eq!(last.vars["f"], 4960, "its payload, and the array's");
    assert_eq!(last.vars["hp"], 9, "the records' fields");
}
