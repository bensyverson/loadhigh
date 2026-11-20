//! Review rv164's probes of `ldh budget`'s map reading (3083f1cb).

use ldh_gb::{map_summary, map_use};

/// rgblink 1.0.4 writes `TOTAL EMPTY: $%04hx byte%s` (strings of the
/// installed binary), so one free byte reads `$0001 byte`, which
/// map_use's `strip_suffix(" bytes")` misses (crates/ldh-gb/src/budget.rs
/// line 198); the bank then falls back to `used.max(16 KB)`. A flat
/// `rom: 32k` link's ROM0 with one byte free is reported as 32,767 bytes
/// of capacity, not 32,768.
const ONE_FREE: &str = "SUMMARY:
\tROM0: 32767 bytes used / 1 free
\tWRAM0: 20 bytes used / 4076 free
\tHRAM: 1 byte used / 126 free

ROM0 bank #0:
\tSECTION: $0000-$7ffe ($7fff bytes) [\"g.ldh:1:start-up\"]
\tEMPTY: $7fff-$7fff ($0001 byte)
\tTOTAL EMPTY: $0001 byte
WRAM0 bank #0:
\tSECTION: $c000-$c013 ($0014 bytes) [\"g.ldh:1:state\"]
\tTOTAL EMPTY: $0fec bytes
HRAM bank #0:
\tSECTION: $ff80-$ff80 ($0001 byte) [\"runtime.asm:66:hram\"]
\tTOTAL EMPTY: $007e bytes
";

#[test]
#[ignore = "rv164 red probe: a bank with one free byte (`$0001 byte`) loses its capacity"]
fn rv164_one_free_byte_keeps_the_banks_capacity() {
    let u = map_use(ONE_FREE, 8192, 127).expect("a ROM bank");
    assert_eq!(u.rom[0].used, 32767);
    assert_eq!(u.rom[0].capacity, 32768, "{:?}", u.rom[0]);
}

/// The same singular in the SUMMARY (`%u byte%s used`): a region with one
/// byte used is missing from map_summary, the figure the tests check the
/// budget against.
#[test]
#[ignore = "rv164 red probe: map_summary drops a region with `1 byte used`"]
fn rv164_summary_reads_one_byte_used() {
    let s = map_summary(ONE_FREE);
    assert_eq!(s.get("HRAM"), Some(&1), "{s:?}");
}
