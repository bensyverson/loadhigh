//! Review rv170's probes: the ROM's save, stepped one instruction at a
//! time, leaves every slot its old save, its new one or none after each
//! instruction (the ROM's actual write order, not only sav.rs's model);
//! and a save that starts the header over from another build's layout
//! writes the interpreter's bytes.

use std::path::{Path, PathBuf};

use gbcli_protocol::{Op, PowerCycleArgs, RunArgs, SavArgs, StepArgs, StepKind};
use ldh_interp::{Control, Interp, RunOptions};
use ldh_ir::Input;
use ldh_ir::sav::Image;
use ldh_oracle::gbcli::Serve;

use crate::built_roms::build;
use crate::rv114_probes::ticks;
use crate::rv165_probes::batteries;
use crate::support::{gbcli, workdir};

struct Built {
    bin: PathBuf,
    work: PathBuf,
    rom: PathBuf,
}

fn built(name: &str, source: &str) -> Option<Built> {
    let bin = gbcli()?;
    let parses = vec![ldh_syntax::check("p.ldh", source)];
    let checked = ldh_check::check(&parses);
    let lir = ldh_lower::lower(&checked).unwrap_or_else(|e| panic!("lowering: {e}"));
    let lir = crate::built_roms::optimized(lir);
    let asm = ldh_gb::emit(&lir).unwrap_or_else(|e| panic!("emitting: {e}"));
    let work = workdir("rv170", name);
    let rom = build(&bin, &work, name, &asm)?;
    Some(Built { bin, work, rom })
}

fn sav(serve: &mut Serve, at: &Path) -> Image {
    serve
        .call(Op::Sav(SavArgs {
            path: at.display().to_string(),
        }))
        .expect("gbcli's sav");
    Image::from_bytes(std::fs::read(at).expect("the .sav"))
}

fn run_to(serve: &mut Serve, at: &str) {
    serve
        .call(Op::Run(RunArgs {
            to: Some(at.to_owned()),
            frames: Some(600),
            ..RunArgs::default()
        }))
        .expect("the ROM reaches the label");
}

/// From the entry of the `nth` call of SaveSlot (1-based), steps one
/// instruction at a time until SavOff, checking after each that every slot
/// restores as before the save, as after it, or as none. Returns the
/// steps taken and the images before and after.
fn step_save(b: &Built, battery: Option<&[u8]>, nth: usize) -> (usize, Image, Image) {
    let name = b.rom.file_stem().unwrap().to_str().unwrap().to_owned();
    let mut serve = Serve::start(&b.bin, &b.work, Some((&name, &b.rom))).expect("serve");
    if let Some(bytes) = battery {
        let file = b.work.join("given.sav");
        std::fs::write(&file, bytes).unwrap();
        serve
            .call(Op::PowerCycle(PowerCycleArgs {
                sav: Some(file.display().to_string()),
                ..PowerCycleArgs::default()
            }))
            .expect("power_cycle with the battery");
    }
    for _ in 0..nth {
        run_to(&mut serve, "SaveSlot");
    }
    let at = b.work.join("step.sav");
    let before = sav(&mut serve, &at);
    let mut images = Vec::new();
    let mut steps = 0;
    loop {
        let body = serve
            .call(Op::Step(StepArgs {
                unit: StepKind::Instruction,
            }))
            .expect("a step");
        steps += 1;
        let sym = body.stop.and_then(|s| s.symbol).unwrap_or_default();
        // The label itself or a byte inside it, not any name that begins
        // with its letters: `SavOffset` (the slot seek) begins with
        // "SavOff" too, and stopping there leaves the save half done.
        if sym == "SavOff" || sym.starts_with("SavOff+$") {
            break;
        }
        images.push(sav(&mut serve, &at));
        assert!(steps < 20_000, "the save never reached SavOff");
    }
    let after = sav(&mut serve, &at);
    for (n, torn) in images.iter().enumerate() {
        for k in 0..=255u8 {
            let got = torn.restore(k);
            assert!(
                got.is_none() || got == before.restore(k) || got == after.restore(k),
                "slot {k} after step {n} restored as {got:?}; before {:?}, after {:?}",
                before.restore(k),
                after.restore(k)
            );
        }
    }
    (steps, before, after)
}

const TORN: &str = r"game Torn { target: dmg, edition: 1, sram: 8192, save_slots: 3 }
var a: u8 = 1 saved
var b: u16 = 258 saved
scene S {
  wait 2
  save(0)
  save(1)
  wait 2
  a = 9
  b = 4000
  save(1)
  loop { yield }
}
start S
";

/// The third save, over slot 1's good save, stepped instruction by
/// instruction on the ROM: no step leaves a slot mixed.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv170_every_instruction_of_a_rom_save_leaves_old_new_or_none() {
    let Some(b) = built("torn", TORN) else {
        eprintln!("skipped: no gbcli or RGBDS");
        return;
    };
    let (steps, before, after) = step_save(&b, None, 3);
    assert!(steps > 20, "{steps} steps");
    assert!(before.has_save(0) && before.has_save(1));
    assert!(after.has_save(1));
    assert_ne!(before.restore(1), after.restore(1));
}

const OLD_MANY: &str = r"game Old { target: dmg, edition: 1, sram: 8192 }
var a: u8 = 5 saved
scene S {
  wait 2
  save(0)
  save(1)
  a = 6
  save(4)
  loop { yield }
}
start S
";

const NEW_FEW: &str = r"game New { target: dmg, edition: 1, sram: 8192, save_slots: 2 }
var a: u8 = 0 saved
var c: u8[3] = [1, 2, 3] saved
var got: u8 = 0
scene S {
  wait 2
  if restore(4) { got = a }
  save(1)
  loop { yield }
}
start S
";

const OLD_FEW: &str = r"game Old { target: dmg, edition: 1, sram: 8192, save_slots: 1 }
var a: u8 = 5 saved
scene S {
  wait 2
  save(0)
  loop { yield }
}
start S
";

const NEW_MANY: &str = r"game New { target: dmg, edition: 1, sram: 8192 }
var a: u8 = 0 saved
var d: u16 = 999 saved
scene S {
  wait 2
  save(2)
  loop { yield }
}
start S
";

/// The interpreter's battery after `source` runs 6 ticks from `battery`.
fn interp_after(source: &str, battery: Vec<u8>) -> Vec<u8> {
    let parses = vec![ldh_syntax::check("p.ldh", source)];
    let checked = ldh_check::check(&parses);
    let options = RunOptions {
        battery: Some(battery),
        ..RunOptions::default()
    };
    let mut i = Interp::start(&checked, &options).expect("power-on");
    let input = Input::from_json(&ticks(6)).unwrap();
    ldh_interp::drive(&mut i, &input, &mut |_| Control::Go).expect("runs");
    i.battery().expect("a battery").to_vec()
}

fn header_restart(old_name: &str, old: &str, new_name: &str, new: &str) {
    let Some((_, old_sav)) = batteries(old_name, old, &ticks(6)) else {
        eprintln!("skipped: no gbcli or RGBDS");
        return;
    };
    let Some(b) = built(new_name, new) else {
        return;
    };
    let (_, before, after) = step_save(&b, Some(&old_sav), 1);
    assert_eq!(before.bytes(), &old_sav[..], "the old battery at the save");
    let interp = interp_after(new, old_sav);
    if after.bytes() != &interp[..] {
        let (a, b) = (after.bytes(), &interp[..]);
        let i = (0..a.len().min(b.len()))
            .find(|&i| a[i] != b[i])
            .unwrap_or(a.len().min(b.len()));
        panic!(
            "the ROM's .sav after the restart is the interpreter's: byte {i}:\n rom {:?}\nint {:?}",
            &a[i..(i + 16).min(a.len())],
            &b[i..(i + 16).min(b.len())]
        );
    }
}

const MORE_TYPES: &str = r#"game More { target: dmg, edition: 1, sram: 8192, save_slots: 3 }
tiles ts (empty, wall)
record G { name: text, hp: u8 }
table cs: G (name, hp) {
  A: "HERO" 30
  B: "MAGE" 20
}
var facing: Dir = .left saved
var ds: Dir[2] saved
var vel: vel2 = (-1.5, 2.25) saved
var k: ts.Tile = ts.wall saved
scene S {
  wait 2
  save(2)
  loop { yield }
}
start S
"#;

/// sav::image_len's types beyond rv165's (a `Dir`, a `vel2`, a
/// tile kind; a table row does not lower yet): the two executors' `.sav` bytes.
#[test]
fn rv170_sav_bytes_of_dir_vel2_and_tile_agree() {
    let Some((interp, rom)) = batteries("more-types", MORE_TYPES, &ticks(6)) else {
        eprintln!("skipped: no gbcli or RGBDS");
        return;
    };
    assert!(Image::from_bytes(rom.clone()).has_save(2));
    assert_eq!(interp, rom);
}

/// A header of 255 derived slots started over as two fixed ones,
/// stepped on the ROM; then the two executors' bytes.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv170_a_header_restart_from_more_slots_steps_safely_and_agrees() {
    header_restart("old-many", OLD_MANY, "new-few", NEW_FEW);
}

/// A header of one fixed slot started over as many derived ones, whose
/// checksums overlap the old slot's records.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv170_a_header_restart_from_fewer_slots_steps_safely_and_agrees() {
    header_restart("old-few", OLD_FEW, "new-many", NEW_MANY);
}

const READER: &str = r"game Reader { target: dmg, edition: 1, sram: 8192, save_slots: 2 }
var a: u8 = 0 saved
var h0: u8 = 9
var h1: u8 = 9
var r0: u8 = 9
scene S {
  if has_save(0) { h0 = 1 } else { h0 = 0 }
  if has_save(1) { h1 = 1 } else { h1 = 0 }
  if restore(0) { r0 = 1 } else { r0 = 0 }
  loop { yield }
}
start S
";

/// A header of `slots` and `stride`, slot 0 holding `region` and its
/// checksum over `sum_len` bytes of it.
fn crafted(slots: u8, stride: u16, region: &[u8], sum_len: usize) -> Vec<u8> {
    let mut b = vec![0xFFu8; 8192];
    b[..4].copy_from_slice(b"LDHS");
    b[4] = 1;
    b[5] = slots;
    b[6..8].copy_from_slice(&stride.to_le_bytes());
    for i in 0..usize::from(slots) {
        b[8 + 2 * i] = 0;
        b[9 + 2 * i] = 0;
    }
    let at = 8 + 2 * usize::from(slots);
    let n = region.len().min(8192 - at);
    b[at..at + n].copy_from_slice(&region[..n]);
    let sum = ldh_ir::sav::checksum(&b[at..at + sum_len.min(8192 - at)]);
    b[8..10].copy_from_slice(&sum.to_le_bytes());
    b
}

/// Each side's (h0, h1, r0, a) after READER runs from `battery`.
/// What one executor reads back: has_save(0), has_save(1), restore(0)'s
/// result and the restored value.
type Reads = (i64, i64, i64, i64);

fn read_both(name: &str, battery: &[u8]) -> Option<(Reads, Reads)> {
    use ldh_oracle::gbcli::{Plan, Symbols, run_rom};
    let b = built(name, READER)?;
    let parses = vec![ldh_syntax::check("p.ldh", READER)];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).unwrap());
    let layout = ldh_lower::layout_map(&lir);
    let sym = std::fs::read_to_string(b.rom.with_extension("sym")).unwrap();
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).unwrap();
    let file = b.work.join("given.sav");
    std::fs::write(&file, battery).unwrap();
    let mut serve = Serve::start(&b.bin, &b.work, Some((name, &b.rom))).expect("serve");
    serve
        .call(Op::PowerCycle(PowerCycleArgs {
            sav: Some(file.display().to_string()),
            ..PowerCycleArgs::default()
        }))
        .expect("power_cycle");
    let input = Input::from_json(&ticks(4)).unwrap();
    let on_rom = run_rom(&mut serve, &plan, &input).expect("the ROM runs");
    let options = RunOptions {
        battery: Some(battery.to_vec()),
        ..RunOptions::default()
    };
    let mut i = Interp::start(&checked, &options).expect("power-on");
    let mut shape = ldh_interp::TraceShape::from_layout(&layout);
    shape.lines = shape.display;
    i.set_shape(shape);
    let mut on_interp = Vec::new();
    ldh_interp::drive(&mut i, &input, &mut |i| {
        on_interp.push(i.record());
        Control::Go
    })
    .expect("runs");
    let pick = |r: &ldh_ir::TraceRecord| (r.vars["h0"], r.vars["h1"], r.vars["r0"], r.vars["a"]);
    Some((
        pick(on_interp.last().unwrap()),
        pick(on_rom.last().unwrap()),
    ))
}

/// A record (tag, len) then optionally an end tag.
fn rec(tag: u16, len: u16, value: u8) -> Vec<u8> {
    let mut v = tag.to_le_bytes().to_vec();
    v.extend(len.to_le_bytes());
    v.extend(std::iter::repeat_n(value, usize::from(len)));
    v
}

/// Crafted saves at the walk's and the bank's edges: both executors must
/// read each the same way, and each as sav.rs's model reads it.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv170_crafted_slots_at_the_edges_read_alike() {
    let tag_a = {
        let parses = vec![ldh_syntax::check("p.ldh", READER)];
        let checked = ldh_check::check(&parses);
        let p = checked.runnable().unwrap();
        let g = p.globals.iter().find(|g| g.name == "a").unwrap();
        ldh_ir::sav::tag("a", &ldh_ir::sav::type_form(p, &g.ty))
    };
    let stride = ldh_ir::sav::Layout::fixed_stride(8192, 2).unwrap();
    let s = usize::from(stride);
    let mut cases: Vec<(&str, Vec<u8>)> = Vec::new();
    // The end tag's last byte the stride's last byte: a good save.
    let mut full = rec(tag_a, 1, 42);
    full.extend(rec(0x7777, stride - 2 - 5 - 4, 3));
    full.extend([0, 0]);
    assert_eq!(full.len(), s);
    cases.push(("edge-full", crafted(2, stride, &full, s)));
    // One byte longer: the end tag straddles the stride's end.
    let mut over = rec(tag_a, 1, 43);
    over.extend(rec(0x7777, stride - 2 - 5 - 4 + 1, 3));
    over.extend([0, 0]);
    cases.push(("edge-over", crafted(2, stride, &over, s + 1)));
    // A length that wraps the 16-bit address.
    let mut wrap = rec(tag_a, 1, 44);
    wrap.extend(0x7777u16.to_le_bytes());
    wrap.extend(0xFFFFu16.to_le_bytes());
    wrap.extend([0, 0]);
    cases.push(("len-wrap", crafted(2, stride, &wrap, wrap.len())));
    // One slot whose end is $C000 exactly, its records short of it.
    let mut one = rec(tag_a, 1, 45);
    one.extend([0, 0]);
    cases.push(("bank-end", crafted(1, 8182, &one, one.len())));
    // One byte past $C000.
    cases.push(("bank-past", crafted(1, 8183, &one, one.len())));
    // No slots.
    cases.push(("no-slots", crafted(0, 10, &one, 0)));
    for (name, battery) in cases {
        let model = Image::from_bytes(battery.clone());
        let Some((interp, rom)) = read_both(name, &battery) else {
            eprintln!("skipped: no gbcli or RGBDS");
            return;
        };
        assert_eq!(interp, rom, "{name}: interpreter, then ROM");
        assert_eq!(interp.0 == 1, model.has_save(0), "{name}: the model");
        let want = match name {
            "edge-full" => Some((1, 0, 1, 42)),
            "bank-end" => Some((1, 0, 1, 45)),
            "edge-over" | "len-wrap" | "bank-past" | "no-slots" => Some((0, 0, 0, 0)),
            _ => None,
        };
        assert_eq!(Some(interp), want, "{name}");
    }
}

/// `source` on both executors for `n` ticks: each side's
/// `display.blocked` per tick and the comparison's verdict.
fn blocked_both(name: &str, source: &str, n: u32) -> Option<(Vec<u32>, Vec<u32>, String)> {
    use crate::support::{Case, interpret};
    use ldh_oracle::compare;
    use ldh_oracle::gbcli::{Plan, Symbols, run_rom};
    let bin = gbcli()?;
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), source)];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    let asm = ldh_gb::emit(&lir).expect("emits");
    let layout = ldh_lower::layout_map(&lir);
    let work = workdir("rv170", name);
    let rom = build(&bin, &work, name, &asm)?;
    let sym = std::fs::read_to_string(rom.with_extension("sym")).expect("the ROM's .sym");
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).expect("the lowered layout");
    let input = Input {
        ticks: n,
        keys: Vec::new(),
        pokes: Vec::new(),
    };
    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).expect("gbcli serve");
    let on_rom = run_rom(&mut serve, &plan, &input).expect("the ROM runs");
    let c = Case {
        name: name.into(),
        program: name.into(),
        input,
        layout,
    };
    let interp = interpret(&c, source);
    let v = compare(&interp, &on_rom, &plan.scope(), "rom");
    let count = |r: &[ldh_ir::TraceRecord]| -> Vec<u32> {
        r.iter()
            .map(|r| r.display.expect("display").blocked)
            .collect()
    };
    let verdict = if v.agrees() {
        String::new()
    } else {
        v.to_string()
    };
    Some((count(&interp), count(&on_rom), verdict))
}

/// Ticks of two 128-glyph texts fill the lane until appends block; then
/// a tick that blocks before its `goto` (a cut), and the new scene
/// blocking again after its display-off first tick.
fn goto_blocked() -> String {
    let line = |c: char| c.to_string().repeat(128);
    format!(
        "game GBlk {{ target: dmg, edition: 1 }}\nvar k: u8 = 0\n\
scene A allow tear {{\n  wait 1\n  repeat 14 {{\n    text \"{a}\" at (0, 0)\n    text \"{b}\" at (0, 4)\n    k += 1\n    wait 1\n  }}\n  text \"{a}\" at (0, 0)\n  text \"{b}\" at (0, 4)\n  goto B\n}}\n\
scene B allow tear {{\n  loop {{\n    text \"{b}\" at (0, 0)\n    text \"{a}\" at (0, 4)\n    k += 1\n    wait 1\n  }}\n}}\nstart A\n",
        a = line('A'),
        b = line('B')
    )
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv170_blocked_counts_agree_across_a_goto_cut() {
    let Some((a, b, verdict)) = blocked_both("goto-blocked", &goto_blocked(), 40) else {
        eprintln!("skipped: no gbcli or RGBDS");
        return;
    };
    assert!(a[39] > 0, "the interpreter's: {a:?}");
    assert_eq!(a, b, "interpreter, then ROM");
    assert!(verdict.is_empty(), "{verdict}");
}
