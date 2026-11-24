//! Leaf ce0yMA (06 ▸ Memory layout, Revision 1430): a program with a
//! `song` reserves hUGEDriver's WRAM in its layout, as the memory symbol
//! `lir::Song::DRIVER_WRAM`, past the state and before the kernels' words,
//! never across WRAMX's first byte, so the driver's section is pinned
//! there (ldh-gb hugedriver.rs) and the linker never has to find a gap
//! for it; a program whose state leaves the driver no room is refused as
//! an overrun at its first `song`.

use ldh_ir::lir::{self, Kernel, Song};
use ldh_lower::LowerError;

use crate::support::lower_text;

/// `S` counting a `var`, with `head` above it.
fn with(head: &str) -> Result<lir::Program, LowerError> {
    lower_text(
        "p",
        &format!(
            "game P {{ target: dmg, edition: 1 }}\n{head}var n: u8 = 0\n\
             scene S {{\n  loop {{\n    n +%= 1\n    yield\n  }}\n}}\nstart S\n"
        ),
    )
}

fn reserve(p: &lir::Program) -> Option<&lir::Symbol> {
    p.memory.symbol(Song::DRIVER_WRAM)
}

fn is_kernel_word(name: &str) -> bool {
    Kernel::ALL
        .iter()
        .any(|k| k.words().iter().any(|(w, _)| *w == name))
}

#[test]
fn a_song_reserves_the_drivers_wram_past_the_state_before_the_kernels_words() {
    let p = with("song tune\n").unwrap_or_else(|e| panic!("{e}"));
    let r = reserve(&p).expect("a reserve for the driver");
    assert_eq!(r.bytes, Song::DRIVER_WRAM_BYTES);
    let end = u32::from(r.address) + u32::from(r.bytes);
    let state_end = p
        .memory
        .symbols
        .iter()
        .filter(|s| s.name != Song::DRIVER_WRAM && !is_kernel_word(&s.name))
        .map(|s| u32::from(s.address) + u32::from(s.bytes))
        .max()
        .unwrap();
    assert!(
        u32::from(r.address) >= state_end,
        "{r:?} is inside the state"
    );
    let first_kernel_word = p
        .memory
        .symbols
        .iter()
        .filter(|s| is_kernel_word(&s.name))
        .map(|s| u32::from(s.address))
        .min()
        .expect("the music kernel's words");
    assert!(end <= first_kernel_word, "{r:?} is past the kernels' words");
    assert!(
        end <= u32::from(p.memory.end),
        "{r:?} is past the memory's end"
    );
}

#[test]
fn a_program_with_no_song_reserves_nothing() {
    let p = with("").unwrap_or_else(|e| panic!("{e}"));
    assert!(reserve(&p).is_none(), "{:?}", reserve(&p));
}

/// Whatever the state before it, the reserve keeps to one side of WRAMX's
/// first byte, where ldh-gb splits WRAM0 from WRAMX.
#[test]
fn the_reserve_never_crosses_wramxs_first_byte() {
    let mut sides = [false; 2];
    // Past 3,840 bytes the array itself crosses WRAMX's first byte, moves
    // past it and overruns WRAM.
    for pad in (3500..3840).step_by(7) {
        let head = format!("song tune\nvar big: u8[{pad}] = [for i in 0..{pad}: 0]\n");
        let p = with(&head).unwrap_or_else(|e| panic!("pad {pad}: {e}"));
        let r = reserve(&p).unwrap_or_else(|| panic!("pad {pad}: no reserve"));
        let (start, last) = (r.address, r.address + r.bytes - 1);
        assert_eq!(start < 0xD000, last < 0xD000, "pad {pad}: {r:?}");
        sides[usize::from(start >= 0xD000)] = true;
    }
    assert_eq!(sides, [true, true], "both sides of WRAMX are met");
}

/// The most of `n` bytes of state, in two arrays (one never crosses
/// WRAMX's first byte), for which `fits` holds.
fn most(fits: &dyn Fn(u32) -> bool) -> u32 {
    let (mut lo, mut hi) = (1, 4096);
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if fits(mid) { lo = mid } else { hi = mid }
    }
    lo
}

fn arrays(song: bool, low: u32, high: u32) -> Result<lir::Program, LowerError> {
    let song = if song { "song tune\n" } else { "" };
    with(&format!(
        "{song}var low: u8[{low}] = [for i in 0..{low}: 0]\n\
         var high: u8[{high}] = [for i in 0..{high}: 0]\n"
    ))
}

/// The most state a program with no song lowers with leaves the driver
/// too little room: with a song it is refused as an overrun at the song,
/// not left for the linker to fail on; with a song and 200 bytes less
/// state it lowers.
#[test]
fn a_song_whose_driver_leaves_the_state_no_room_is_refused_at_the_song() {
    let low = most(&|n| arrays(false, n, 1).is_ok());
    let high = most(&|n| arrays(false, low, n).is_ok());
    match arrays(true, low, high) {
        Err(LowerError::Overrun(o)) => {
            let (what, at) = (&o.what, &o.at);
            assert!(what.contains("music driver"), "{what}");
            assert!(what.contains("overrun WRAM"), "{what}");
            assert!(at.ends_with("p.ldh:2"), "the song's line: {at}");
        }
        other => panic!("{:?}", other.map(|p| reserve(&p).cloned())),
    }
    let p = arrays(true, low, high - 200).unwrap_or_else(|e| panic!("{e}"));
    assert!(reserve(&p).is_some());
}
