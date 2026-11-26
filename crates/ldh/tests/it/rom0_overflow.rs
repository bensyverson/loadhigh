//! Leaf CcoFoi: a game whose code and data pass ROM0 and bank 1 (scripts in
//! bank 1, the rest in ROM0: patterns.md Errata 44, leaf nKrsTG), and which
//! the banked layout cannot place either (leaf GjOO2A: a section bigger
//! than one bank), is refused by name with its size and the limit, `unsupported` (exit 5), not relayed
//! as RGBDS's link error under `build_failed`, "a compiler defect". ldh-gb reads
//! RGBDS's refusal and the measuring build's `.map`; `ldh build` runs that
//! build only after a build failed so. The builds need gbcli: without one
//! they say so and pass.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use ldh_gb::{
    FIXED_BYTES, ROM0_BYTES, Rom0Overflow, Rom0Size, measuring_asm, rom_bytes_used, rom0_overflow,
    rom0_size,
};

use crate::rv102_probes::gbcli;

#[test]
fn rom0_is_16_kb_and_the_fixed_banks_32() {
    assert_eq!(ROM0_BYTES, 16_384);
    assert_eq!(FIXED_BYTES, 32_768);
}

/// Leaf nKrsTG: a script that bank 1 cannot hold beside the others is an
/// overflow too, since scripts go there (Errata 44).
#[test]
fn a_link_that_places_a_section_nowhere_in_bank_1_is_an_overflow() {
    let m = "the build failed with 1 error: Unable to place \"g.ldh:3:S0.main\" (ROMX section) in bank $01 (rgblink)";
    assert_eq!(
        rom0_overflow(m),
        Some(Rom0Overflow::Placement {
            section: "g.ldh:3:S0.main".into(),
            in_rom0: false,
        })
    );
}

#[test]
fn a_link_that_places_a_section_nowhere_in_rom0_is_an_overflow() {
    let m = "the build failed with 1 error: Unable to place \"g.ldh:9:S2.main\" (ROM0 section) anywhere (rgblink)";
    assert_eq!(
        rom0_overflow(m),
        Some(Rom0Overflow::Placement {
            section: "g.ldh:9:S2.main".into(),
            in_rom0: true,
        })
    );
}

#[test]
fn a_section_that_grew_too_big_is_an_overflow_with_its_size() {
    let m = "src/main.asm:42668: Section \"g.ldh:3:S.main\" grew too big (max size = 0x8000 bytes, reached 0xEE94) (rgbasm)";
    assert_eq!(
        rom0_overflow(m),
        Some(Rom0Overflow::Section {
            section: "g.ldh:3:S.main".into(),
            bytes: 0xEE94
        })
    );
}

#[test]
fn other_build_errors_are_no_overflow() {
    assert_eq!(
        rom0_overflow("src/main.asm:12: syntax error (rgbasm)"),
        None
    );
    // A ROMX section placed nowhere is banking's, not ROM0's.
    assert_eq!(
        rom0_overflow("Unable to place \"x\" (ROMX section) anywhere (rgblink)"),
        None
    );
}

#[test]
fn the_measuring_build_floats_every_rom0_and_bank_1_section_in_romx() {
    let asm = "SECTION \"g.ldh:1:start-up\", ROM0\n\tnop\nSECTION \"g.ldh:3:S.main\", ROMX, BANK[1]\n\tnop\nSECTION \"runtime.asm:20:header\", ROM0[$0100]\n\tnop\nSECTION \"g.ldh:1:state\", WRAM0[$C000]\n\tds 1\n";
    assert_eq!(
        measuring_asm(asm),
        "SECTION \"g.ldh:1:start-up\", ROMX\n\tnop\nSECTION \"g.ldh:3:S.main\", ROMX\n\tnop\nSECTION \"runtime.asm:20:header\", ROM0[$0100]\n\tnop\nSECTION \"g.ldh:1:state\", WRAM0[$C000]\n\tds 1\n"
    );
}

#[test]
fn the_rom_bytes_used_are_rom0s_and_romxs() {
    let map = "SUMMARY:\n\tROM0: 336 bytes used / 16048 free\n\tROMX: 49601 bytes used / 16 free in 4 banks\n\tWRAM0: 30 bytes used / 4066 free\n";
    assert_eq!(rom_bytes_used(map), Some(49_937));
    assert_eq!(rom_bytes_used("SUMMARY:\n\tWRAM0: 1 bytes used\n"), None);
}

/// Review rv121: the refusal says "past" only of a size past the limit,
/// now ROM0 and bank 1 (Errata 44). A placement failure measured within
/// them (fixed sections leaving no gap a section fits, or scripts that
/// bank 1 alone cannot hold) is not a size past the limit.
#[test]
fn only_a_size_past_the_fixed_banks_is_past_them() {
    assert_eq!(rom0_size(Some((32_769, true))), Rom0Size::Past(32_769));
    assert_eq!(rom0_size(Some((32_768, true))), Rom0Size::Within(32_768));
    assert_eq!(rom0_size(Some((16_385, true))), Rom0Size::Within(16_385));
    assert_eq!(rom0_size(Some((900, true))), Rom0Size::Within(900));
    assert_eq!(rom0_size(Some((40_000, false))), Rom0Size::AtLeast(40_000));
    assert_eq!(rom0_size(Some((32_768, false))), Rom0Size::PastBank(32_768));
    assert_eq!(rom0_size(None), Rom0Size::Unknown);
}

/// Leaf frERfm: rgbasm gives a section's whole size when it passes its
/// type's 16 KB (`reached 0x5123` for 0x5123 `nop`s, rgbasm 1.0.4), so a
/// section between one bank and ROM0 and bank 1 together has a size to
/// name. It read as "the measuring build gave no size" (the RPG's
/// Battle.main, 20,126 bytes).
#[test]
fn a_section_past_one_bank_but_within_the_fixed_banks_has_its_size() {
    assert_eq!(rom0_size(Some((20_126, false))), Rom0Size::PastBank(20_126));
    assert_eq!(rom0_size(Some((16_385, false))), Rom0Size::PastBank(16_385));
    assert_eq!(rom0_size(Some((16_384, false))), Rom0Size::Unknown);
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rom0-overflow")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// A game of `scenes` scenes, each `steps` adds and waits long.
fn long_game(scenes: usize, steps: usize) -> String {
    let mut s = String::from("game G { target: dmg, edition: 1 }\nvar x: u8 = 0\n");
    for n in 0..scenes {
        s.push_str(&format!("scene S{n} {{\n"));
        for i in 0..steps {
            s.push_str(&format!("  x += {}\n  wait 1\n", i % 7 + 1));
        }
        s.push_str(&format!("  goto S{}\n}}\n", (n + 1) % scenes));
    }
    s.push_str("start S0\n");
    s
}

/// `ldh build --json` of `source` in a scratch folder: exit code and JSON.
fn build(bin: &Path, name: &str, source: &str) -> (Option<i32>, serde_json::Value, PathBuf) {
    let dir = scratch(name);
    fs::write(dir.join("g.ldh"), source).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["build", "g.ldh", "--out", "g.gb", "--json"])
        .current_dir(&dir)
        .env("LDH_GBCLI", bin)
        .output()
        .unwrap();
    let v = serde_json::from_str(String::from_utf8_lossy(&out.stdout).trim()).unwrap();
    (out.status.code(), v, dir)
}

/// Leaf GjOO2A: a game past ROM0 and bank 1 whose sections each fit a
/// bank is no longer refused: `ldh build` banks it (crates/ldh/tests/it/
/// banks.rs). Was `a_game_whose_scenes_together_pass_rom0_is_refused_with_its_size`.
#[test]
fn a_game_whose_scenes_together_pass_rom0_builds_banked() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let (code, v, dir) = build(&bin, "together", &long_game(4, 400));
    assert_eq!(code, Some(0), "{v}");
    let bytes = fs::metadata(dir.join("g.gb")).unwrap().len();
    assert!(bytes > u64::from(FIXED_BYTES), "{bytes}");
}

/// Leaf EugCo6 (patterns.md Errata 298): a banked game whose kernels
/// together pass HRAM's 127 bytes fails its measuring build on an HRAM
/// section, which `ldh build` reported as "a section among them is bigger
/// than one bank". The build's own error stands, naming HRAM. Since the
/// kernels' cold words moved to WRAM (Errata 402) these kernels fit, so
/// the game passes HRAM by `for` walks over a pool too, each keeping its
/// count in an HRAM byte of its own (for_pool.rs).
#[test]
fn a_banked_game_past_hram_reports_hram_not_a_bank() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let walks: String = (0..48).map(|_| "    for d in dots { n += 1 }\n").collect();
    let source = long_game(4, 400).replace(
        "scene S0 {\n",
        &format!(
            "use std.sound\nvar q: u16 = 1000\nvar w: u32 = 70000\nvar f: px = 1.5\nvar n: u8 = 3\n\
             actor Dot 8x8 {{}}\npool dots: Dot[2]\n\
             scene S0 {{\n  voices all\n  every frame {{\n    q = q / (n as u16) + q * (n as u16)\n    \
             w = w * (n as u32)\n    n +%= 1\n    sound.pulse(.one, sound.Tone(), sound.pitch(36))\n\
             {walks}  }}\n  spawn Dot() in dots\n  text \"{{q}} {{f}}\" at (0, 0)\n  cut fade 2 {{ n += 1 }}\n"
        ),
    );
    let (code, v, _) = build(&bin, "hram", &source);
    assert_eq!(code, Some(4), "{v}");
    let msg = v["error"]["message"].as_str().unwrap();
    assert!(msg.contains("(HRAM section)"), "{msg}");
    assert!(!msg.contains("bigger than one bank"), "{msg}");
}

#[test]
fn a_script_too_big_by_itself_is_refused_at_its_line() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let (code, v, _) = build(&bin, "one", &long_game(1, 1400));
    assert_eq!(code, Some(5), "{v}");
    let msg = v["error"]["message"].as_str().unwrap();
    assert!(
        msg.starts_with("g.ldh:3: in S0.main: this code takes at least "),
        "{msg}"
    );
    // Leaf GjOO2A: one script's limit is one bank now, not ROM0 and bank 1.
    assert!(msg.contains("past the 16,384 one bank holds"), "{msg}");
}

/// Leaf frERfm: a script past one bank but within ROM0 and bank 1
/// together is refused at its line with its size, not "the measuring
/// build gave no size".
#[test]
fn a_script_past_one_bank_is_refused_with_its_size() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    // MBC5 (the default) and `rom: 32k` alike: one bank is the backend's
    // limit for a section on both.
    let flat = long_game(1, 700).replace("edition: 1 }", "edition: 1, rom: 32k }");
    for (name, source) in [("past-bank", long_game(1, 700)), ("past-bank-32k", flat)] {
        let (code, v, _) = build(&bin, name, &source);
        assert_eq!(code, Some(5), "{name}: {v}");
        let msg = v["error"]["message"].as_str().unwrap();
        let size = msg
            .strip_prefix("g.ldh:3: in S0.main: this section takes ")
            .and_then(|rest| {
                rest.split(" bytes, past the 16,384 one bank holds: ")
                    .next()
            })
            .unwrap_or_else(|| panic!("{name}: {msg}"));
        let bytes: u32 = size
            .replace(',', "")
            .parse()
            .unwrap_or_else(|_| panic!("{name}: {msg}"));
        assert!((16_385..=32_768).contains(&bytes), "{name}: {msg}");
    }
}

/// One scene holding a pool of `slots` sprite-drawn `Dot`s, twelve live
/// (review rv177's `big_pools(false, n)`).
fn big_pool(slots: u32) -> String {
    let dot =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/it/shot_game/assets/sprites/dot.png");
    format!(
        "game G {{ target: dmg, edition: 1 }}
sprite dot 8x8 from \"{}\" (a)
actor Dot 8x8 sprite dot {{
  loop {{ yield }}
}}
pool dots: Dot[{slots}]
scene Field {{
  for i in 0..12 {{
    spawn Dot(pos: ((i * 12) as px, 40)) in dots
  }}
  loop {{ yield }}
}}
start Field
",
        dot.display()
    )
}

/// Leaf LkHFdo (review rv177, suspected): a pool of 200 slots failed at
/// link, "Unable to place runtime.asm:…:vblank (ROM0 section)", in a
/// harness that ran RGBDS on the emitted assembly directly. `ldh build`
/// refuses it by name: each slot of a group is unrolled in ROM0 (about 41
/// bytes in the group's spawn and 15, 12 and 12 in the scene's lifecycle,
/// its walk and phase 6), so a twin spawning by `repeat 12` builds at 169 slots and is
/// refused at 170 (a sweep of 160 to 176, each one or the other). A pool of
/// twelve still builds.
#[test]
fn a_pool_past_rom0s_room_is_d_rom_overflow_naming_its_spawn() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let (code, v, dir) = build(&bin, "pool200", &big_pool(200));
    assert_eq!(code, Some(4), "{v}");
    assert_eq!(v["error"]["code"], "build_failed", "{v}");
    let msg = v["error"]["message"].as_str().unwrap();
    assert!(
        msg.starts_with("g.ldh:1:1: D-ROM-OVERFLOW: bank 0 overflows by "),
        "{msg}"
    );
    assert!(msg.contains("g.ldh:3:dots spawn ("), "{msg}");
    assert!(!dir.join("g.gb").exists());
    let (code, v, _) = build(&bin, "pool12", &big_pool(12));
    assert_eq!(code, Some(0), "{v}");
}

/// Leaf zirPjv: `ldh budget` of a game the plan refuses prints the figure
/// instead of only an error: the bank, its bytes against the 16,384 and the
/// largest contents, with exit 1 as any bank over its limit has; `--json`
/// carries them as `rom_over`; and the build's remedy says what the figure
/// counts.
#[test]
fn a_budget_of_a_game_past_rom0_prints_the_figure() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("budget-pool200");
    fs::write(dir.join("g.ldh"), big_pool(200)).unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_ldh"))
            .args(args)
            .current_dir(&dir)
            .env("LDH_GBCLI", &bin)
            .output()
            .unwrap()
    };
    let out = run(&["budget", "g.ldh"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(text.starts_with("rom over: bank 0 would hold "), "{text}");
    assert!(text.contains(" of its 16,384 bytes"), "{text}");
    assert!(text.contains("g.ldh:3:dots spawn"), "{text}");
    assert!(text.contains("padding of aligned sections"), "{text}");
    let out = run(&["budget", "g.ldh", "--json"]);
    let v: serde_json::Value =
        serde_json::from_str(String::from_utf8_lossy(&out.stdout).trim()).unwrap();
    assert_eq!(out.status.code(), Some(1), "{v}");
    assert_eq!(v["result"]["rom_over"]["bank"], 0, "{v}");
    assert!(v["result"]["rom_over"]["over"].as_u64().unwrap() > 0, "{v}");
    assert_eq!(v["result"]["over"], true, "{v}");
    // `build` still refuses with the error, whose remedy names the padding
    // and the headroom the figure includes.
    let out = run(&["build", "g.ldh", "--out", "g.gb"]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(4), "{err}");
    assert!(err.contains("padding of aligned sections"), "{err}");
    assert!(err.contains("256 bytes of headroom"), "{err}");
    assert!(err.contains("ldh budget"), "{err}");
}
