//! Leaf GjOO2A (06 ▸ Banking; patterns.md Errata 100): ldh-gb's bank plan
//! on sizes given by hand, as a measuring build's `.map` would give them,
//! and the banked assembly's shape. No gbcli: banks_rom.rs builds.

use ldh_gb::{BANK_BYTES, Banked, Place, TRAMPOLINE_BYTES, Unit};
use ldh_ir::lir::Program;

/// `source` checked and lowered, with no optimization pass (so a `proc`
/// stays a routine).
fn lowered(source: &str) -> Program {
    let parses = vec![ldh_syntax::check("p.ldh", source)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    let checked = ldh_check::check(&parses);
    ldh_lower::lower(&checked).unwrap_or_else(|e| panic!("{e}"))
}

/// An rgblink `.map` listing every ROM section of `banked`, each of the
/// bytes `size` gives its name (in one bank: the plan reads sizes only).
fn map(banked: &Banked, size: impl Fn(&str) -> u32) -> String {
    let mut out = String::from("SUMMARY:\n\nROMX bank #1:\n");
    for line in banked.asm.lines().filter(|l| l.starts_with("SECTION ")) {
        if line.contains("WRAM") || line.contains("HRAM") {
            continue;
        }
        let name = line.split('"').nth(1).unwrap();
        out.push_str(&format!(
            "\tSECTION: $4000-$4000 (${:04x} bytes) [\"{name}\"]\n",
            size(name)
        ));
    }
    out.push_str("\nWRAM0 bank #0:\n\tSECTION: $c000-$c0ff ($0100 bytes) [\"p.ldh:1:state\"]\n");
    out
}

/// The unit a section of `banked` holds.
fn unit(banked: &Banked, name: &str) -> Option<Unit> {
    banked
        .units
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, u)| *u)
}

/// The script of `p` named `name`.
fn script(p: &Program, name: &str) -> usize {
    p.scripts.iter().position(|s| s.name == name).unwrap()
}

const TWO: &str = r"game Two { target: dmg, edition: 1 }
let A: u8[4] = [1, 2, 3, 4]
let B: u8[4] = [5, 6, 7, 8]
var x: u8 = 0
var i: u8 = 0
proc bump(n: u8) {
  x += n
}
actor K 8x8 {
  every frame { x += 1 }
}
actor L 8x8 {
  every frame { x += 2 }
}
scene One {
  spawn K()
  spawn L()
  loop {
    x = A[i % 4]
    bump(1)
    i += 1
    if i == 4 { goto Two }
    yield
  }
}
scene Two {
  spawn K()
  loop {
    x = B[i % 4]
    bump(2)
    i += 1
    yield
  }
}
start One
";

#[test]
fn a_maps_rom_sections_sizes_are_read_by_name() {
    let m = "SUMMARY:\n\nROM0 bank #0:\n\tSECTION: $0100-$014f ($0050 bytes) [\"runtime.asm:20:header\"]\n\tSECTION: $0000 ($0000 bytes) [\"g.ldh:5:S dispatch\"]\n\nROMX bank #3:\n\tSECTION: $4000-$4001 ($0002 bytes) [\"g.ldh:3:S.main\"]\n\nWRAM0 bank #0:\n\tSECTION: $c000-$c0ff ($0100 bytes) [\"g.ldh:1:state\"]\n\nHRAM bank #0:\n\tSECTION: $ff80-$ff80 ($0001 byte) [\"runtime.asm:52:hram\"]\n";
    let s = ldh_gb::section_sizes(m);
    assert_eq!(s.get("runtime.asm:20:header"), Some(&0x50));
    assert_eq!(s.get("g.ldh:5:S dispatch"), Some(&0));
    assert_eq!(s.get("g.ldh:3:S.main"), Some(&2));
    assert_eq!(s.get("g.ldh:1:state"), None);
    assert_eq!(s.get("runtime.asm:52:hram"), None);
}

/// A kind both scenes hold runs in both: its script's scenes are both;
/// a kind one scene holds, and each scene's own script, run in one.
#[test]
fn a_scripts_scenes_are_its_owners() {
    let p = lowered(TWO);
    let scenes = ldh_gb::script_scenes(&p);
    assert_eq!(scenes[script(&p, "K.every frame")].len(), 2);
    assert_eq!(
        scenes[script(&p, "L.every frame")]
            .iter()
            .copied()
            .collect::<Vec<_>>(),
        vec![0]
    );
    assert_eq!(
        scenes[script(&p, "Two.main")]
            .iter()
            .copied()
            .collect::<Vec<_>>(),
        vec![1]
    );
}

/// The measuring assembly gives each script, routine and table a section
/// of its own, floats every one in ROMX, and calls every routine through
/// its trampoline; the unbanked assembly has none of the banking words.
#[test]
fn the_measuring_assembly_floats_each_unit_alone() {
    let p = lowered(TWO);
    let banked = ldh_gb::emit_measuring(&p).unwrap();
    let units: Vec<Unit> = banked.units.iter().map(|(_, u)| *u).collect();
    assert_eq!(
        units.len(),
        p.scripts.len() + p.routines.len() + p.tables.len()
    );
    for (name, _) in &banked.units {
        let line = banked
            .asm
            .lines()
            .find(|l| l.starts_with(&format!("SECTION \"{name}\"")))
            .unwrap();
        assert!(line.ends_with(", ROMX"), "{line}");
    }
    assert!(banked.asm.contains("\tcall Far0\n"));
    assert!(banked.asm.contains("\tcall FarRead\n"));
    let plain = ldh_gb::emit(&p).unwrap();
    for word in ["hCurBank", "FarRead", "Far0", "rROMB0"] {
        assert!(!plain.contains(word), "{word} in the unbanked assembly");
    }
}

/// Small units: the shared kind's script goes to ROM0, each scene's own
/// scripts and the table only it reads share the scene's bank, the
/// routine goes to ROM0 (called directly), and the placed assembly says
/// so, each scene's start switching its bank in.
#[test]
fn small_units_keep_each_scenes_working_set_together() {
    let p = lowered(TWO);
    let banked = ldh_gb::emit_measuring(&p).unwrap();
    let plan = ldh_gb::plan_banks(&p, &banked, &map(&banked, |_| 100)).unwrap();
    assert_eq!(
        plan.place(Unit::Script(script(&p, "K.every frame"))),
        Place::Rom0
    );
    let (b1, b2) = (plan.scene_banks[0], plan.scene_banks[1]);
    assert_eq!(
        plan.place(Unit::Script(script(&p, "One.main"))),
        Place::Bank(b1)
    );
    assert_eq!(
        plan.place(Unit::Script(script(&p, "L.every frame"))),
        Place::Bank(b1)
    );
    assert_eq!(
        plan.place(Unit::Script(script(&p, "Two.main"))),
        Place::Bank(b2)
    );
    assert_eq!(plan.place(Unit::Table(0)), Place::Bank(b1));
    assert_eq!(plan.place(Unit::Table(1)), Place::Bank(b2));
    assert_eq!(plan.place(Unit::Routine(0)), Place::Rom0);
    assert!(!plan.far(0));
    let asm = ldh_gb::emit_banked(&p, &plan).unwrap();
    assert!(!asm.contains("Far0"), "a ROM0 routine needs no trampoline");
    assert!(asm.contains(&format!(
        "SceneStart_1:\n\tld a, {b2}\n\tldh [hCurBank], a\n\tld [rROMB0], a\n"
    )));
    let one = banked
        .units
        .iter()
        .find(|(_, u)| *u == Unit::Script(script(&p, "One.main")))
        .unwrap();
    assert!(asm.contains(&format!("SECTION \"{}\", ROMX, BANK[{b1}]\n", one.0)));
}

/// With ROM0 full but for a few bytes, the shared kind's script does not
/// fit, so the two scenes holding it share one bank with it, and the
/// routine goes to a bank behind its trampoline.
#[test]
fn a_shared_script_past_rom0_joins_its_scenes_in_one_bank() {
    let p = lowered(TWO);
    let banked = ldh_gb::emit_measuring(&p).unwrap();
    let start_up = banked
        .asm
        .lines()
        .find(|l| l.starts_with("SECTION \"p.ldh:1:start-up\""))
        .and_then(|l| l.split('"').nth(1))
        .unwrap()
        .to_owned();
    // ROM0's other sections at 1 byte each; start-up fills all but 150
    // bytes beyond the headroom, the trampolines and the alignment.
    let others = banked
        .asm
        .lines()
        .filter(|l| l.starts_with("SECTION ") && !l.contains("RAM"))
        .count() as u32;
    let aligned = banked
        .asm
        .lines()
        .filter(|l| l.starts_with("SECTION ") && l.contains("ALIGN["))
        .count() as u32;
    let fill = BANK_BYTES - 150 - 256 - TRAMPOLINE_BYTES - 255 * aligned - others;
    let size = |name: &str| match unit(&banked, name) {
        Some(_) => 200,
        None if name == start_up => fill,
        None => 1,
    };
    let plan = ldh_gb::plan_banks(&p, &banked, &map(&banked, size)).unwrap();
    assert_eq!(plan.scene_banks[0], plan.scene_banks[1], "{plan:?}");
    let b = Place::Bank(plan.scene_banks[0]);
    assert_eq!(plan.place(Unit::Script(script(&p, "K.every frame"))), b);
    assert!(plan.far(0), "{plan:?}");
    let asm = ldh_gb::emit_banked(&p, &plan).unwrap();
    assert!(asm.contains("Far0:\n\tldh a, [hCurBank]\n\tpush af\n"));
    assert!(asm.contains("\tcall Far0\n"));
}

/// ROM0's fixed sections past 16 KB: D-ROM-OVERFLOW of bank 0, naming the
/// largest.
#[test]
fn rom0_past_its_bank_is_an_overflow_of_bank_0() {
    let p = lowered(TWO);
    let banked = ldh_gb::emit_measuring(&p).unwrap();
    let size = |name: &str| match unit(&banked, name) {
        Some(_) => 10,
        None if name.ends_with(":start-up") && name.starts_with("p.ldh") => 17_000,
        None => 1,
    };
    let e = ldh_gb::plan_banks(&p, &banked, &map(&banked, size)).unwrap_err();
    assert_eq!(e.bank, 0);
    assert!(e.over > 600, "{e:?}");
    assert_eq!(e.contents[0].1, 17_000, "{e:?}");
}

/// One scene's own scripts past one bank: D-ROM-OVERFLOW of the bank they
/// would share, naming them and the scene.
#[test]
fn a_scenes_scripts_past_a_bank_are_an_overflow() {
    let p = lowered(TWO);
    let banked = ldh_gb::emit_measuring(&p).unwrap();
    let one = script(&p, "One.main");
    let l = script(&p, "L.every frame");
    let size = |name: &str| match unit(&banked, name) {
        Some(Unit::Script(s)) if s == one || s == l => 9_000,
        Some(_) => 10,
        None => 1,
    };
    let e = ldh_gb::plan_banks(&p, &banked, &map(&banked, size)).unwrap_err();
    assert_eq!(e.bank, 1);
    assert_eq!(e.over, 2 * 9_000 - BANK_BYTES);
    assert_eq!(e.group, "One");
    let names: Vec<&str> = e.contents.iter().map(|(n, _)| n.as_str()).collect();
    assert!(
        names.contains(&"One.main") && names.contains(&"L.every frame"),
        "{e:?}"
    );
}

/// Tables past one bank together spill into the next, each whole.
#[test]
fn tables_first_fit_and_open_banks_as_needed() {
    let p = lowered(TWO);
    let banked = ldh_gb::emit_measuring(&p).unwrap();
    let size = |name: &str| match unit(&banked, name) {
        Some(Unit::Table(_)) => 12_000,
        Some(_) => 50,
        None => 1,
    };
    let plan = ldh_gb::plan_banks(&p, &banked, &map(&banked, size)).unwrap();
    let (Place::Bank(a), Place::Bank(b)) = (plan.place(Unit::Table(0)), plan.place(Unit::Table(1)))
    else {
        panic!("{plan:?}");
    };
    assert_ne!(a, b);
    assert!(
        plan.used.iter().skip(1).all(|&u| u <= BANK_BYTES),
        "{plan:?}"
    );
}

/// The corpus programs the backend builds: the platformer, 01's Pong (its
/// tones reach std.sound's effect player), Sokoban and the scroller.
fn corpus() -> Vec<(&'static str, Program)> {
    let root = crate::support::repo();
    [
        ("plat", "fixtures/programs/plat.ldh"),
        ("pong01", "spikes/s4/pong.ldh"),
        ("sokoban", "spikes/s4/sokoban.ldh"),
        ("scroller", "spikes/s4/scroller.ldh"),
    ]
    .into_iter()
    .map(|(name, path)| {
        let source = std::fs::read_to_string(root.join(path)).unwrap();
        let parses = vec![ldh_syntax::check(path, &source)];
        let checked = ldh_check::check(&parses);
        let lir = ldh_lower::lower(&checked).unwrap_or_else(|e| panic!("{name}: {e}"));
        (name, crate::built_roms::optimized(lir))
    })
    .collect()
}

/// In the measuring assembly every routine is outside ROM0, so nothing
/// but its trampoline may name its entry: a direct `call` from ROM0 code
/// (std.sound's effect player, called by `SoundPublish` from the main
/// loop) would run whatever bank is mapped. Red before `SoundPublish`
/// called the effect player through its trampoline.
#[test]
fn only_a_routines_trampoline_names_its_entry_in_a_banked_game() {
    for (name, p) in corpus() {
        let banked = ldh_gb::emit_measuring(&p).unwrap();
        for (ri, r) in p.routines.iter().enumerate() {
            let entry = format!("S{}_B{}", p.scripts.len() + ri, r.entry);
            let mut section = "";
            for line in banked.asm.lines() {
                if line.starts_with("SECTION ") {
                    section = line;
                    continue;
                }
                let names = line
                    .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                    .any(|w| w == entry);
                if names && !line.starts_with(&format!("{entry}:")) {
                    assert!(
                        section.contains(":trampolines\""),
                        "{name}: `{line}` names routine {} ({entry}) in {section}",
                        r.name
                    );
                }
            }
        }
    }
}
