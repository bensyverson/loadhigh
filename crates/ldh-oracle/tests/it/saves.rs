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
use ldh_ir::ast::Glyph;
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

pub(crate) struct Built {
    pub(crate) bin: PathBuf,
    pub(crate) work: PathBuf,
    pub(crate) rom: PathBuf,
    pub(crate) plan: Plan,
    pub(crate) layout: Layout,
    /// The lowered program: its save record names the segments, and its
    /// game font the glyphs this build numbers.
    pub(crate) lir: ldh_ir::lir::Program,
}

pub(crate) fn built(name: &str, source: &str) -> Option<Built> {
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
        lir,
    })
}

/// The interpreter's records of `input` from power-on with `battery`, and
/// its battery after.
pub(crate) fn interpret(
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

pub(crate) fn agree(what: &str, interp: &[TraceRecord], rom: &[TraceRecord], b: &Built) {
    let v = compare(interp, rom, &b.plan.scope(), "rom");
    assert!(v.fields > 0, "{what}: nothing compared");
    assert!(v.agrees(), "{what} diverges:\n{v}");
}

/// The ROM's battery, as gbcli writes it.
pub(crate) fn rom_sav(serve: &mut Serve, at: &Path) -> Vec<u8> {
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
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_save_survives_a_power_cycle_and_agrees_with_the_interpreter() {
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
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_saved_union_survives_a_power_cycle_and_its_sav_is_the_interpreters() {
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

// ---- a saved text (question 996 (a), leaf RRtGwB) -------------------------

/// The RPG's shape: a saved record array whose members hold names, and
/// gold beside them (05-kernel-rogue's save row).
const TEXTS: &str = r#"game TextSaves { target: dmg, edition: 1, sram: 8192 }
record Member { name: text, hp: u8 = 1 }
var party: Member[2] saved
var gold: u16 = 20 saved
var got: u8 = 9
actor K 8x8 {
  on press a {
    party[0] = Member(name: "HEROQ", hp: 7)
    gold = 99
    save(0)
  }
  on press b {
    party[0] = Member(name: "", hp: 0)
    gold = 0
    if restore(0) { got = 1 } else { got = 2 }
  }
  on press select { save(1) }
}
scene S {
  spawn K
  loop { yield }
}
start S
"#;

/// A save made of stored text round-trips a power cycle: the ROM's
/// records are the interpreter's byte for byte — each name a count and
/// its glyphs' codes, zero-padded to the record's 257 bytes — and both
/// executors restore the name whole.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_saved_text_round_trips_a_power_cycle_and_its_sav_is_the_interpreters() {
    let Some(b) = built("texts", TEXTS) else {
        eprintln!("skipped saves: no gbcli or RGBDS");
        return;
    };
    let before =
        Input::from_json(r#"{"ticks": 8, "keys": [[2, ["a"]], [3, []]], "pokes": []}"#).unwrap();
    let after =
        Input::from_json(r#"{"ticks": 6, "keys": [[2, ["b"]], [3, []]], "pokes": []}"#).unwrap();
    let (i_before, battery) = interpret(TEXTS, &b.layout, &before, None);
    let battery = battery.expect("the interpreter saved");
    let mut serve = Serve::start(&b.bin, &b.work, Some(("saves-texts", &b.rom))).expect("serve");
    let r_before = run_rom(&mut serve, &b.plan, &before).expect("the ROM runs");
    agree("before the reset", &i_before, &r_before, &b);
    let sav = rom_sav(&mut serve, &b.work.join("rom.sav"));
    if sav != battery {
        let i = (0..sav.len().min(battery.len()))
            .find(|&i| sav[i] != battery[i])
            .unwrap_or(sav.len().min(battery.len()));
        let to = (i + 24).min(sav.len());
        panic!(
            "the ROM's save RAM is the interpreter's: byte {i}:\n rom {:?}\nint {:?}",
            &sav[i..to],
            &battery[i..to]
        );
    }
    // The save record: each member a text leaf — its record 257 bytes and
    // its one-byte hp — then gold's two. The vars are in the typed AST's
    // name order, gold before party.
    let s = b.lir.saves.as_ref().expect("a save record");
    let party = s
        .vars
        .iter()
        .find(|v| !v.segs.is_empty())
        .expect("the party");
    assert_eq!(party.bytes, 2 * (ldh_ir::sav::TEXT_RECORD + 1));
    assert_eq!(party.segs.len(), 4, "a text leaf each member");
    let gold = s.vars.iter().find(|v| v.segs.is_empty()).expect("gold");
    assert_eq!(gold.bytes, 2);

    serve
        .call(Op::PowerCycle(PowerCycleArgs::default()))
        .expect("gbcli's power_cycle");
    let r_after = run_rom(&mut serve, &b.plan, &after).expect("the ROM runs after the reset");
    let (i_after, _) = interpret(TEXTS, &b.layout, &after, Some(battery));
    agree("after the reset", &i_after, &r_after, &b);
    let last = i_after.last().unwrap();
    assert_eq!(last.vars["got"], 1, "the restore found the save");
    assert_eq!(
        last.vars["party[0].hp"], 7,
        "the name's record restored whole"
    );
    assert_eq!(last.vars["gold"], 99);
}

/// The format's promise (05 ▸ Save/SRAM): a save made by one build
/// restores in another that numbers its glyphs differently. Build two
/// re-spells the literal, which renumbers every glyph and drops Q from
/// the build's table: the name comes back with Q the blank — glyph 0 — on
/// both executors, and a save of it writes the blank's own code
/// ([`ldh_ir::sav::BLANK_CODE`], review rv226 F7) where Q was.
#[test]
fn a_save_from_another_build_restores_the_name_with_a_missing_glyph_blank() {
    let Some(b1) = built("promise1", TEXTS) else {
        eprintln!("skipped saves: no gbcli or RGBDS");
        return;
    };
    // Build two: the same program with its literal re-spelled.
    let texts2 = TEXTS.replace("\"HEROQ\"", "\"HERO\"");
    let Some(b2) = built("promise2", &texts2) else {
        eprintln!("skipped saves: no gbcli for the second build");
        return;
    };
    let before =
        Input::from_json(r#"{"ticks": 8, "keys": [[2, ["a"]], [3, []]], "pokes": []}"#).unwrap();
    // Restore the first build's save, then save the restored party.
    let after = Input::from_json(
        r#"{"ticks": 10, "keys": [[2, ["b"]], [3, []], [5, ["select"]], [6, []]], "pokes": []}"#,
    )
    .unwrap();
    let (_, battery) = interpret(TEXTS, &b1.layout, &before, None);
    let battery = battery.expect("the interpreter saved");
    // The glyphs build two numbers, handed to its interpreter, which has
    // none of its own; the ROM's Q-less table is what it restores through.
    let glyphs = game_glyphs(&b2.lir).expect("a saved text");
    assert!(!glyphs.contains(&'Q'), "the second build lacks Q");
    let i_after = interp_with(
        &texts2,
        &b2.layout,
        &after,
        Some(battery.clone()),
        Some(glyphs.clone()),
    );
    let last = i_after.last().unwrap();
    assert_eq!(last.vars["got"], 1, "the other build's save restored");
    assert_eq!(last.vars["party[0].hp"], 7);
    // The ROM, given the first build's .sav as its battery.
    let file = b2.work.join("given.sav");
    std::fs::write(&file, &battery).unwrap();
    let mut serve =
        Serve::start(&b2.bin, &b2.work, Some(("saves-promise", &b2.rom))).expect("serve");
    serve
        .call(Op::PowerCycle(PowerCycleArgs {
            sav: Some(file.display().to_string()),
            ..PowerCycleArgs::default()
        }))
        .expect("gbcli's power_cycle with the first build's .sav");
    let r_after = run_rom(&mut serve, &b2.plan, &after).expect("the ROM runs");
    agree("across the builds", &i_after, &r_after, &b2);
    // What each second save wrote: the name with Q the blank, on both.
    let rom_sav = rom_sav(&mut serve, &b2.work.join("promise.sav"));
    let interp_sav = i_battery(&texts2, &b2.layout, &after, Some(battery), Some(glyphs));
    let mut want: Vec<u8> = vec![5u8];
    for c in ['H', 'E', 'R', 'O'] {
        want.extend(ldh_ir::sav::glyph_code(&ldh_ir::ast::Glyph::Char(c)).to_le_bytes());
    }
    want.extend(ldh_ir::sav::BLANK_CODE.to_le_bytes());
    for sav in [&rom_sav[..], &interp_sav[..]] {
        let value = record_of_len(sav, 1, 2 * (257 + 1));
        assert_eq!(&value[..want.len()], &want, "HERO then Q as the blank");
        assert_eq!(value[257], 7, "the hp beside the first name");
    }
    assert_eq!(rom_sav, interp_sav, "the whole save RAM, both builds' run");
}

/// The game font's glyphs this build numbers (09 ▸ Subsetting): the table
/// the ROM's save code maps its numbers through, and what an interpreter
/// handed them maps a record's scalars back through.
fn game_glyphs(p: &ldh_ir::lir::Program) -> Option<Vec<char>> {
    let s = p.saves.as_ref()?;
    s.holds_text()
        .then(|| ldh_ir::sav::game_glyphs(&p.font, &p.fonts).to_vec())
}

/// A run of `source` from a battery, with the glyphs this build numbers
/// handed where the host lowered it: its records.
fn interp_with(
    source: &str,
    layout: &Layout,
    input: &Input,
    battery: Option<Vec<u8>>,
    glyphs: Option<Vec<char>>,
) -> Vec<TraceRecord> {
    let parses = vec![ldh_syntax::check("saves.ldh", source)];
    let checked = ldh_check::check(&parses);
    let options = RunOptions {
        battery,
        save_glyphs: glyphs.map(|cs| cs.into_iter().map(Glyph::Char).collect()),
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
    out
}

/// [`interp_with`]'s battery after.
fn i_battery(
    source: &str,
    layout: &Layout,
    input: &Input,
    battery: Option<Vec<u8>>,
    glyphs: Option<Vec<char>>,
) -> Vec<u8> {
    let parses = vec![ldh_syntax::check("saves.ldh", source)];
    let checked = ldh_check::check(&parses);
    let options = RunOptions {
        battery,
        save_glyphs: glyphs.map(|cs| cs.into_iter().map(Glyph::Char).collect()),
        ..RunOptions::default()
    };
    let mut i = Interp::start(&checked, &options).expect("power-on");
    let mut shape = TraceShape::from_layout(layout);
    shape.lines = shape.display;
    i.set_shape(shape);
    ldh_interp::drive(&mut i, input, &mut |_| Control::Go).expect("the interpreter runs it");
    i.battery().expect("a save").to_vec()
}

/// Slot `slot`'s record of `len` bytes, read out of a `.sav` (a save
/// writes its vars in the typed AST's name order; the record's length
/// names its var).
fn record_of_len(sav: &[u8], slot: u8, len: u16) -> Vec<u8> {
    let slots = usize::from(sav[5]);
    let stride = usize::from(u16::from_le_bytes([sav[6], sav[7]]));
    let header = usize::from(HEADER_FIXED) + 2 * slots;
    let mut at = header + usize::from(slot) * stride;
    while at + 4 <= sav.len() {
        let tag = u16::from_le_bytes([sav[at], sav[at + 1]]);
        if tag == 0 {
            break;
        }
        let n = u16::from_le_bytes([sav[at + 2], sav[at + 3]]);
        let value = at + 4;
        if n == len {
            return sav[value..value + usize::from(n)].to_vec();
        }
        at = value + usize::from(n);
    }
    panic!("no record of {len} bytes in slot {slot}");
}
