//! Byte-identity of the emitted assembly (leaf dMGUoZ): a hash of every
//! fixture program's and example game's emitted text, frozen from main
//! before the register tracker and the peephole pass moved onto typed
//! instructions (data/emitted-asm-hashes.txt), which a refactor of them
//! must reproduce. A hash says only that something changed; to see what,
//! diff `cargo run -p ldh --example emit_asm` against main's.
//!
//! The file is written, not read, with `LDH_FREEZE_ASM_HASHES=<path>` set:
//! run it on the commit whose output is the reference. Set `LDH_GBCLI` too:
//! without it the example games are skipped and the write loses them.
//! Anything that changes the emitted text on purpose re-freezes it and
//! says so. Leaf
//! g1BPEM re-froze it with the tracker's forward solver on (14 of the 71
//! programs changed); with Switches::DEFAULT set to the meet alone every
//! hash was main's. Leaf RzIs6l re-froze three (plat.ldh plain and marked,
//! examples/platformer): the platformer's `move_y` no longer falls back
//! to loops off, so two loads of `[$C191]` read C instead.
//! Leaf U5nNAn re-froze eight (plat.ldh plain, marked and measuring, and
//! examples haiku-platformer, platformer, rpg, scroller and shmup):
//! ldh-opt's results.rs writes a routine's result where its one caller
//! copies it and builds a returned local in place (std.platformer's
//! `touch` and `step`, scroller's `control`, rpg's `build_order` and
//! `living_party_count`, std.sound's `pulse` and `period_at`); every
//! changed program got shorter.
//! Leaf mvgVEu re-froze it with step 4.2's selection
//! rules on (35 of 71 changed: every example game and seven fixture
//! programs); with those five switches off every hash was the one before.
//! Leaf Ed4VPL re-froze 16 (plat.ldh's three forms and every example
//! game but adventure; music is in neither corpus): a store to hT0..hWide
//! no way on reads is deleted (ldh-gb sm83/temps.rs), and no other line
//! changes.
//! Leaf Y0tol5 re-froze it with step 4.5's jump rewrites on (all 71
//! changed: every program has an `if` or a jump in reach of its label);
//! with `layout`, `thread` and `relax` off every hash was the one before
//! (steps 4.3 and 4.4 on).
//! Leaf hcT1Nr re-froze 19 (plat.ldh's and pong.ldh's three forms, and
//! every example game but adventure): with `temps_die_at_exits` no
//! temporary is live at a return (sm83/temps.rs), so a store to one no
//! way on reads before a `ret` is deleted; the other changed lines are a
//! `jp` relaxed to `jr` and a `jr` the layout drops where a store's
//! deletion moved them. With the switch off every hash was the one before.
//! Leaf `pacer` re-froze 20 (plat.ldh's and pong.ldh's three forms, and
//! every example game): the queue's constants gain `PART_CHARGE` and
//! `PARTS_LIMIT`, two `DEF` lines, 52 bytes of text each (04 §7 ▸ Sprite
//! parts, Revision 1964). No example game has a parted sprite, so the
//! parts code itself changed no game's hash.
//! Review rv-save re-froze the five that save (adventure, haiku-rogue,
//! paint, rogue, rpg): saves.asm's SavWord and SavSkip page correctly at a
//! save-RAM bank's end, and a restored text's pad is skipped, not written.
//! Leaves RI4cLy, eG1xAn and Sioh0s re-froze it together: the object
//! table's loop, computed and block copies, and the part stream's forced
//! frame (runtime.asm is every program's text, so all changed).
//! Leaves 0NnAAF and xIvSHR re-froze 15 (plat.ldh's three forms and every
//! example game but adventure, haiku-shmup and paint): ldh-opt's across.rs
//! reads private copies and button bools in place across blocks.
//! Issue i4LhNK re-froze it: the two streams share starve.asm's frame, and
//! SeamTick marks the map draw landed before it tests the tiles (all
//! changed again, runtime.asm's call being renamed in its text).
//! Review rvlow's finding re-froze pong.ldh's three forms and the pong,
//! rogue and rpg examples: a `guard let` of a reference keeps its binder's
//! temporary for the rest of its block. The rpg line, and part of rogue's,
//! had already moved before that change, unnoticed because the commit hook
//! leaves LDH_GBCLI unset.
//! The header title re-froze it (all 71 changed): a `DEF CART_TITLE` line,
//! and runtime.asm's header writing it at `$0134`; sixteen built ROMs
//! differed only there and in their checksums.
//! Review rvguard re-froze pong.ldh's three forms and the pong and rogue
//! examples: past a `guard let`, only its binder's temporaries are held,
//! and a spawn's holds none.
//! Leaf 56aLhQ re-froze the programs with maps (plat.ldh's three forms and
//! eight examples): maps.asm's text gained two `IF DEF(MAP_HIDE)` blocks,
//! 216 bytes of it, which none of them defines; with HEAD's maps.asm every
//! hash was the one before.
//! Banking the sprite tiles re-froze every example game but adventure (12):
//! sprites.asm's text gained two `IF DEF(SPRITE_TILES_BANKED)` blocks, 212
//! bytes of it, which none of them defines. racer's one map flags section
//! is also renamed `map flags zero`, the page maps with no tileprops share.

use crate::asm_corpus::{example_games, fixture_programs, root};

/// FNV-1a, 64 bits: enough to notice any change, and no dependency.
fn fnv(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn hashes(programs: &[(String, String)]) -> Vec<String> {
    programs
        .iter()
        .map(|(name, asm)| format!("{:016x} {:>8} {name}", fnv(asm), asm.len()))
        .collect()
}

fn frozen() -> Vec<String> {
    let text =
        std::fs::read_to_string(root().join("crates/ldh/tests/it/data/emitted-asm-hashes.txt"))
            .expect("the frozen hashes");
    text.lines().map(str::to_owned).collect()
}

#[test]
fn every_fixture_programs_emitted_asm_is_what_main_emitted() {
    let now = hashes(fixture_programs());
    if let Some(path) = std::env::var_os("LDH_FREEZE_ASM_HASHES") {
        let mut all = now.clone();
        all.extend(hashes(example_games()));
        std::fs::write(path, all.join("\n") + "\n").expect("writing the hashes");
        return;
    }
    let frozen = frozen();
    for line in &now {
        assert!(frozen.contains(line), "changed or new: {line}");
    }
}

#[test]
fn every_example_games_emitted_asm_is_what_main_emitted() {
    let now = hashes(example_games());
    if now.is_empty() || std::env::var_os("LDH_FREEZE_ASM_HASHES").is_some() {
        return;
    }
    let frozen = frozen();
    for line in &now {
        assert!(frozen.contains(line), "changed or new: {line}");
    }
}
