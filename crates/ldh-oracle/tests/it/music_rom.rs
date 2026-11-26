//! Leaf EugCo6: the constructs the music app needs on the ROM, each in
//! the general form the app meets it in, built through gbcli and compared
//! with the interpreter tick by tick. Names carry the `mus-` prefix:
//! must_agree's work folder is shared by name.

use crate::rv114_probes::{must_agree, ticks};

/// Constant arrays of records at a computed index (patterns.md Errata
/// 297): a top-level `let` laid out in ROM as its leaves, the value cursor
/// pointed at it and the index moving it on, as for a table's rows. A
/// whole element copied into a `var`'s element at a computed index (the
/// music app's `piece.insts[r] = CAST[FIRST[r] + …]`), an element's field,
/// an array inside the element at a second computed index, an array
/// inside a constant record, a two-dimensional constant, a read in a
/// `fn`, an element passed as a record argument, and a 16-bit leaf beside
/// nested record defaults.
const CONSTS: &str = r#"game ConstRecordArrays { target: dmg, edition: 1 }
record Env { level: u8 = 15, pace: u8 = 0 }
record Inst { env: Env = Env(), low: u8 = 24, kit: u8[3] = [1, 2, 3], gain: u16 = 300 }
record Bank { name: u8 = 0, rows: Inst[2] }
let FIRST: u8[3] = [0, 2, 3]
let CAST: Inst[5] = [
  Inst(env: Env(level: 3, pace: 1), low: 48),
  Inst(kit: [7, 8, 9], gain: 1000),
  Inst(env: Env(pace: 5)),
  Inst(low: 0, gain: 65535),
  Inst(env: Env(level: 1, pace: 2), kit: [4, 5, 6], gain: 258),
]
let BANK: Bank = Bank(name: 9, rows: [Inst(low: 11), Inst(low: 22, kit: [30, 31, 32])])
let GRID: u8[3][2] = [[1, 2], [3, 4], [5, 6]]
var insts: Inst[3]
var t: u8 = 0
var low: u8 = 0
var level: u8 = 0
var kit: u8 = 0
var gain: u16 = 0
var banked: u8 = 0
var via: u8 = 0
var copied: u8 = 0
var cell: u8 = 0
var passed: u8 = 0
fn low_of(i: Inst) -> u8 {
  return i.low +% i.kit[1]
}
fn pace_of(k: u8) -> u8 {
  return CAST[k % 5].env.pace
}
scene S {
  every frame {
    let r = t % 3
    insts[r] = CAST[FIRST[r] + min(t % 4, 1)]
    copied = insts[r].low +% insts[(r + 1) % 3].kit[2]
    low = CAST[t % 5].low
    level = CAST[(t + 2) % 5].env.level
    kit = CAST[t % 5].kit[(t / 5) % 3]
    gain = CAST[(t + 1) % 5].gain
    banked = BANK.rows[t % 2].kit[t % 3] +% BANK.rows[(t + 1) % 2].low
    via = pace_of(t)
    cell = GRID[t % 3][(t / 3) % 2]
    passed = low_of(CAST[(t + 3) % 5])
    t += 1
  }
  loop { yield }
}
start S
"#;

#[test]
fn constant_arrays_of_records_at_a_computed_index_agree_with_the_interpreter() {
    must_agree("mus-const-records", CONSTS, &ticks(24));
}

/// A banked game that reaches the runtime words the music app keeps in
/// HRAM (127 bytes; patterns.md Errata 298): parted sprites (banked by
/// their stores), the sound latch, saves, a seamless fade, a stored text,
/// division, multiplication, four-byte arithmetic and the bank words. The
/// music app's measuring build failed to link on `Unable to place
/// "mul.asm:6:multiplication words" (HRAM section)`, 133 bytes in all,
/// which `ldh build` reported as a section bigger than a bank. Its
/// measuring and banked builds link. (A `cut` added 15 bytes more, past
/// HRAM again, until the words no hot path leans on moved to WRAM: Errata
/// 402; crates/ldh/tests/it/hram_kernels.rs.)
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_banked_game_reaching_the_music_apps_hram_words_links() {
    let Some(bin) = crate::support::gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let src = crate::parts_banks::source()
        .replace(
            "game G { target: dmg, edition: 1 }\n",
            "game G { target: dmg, edition: 1, sram: 8192 }\nuse std.sound\n\
             var best: u8 = 1 saved\nvar q: u16 = 1000\nvar w: u32 = 70000\nvar n: u8 = 3\n\
             let NAMES: text[2] = [\"AB\", \"CD\"]\nproc keep() { save(0) }\n",
        )
        .replace(
            "scene S {\n",
            "scene S {\n  voices all\n  every frame {\n    q = q / (n as u16) + q * (n as u16)\n    w = w * (n as u32)\n    n +%= 1\n    best +%= 1\n    sound.pulse(.one, sound.Tone(), sound.pitch(36))\n  }\n  text \"{NAMES[n % 2]}\" at (0, 0)\n  on press a { goto S seamless fade 4 }\n  keep()\n",
        );
    let parses = Box::leak(Box::new(vec![ldh_syntax::check("m.ldh", &src)]));
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    let checked = ldh_check::check(parses);
    let typed = checked.runnable().expect("checks");
    let work = crate::support::workdir("mus-hram", "all");
    let plan = ldh_assets::plan(typed, std::path::Path::new("."));
    let converted = ldh_assets::convert(&bin, &plan, &work.join("art")).expect("art converts");
    let parts = ldh_assets::parts::parts(typed, &converted).expect("composes");
    let sheets = ldh_assets::sheets(typed, &converted, &parts);
    let lir = crate::built_roms::optimized(
        ldh_lower::lower_with_parts(&checked, &sheets, &parts).expect("lowers"),
    );
    let measuring = ldh_gb::emit_measuring(&lir).expect("measuring assembly");
    for word in ["hSndLatch", "hMulA", "hDivN", "hCurBank", "hFadeWay"] {
        assert!(measuring.asm.contains(&format!("{word}::")), "no {word}");
    }
    // The save routines' words are WRAM's, placed by the lowering (Errata
    // 298), and four-byte arithmetic's and the stored text's too (Errata 402).
    for word in ["wSavWords", "wM32A", "wTextEnd"] {
        assert!(
            measuring.asm.contains(&format!("hardware layer {word}\"")),
            "no {word}"
        );
    }
    crate::banks_rom::build_banked(&bin, &work, "all", &lir).expect("RGBDS");
}
