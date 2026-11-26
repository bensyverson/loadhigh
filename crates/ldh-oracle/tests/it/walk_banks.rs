//! Leaf ZNHJmL (06 ▸ Banking, Revision 1431; patterns.md Errata 431): in
//! a banked game each scene's walk (`Tick_<s>`, its phase 3 and phase 4)
//! is a movable unit that goes to its scene's bank, beside the scripts it
//! resumes, since `TickScene` enters it only while that scene is current
//! and its bank mapped. An unbanked game keeps it in ROM0. No gbcli:
//! banks_rom.rs's nine-scene game builds and agrees with walks banked.

use ldh_gb::{BANK_BYTES, Banked, Place, Unit};
use ldh_ir::lir::Program;

fn lowered(source: &str) -> Program {
    let parses = vec![ldh_syntax::check("p.ldh", source)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    let checked = ldh_check::check(&parses);
    ldh_lower::lower(&checked).unwrap_or_else(|e| panic!("{e}"))
}

/// An rgblink `.map` listing every ROM section of `banked`, each of the
/// bytes `size` gives its name.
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
    out
}

fn unit(banked: &Banked, name: &str) -> Option<Unit> {
    banked
        .units
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, u)| *u)
}

/// The name of the section holding `u`.
fn section_of(banked: &Banked, u: Unit) -> String {
    banked
        .units
        .iter()
        .find(|(_, v)| *v == u)
        .map(|(n, _)| n.clone())
        .unwrap_or_else(|| panic!("no section holds {u:?}"))
}

const TWO: &str = r"game Two { target: dmg, edition: 1 }
var x: u8 = 0
var i: u8 = 0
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
    i += 1
    if i == 4 { goto Two }
    yield
  }
}
scene Two {
  spawn K()
  loop {
    i += 1
    yield
  }
}
start One
";

/// The measuring build holds each scene's walk in a section of its own,
/// floating in ROMX, as a unit; the unbanked assembly keeps it in ROM0.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_each_scenes_walk_is_a_unit_of_the_banked_build_only() {
    let p = lowered(TWO);
    let banked = ldh_gb::emit_measuring(&p).unwrap();
    for (si, name) in [(0, "One walk"), (1, "Two walk")] {
        let section = section_of(&banked, Unit::Walk(si));
        assert!(section.ends_with(&format!(":{name}")), "{section}");
        assert!(
            banked
                .asm
                .contains(&format!("SECTION \"{section}\", ROMX\nTick_{si}:")),
            "{section} floats in ROMX with its tick"
        );
    }
    // A kind's walk runs in every scene holding the kind: it stays fixed.
    assert!(
        !banked
            .units
            .iter()
            .any(|(n, _)| n.ends_with(":K walk") || n.ends_with(":L walk")),
        "{:?}",
        banked.units
    );
    let plain = ldh_gb::emit(&p).unwrap();
    assert!(
        plain.contains("One walk\", ROM0\nTick_0:"),
        "unbanked: ROM0"
    );
    assert!(
        plain.contains("Two walk\", ROM0\nTick_1:"),
        "unbanked: ROM0"
    );
}

/// Each scene's walk goes to its scene's bank, and the placed assembly
/// puts its section there.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_scenes_walk_goes_to_its_scenes_bank() {
    let p = lowered(TWO);
    let banked = ldh_gb::emit_measuring(&p).unwrap();
    let plan = ldh_gb::plan_banks(&p, &banked, &map(&banked, |_| 100)).unwrap();
    let asm = ldh_gb::emit_banked(&p, &plan).unwrap();
    for si in 0..2 {
        let b = plan.scene_banks[si];
        assert_eq!(plan.place(Unit::Walk(si)), Place::Bank(b), "{plan:?}");
        let section = section_of(&banked, Unit::Walk(si));
        assert!(
            asm.contains(&format!("SECTION \"{section}\", ROMX, BANK[{b}]\n")),
            "{section} in bank {b}"
        );
    }
}

/// Walks that would pass ROM0 together with its fixed sections take no
/// ROM0 byte: the plan that refused the game as an overflow of bank 0
/// places it, each walk beside its scene's scripts.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_walks_past_rom0s_room_bank_with_their_scenes() {
    let p = lowered(TWO);
    let banked = ldh_gb::emit_measuring(&p).unwrap();
    let size = |name: &str| match unit(&banked, name) {
        Some(Unit::Walk(_)) => 6_000,
        Some(_) => 100,
        None if name == "p.ldh:1:start-up" => 6_000,
        None => 1,
    };
    let plan = ldh_gb::plan_banks(&p, &banked, &map(&banked, size)).unwrap();
    assert!(plan.used[0] < 7_000, "{plan:?}");
    for si in 0..2 {
        assert_eq!(
            plan.place(Unit::Walk(si)),
            Place::Bank(plan.scene_banks[si]),
            "{plan:?}"
        );
    }
}

/// A walk counts against its scene's bank, and falls back to ROM0 when
/// the scene's scripts fit one bank but not beside it, if ROM0 has room.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_walk_past_its_scenes_bank_falls_back_to_rom0() {
    let p = lowered(TWO);
    let banked = ldh_gb::emit_measuring(&p).unwrap();
    let two = p.scripts.iter().position(|s| s.name == "Two.main").unwrap();
    let size = |name: &str| match unit(&banked, name) {
        Some(Unit::Script(s)) if s == two => BANK_BYTES - 50,
        Some(Unit::Walk(1)) => 100,
        Some(_) => 10,
        None => 1,
    };
    let plan = ldh_gb::plan_banks(&p, &banked, &map(&banked, size)).unwrap();
    assert_eq!(plan.place(Unit::Walk(1)), Place::Rom0, "{plan:?}");
    // The walk's 100 bytes count against ROM0: a plan whose walk fits its
    // bank leaves ROM0 that much emptier.
    let roomy = |name: &str| match unit(&banked, name) {
        Some(Unit::Walk(1)) => 100,
        Some(_) => 10,
        None => 1,
    };
    let beside = ldh_gb::plan_banks(&p, &banked, &map(&banked, roomy)).unwrap();
    assert_eq!(
        beside.place(Unit::Walk(1)),
        Place::Bank(beside.scene_banks[1])
    );
    assert_eq!(plan.used[0], beside.used[0] + 100, "{plan:?}");
}

/// Neither bank nor ROM0 holds the walk: the overflow names its family
/// and its walk.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_walk_that_fits_neither_bank_nor_rom0_is_an_overflow() {
    let p = lowered(TWO);
    let banked = ldh_gb::emit_measuring(&p).unwrap();
    let two = p.scripts.iter().position(|s| s.name == "Two.main").unwrap();
    let size = |name: &str| match unit(&banked, name) {
        Some(Unit::Script(s)) if s == two => BANK_BYTES - 50,
        Some(Unit::Walk(1)) => 100,
        Some(_) => 10,
        None if name == "p.ldh:1:start-up" => BANK_BYTES - 300,
        None => 1,
    };
    let e = ldh_gb::plan_banks(&p, &banked, &map(&banked, size)).unwrap_err();
    assert_eq!(e.over, 50, "{e:?}");
    assert_eq!(e.group, "Two");
    assert!(
        e.contents.iter().any(|(n, b)| n == "Two walk" && *b == 100),
        "{e:?}"
    );
}

/// Scenes joined by a shared script past ROM0 share one bank, and both
/// walks go there.
#[test]
fn a_family_of_scenes_holds_every_members_walk() {
    let p = lowered(TWO);
    let banked = ldh_gb::emit_measuring(&p).unwrap();
    let size = |name: &str| match unit(&banked, name) {
        Some(Unit::Script(s)) if p.scripts[s].name == "K.every frame" => 15_000,
        Some(_) => 100,
        None => 1,
    };
    let plan = ldh_gb::plan_banks(&p, &banked, &map(&banked, size)).unwrap();
    let b = plan.scene_banks[0];
    assert_eq!(plan.scene_banks[1], b, "{plan:?}");
    assert_eq!(plan.place(Unit::Walk(0)), Place::Bank(b));
    assert_eq!(plan.place(Unit::Walk(1)), Place::Bank(b));
}

/// A ROM0 section of a source beside the program's assembly (hUGEDriver's
/// "Sound Driver") is one the measuring build links in ROM0 and the
/// assembly does not declare: it counts against ROM0's room, so a game
/// whose fixed sections fit only without it is an overflow of bank 0
/// naming it, not a plan rgblink then cannot place.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_sources_rom0_section_counts_against_rom0() {
    let p = lowered(TWO);
    let banked = ldh_gb::emit_measuring(&p).unwrap();
    let size = |name: &str| match unit(&banked, name) {
        Some(_) => 10,
        None if name == "p.ldh:1:start-up" => 14_500,
        None => 1,
    };
    let fits = map(&banked, size);
    assert!(ldh_gb::plan_banks(&p, &banked, &fits).is_ok());
    let with_driver =
        format!("{fits}\nROM0 bank #0:\n\tSECTION: $0507-$0c9b ($0795 bytes) [\"Sound Driver\"]\n");
    let e = ldh_gb::plan_banks(&p, &banked, &with_driver).unwrap_err();
    assert_eq!(e.bank, 0, "{e:?}");
    assert!(
        e.contents
            .iter()
            .any(|(n, b)| n == "Sound Driver" && *b == 0x795),
        "{e:?}"
    );
}
