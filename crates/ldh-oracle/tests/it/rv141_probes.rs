//! Review rv141's probes of commit 3d199c32 (the write queue's cheaper
//! appends: `hRoom`, QAppendTile, TextU8 by fixed steps, MapSetTile
//! keeping the descriptor). Each asserts what the language requires, so a
//! red probe is a finding. The green ones pin what the oracle's other
//! cases do not reach: the whole ldh-oracle suite stayed green with
//! QTickBegin's room to the end two bytes too large, which the first
//! probe's cells catch. The ones that were red, older than 3d199c32
//! (each red on its parent's queue.asm and maps.asm too), are green since
//! leaves xuQDza (F1) and BO2BZy (F2).

use crate::rv114_probes::{must_agree, ticks};
use crate::text_cells::cell_differences;

/// A `len`-glyph run of the alphabet, starting at `from`.
fn letters(from: usize, len: usize) -> String {
    (0..len)
        .map(|i| char::from(b'A' + ((from + i) % 26) as u8))
        .collect()
}

/// `hRoom`'s bound with the tail past the head: QTickBegin's room to the
/// queue's end keeps the two bytes the next record's WrapRec may need
/// (QFits; review rv121 F3), and the fast path in QReserve trusts it.
///
/// Tick 1 (the queue empty, so it starts over) queues a header and seven
/// 128-glyph entries, 4 + 7 × 136 = 956 bytes; its drain applies the
/// header and the first entry (8 + 133 of B = 170) and leaves the head at
/// byte 140, a backlog that stays. Tick 2 starts with the tail at 956, so
/// its room is 1,022 − 956 = 66; its first text, 56 glyphs, wants
/// 4 + 8 + 56 = 68, two bytes more, so it must go through QFits and wrap.
/// A room two bytes too large lets that record end at `QUEUE_END`, and the
/// next text's WrapRec lands on `wTextBuf`'s first two glyphs, the `QZ`
/// that text has just copied there.
fn room_at_the_end() -> String {
    let mut s = String::from(
        "game R141Room { target: dmg, edition: 1 }\nscene Main allow tear {\n  wait 1\n",
    );
    for k in 0..7 {
        s += &format!("  text \"{}\" at (0, {})\n", letters(k, 128), 4 * k);
    }
    s += "  wait 1\n";
    s += &format!("  text \"{}\" at (0, 28)\n", letters(7, 56));
    s += "  text \"QZ0\" at (1, 1)\n  loop { yield }\n}\nstart Main\n";
    s
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv141_a_tick_room_two_bytes_short_of_the_end_wraps() {
    let Some(differ) = cell_differences("r141-room", &room_at_the_end(), 12) else {
        return;
    };
    assert!(differ.is_empty(), "{}", differ.join("\n"));
}

#[test]
fn rv141_a_tick_room_two_bytes_short_of_the_end_agrees() {
    must_agree("r141room", &room_at_the_end(), &ticks(12));
}

/// TextU8's fixed steps (hundreds 0 to 2; tens by 50, 20, 20, 10) at each
/// edge the brief names, drawn: rv119's holes case compares charges only.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv141_u8_holes_show_their_digits() {
    let src = r#"game R141Digits { target: dmg, edition: 1 }
var v0: u8 = 0
var v9: u8 = 9
var v10: u8 = 10
var v49: u8 = 49
var v50: u8 = 50
var v99: u8 = 99
var v100: u8 = 100
var v199: u8 = 199
var v200: u8 = 200
var v255: u8 = 255
var v69: u8 = 69
var v170: u8 = 170
scene Main {
  wait 1
  text "A{v0} B{v9} C{v10}" at (0, 0)
  text "D{v49} E{v50} F{v99}" at (0, 2)
  text "G{v100} H{v199}" at (0, 4)
  text "I{v200} J{v255}" at (0, 6)
  text "K{v69} L{v170}" at (0, 8)
  text "{v255}{v0}{v100}" at (0, 10)
  loop { yield }
}
start Main
"#;
    let Some(differ) = cell_differences("r141-digits", src, 4) else {
        return;
    };
    assert!(differ.is_empty(), "{}", differ.join("\n"));
}

/// MapSetTile on a `cell 16` map, the shape its new descriptor walk did
/// not have a case for: the lowering accepts a `settile` on any named
/// `ram` map a scene shows (ldh-lower maps.rs ▸ settile), and a `cell 16`
/// map's cell is two tiles by two, kind k showing first + 4k onward
/// (maps.asm ▸ MapPictureRow16), while MapSetTile queues one byte at
/// origin + 32 cy + cx, first + k, as for `cell 8`. The interpreter
/// queues two 2-byte entries a cell (ldh-interp assets.rs ▸ queue_cell),
/// 14 a cell against the ROM's 6, so twelve in one tick make a group of
/// 8 + 168 = 176 over B = 170 on the interpreter (a backlog of 6) and 80
/// on the ROM. Pre-existing: the code before 3d199c32 queued the same one
/// byte (MapSetTile never read the map's cell size).
const CELL16_SETTILE: &str = r#"game R141Cell16 { target: dmg, edition: 1 }
tiles t (empty, coin)
map lv cell 16 ram legend { '.': empty, 'o': coin } """
........
.o......
"""
var n: u8 = 0
var c21: bool = false
var c11: bool = true
scene Level allow tear {
  map lv
  every frame {
    n += 1
    if n == 2 {
      settile(lv, 0, 0, t.coin)
      settile(lv, 1, 0, t.coin)
      settile(lv, 2, 0, t.coin)
      settile(lv, 3, 0, t.coin)
      settile(lv, 4, 0, t.coin)
      settile(lv, 5, 0, t.coin)
      settile(lv, 6, 0, t.coin)
      settile(lv, 7, 0, t.coin)
      settile(lv, 0, 1, t.coin)
      settile(lv, 2, 1, t.coin)
      settile(lv, 3, 1, t.coin)
      settile(lv, 4, 1, t.coin)
    }
    if n == 3 { settile(lv, 1, 1, t.empty) }
    c21 = tile_at(lv, 2, 1) == t.coin
    c11 = tile_at(lv, 1, 1) == t.coin
  }
}
start Level
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv141_settile_on_a_cell16_map_agrees() {
    must_agree("r141cell16", CELL16_SETTILE, &ticks(8));
}

/// Not 3d199c32's, but the "stale figure across a frame wait" the brief
/// asks after, one level up: with a HUD, the STAT interrupt at the split
/// line also wakes MainLoop's `halt`. A tick that overruns a frame lets
/// that VBlank set `hTickReady`; its frame is published after, and if the
/// tick ends before the next split line, the STAT wake finds `hTickReady`
/// still set and starts the next tick before any VBlank has taken the
/// published frame (runtime.asm ▸ MainLoop). QTickBegin then sees
/// `hDrainCount` 0, starts the queue over at its first byte under the
/// unconsumed records, and Publish overwrites `hCommitCount`. Each tick
/// here busy-waits a little longer than the last, so some tick ends in
/// that window, and each writes two short texts. On 9d559b30 tick 25
/// starts at line 7 (the split's LYC) with `hFrameReady` 1, `hCommitCount`
/// 3 and `hDrainCount` 0 (`gbcli run --until "pc == MainLoop.tick &&
/// [hFrameReady] == 1"`), and by tick 27 the CPU runs past the code's end;
/// the control without a HUD agrees.
fn lagging(hud: &str) -> String {
    r#"game R141Lag { target: dmg, edition: 1 }
var n: u8 = 0
var i: u16 = 0
var lim: u16 = 0
scene S allow tear {
HUD
  text "ABCDEFGHIJKLMNOPQRST" at (0, 2) on bg
  text "UVWXYZABCDEFGHIJKLMN" at (0, 3) on bg
  loop {
    n += 1
    lim += 12
    i = 0
    while i < lim max 4000 { i += 1 }
    text "N{n}" at (0, 5) on bg
    text "M{n}" at (0, 6) on bg
    yield
  }
}
start S
"#
    .replace("HUD", hud)
}

fn lagging_hud() -> String {
    lagging("  hud top 1")
}

/// The control: the same program without a HUD, whose `halt` only a
/// VBlank wakes.
#[test]
#[ignore = "pre-release: about 0.8 s alone, the control without a HUD; rv141_a_lagging_tick_with_a_hud_agrees stays warm"]
fn prerelease_rv141_a_lagging_tick_without_a_hud_agrees() {
    must_agree("r141lagnohud", &lagging(""), &ticks(120));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv141_a_lagging_tick_with_a_hud_agrees() {
    must_agree("r141lag", &lagging_hud(), &ticks(120));
}

#[test]
#[ignore = "pre-release: about 0.8 s alone; rv141_a_lagging_tick_with_a_hud_agrees and hud_lag.rs stay warm"]
fn prerelease_rv141_a_lagging_tick_with_a_hud_draws_what_the_interpreter_draws() {
    let Some(differ) = cell_differences("r141-lag", &lagging_hud(), 120) else {
        return;
    };
    assert!(differ.is_empty(), "{}", differ.join("\n"));
}
