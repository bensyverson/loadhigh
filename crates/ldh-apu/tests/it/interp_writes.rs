//! The model accepts exactly the writes the interpreter publishes: for each
//! fixture program, the `(address, value)` pairs of the trace's `sound` field
//! equal, in order, the sound-register writes the ROM made (the log gbcli
//! recorded), and every one is an address the model decodes.

use std::fs;
use std::path::PathBuf;

use ldh_apu::ROM_INIT_WRITES;
use ldh_ir::Input;

use crate::oracle::load;

fn source(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/apu")
        .join(format!("{name}.ldh"));
    fs::read_to_string(path).expect("the fixture program")
}

/// Every write the interpreter's sound step publishes over `ticks` ticks.
fn published(name: &str, ticks: u32) -> Vec<(u16, u8)> {
    let parse = ldh_syntax::check(&format!("{name}.ldh"), &source(name));
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let files = [parse];
    let checked = ldh_check::check(&files);
    let input = Input {
        ticks,
        keys: Vec::new(),
        pokes: Vec::new(),
    };
    ldh_interp::trace(&checked, &input)
        .expect("the interpreter runs it")
        .iter()
        .filter_map(|r| r.sound.clone())
        .flatten()
        .collect()
}

#[test]
fn the_interpreters_writes_are_the_roms_writes_in_order() {
    for name in ["pulse", "noise", "wave"] {
        let rom: Vec<(u16, u8)> = load(name)
            .writes
            .iter()
            .map(|w| (w.address, w.value))
            .collect();
        // The fixtures run 100 frames; the program's first tick is frame ~11.
        // The ROM's own init sets the mixer before the first tick, and the
        // interpreter does not publish those two writes: a host sends them.
        let interp = [ROM_INIT_WRITES.to_vec(), published(name, 90)].concat();
        assert_eq!(interp, rom, "{name}");
    }
}

#[test]
fn every_published_address_is_a_sound_register_or_wave_ram() {
    for name in ["pulse", "noise", "wave"] {
        for (address, _) in published(name, 90) {
            assert!(
                (0xFF10..=0xFF26).contains(&address) || (0xFF30..=0xFF3F).contains(&address),
                "{name}: {address:#06x}"
            );
        }
    }
}
