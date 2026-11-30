//! Leaf 3H14Tr: a scene start zeroes its memory and copies its `ram` map
//! four bytes a pass in two ROM0 routines (scene_start.asm), where each
//! scene had a loop of its own counting in `BC`, 11 and 13 M-cycles a
//! byte (about 11,000 M of a `goto` tick in the music app). The assembly
//! is checked to cover exactly the bytes, and two scenes that trade places
//! are held to the interpreter: a clear past 1 KB (more than 256 passes),
//! a map whose cells are not a multiple of four, and pools whose slots the
//! next scene's cover.

use crate::built_roms::lowered;
use crate::rv114_probes::{must_agree, ticks};

/// `BIG`'s clear is past 1,024 bytes; its map is 21 x 19, 399 cells (three
/// past a multiple of four). `SMALL` has a 20 x 18 map and a pool over the
/// bytes `BIG` filled.
fn source() -> String {
    let big = vec![".".repeat(20) + "#"; 19].join("\n");
    let small = vec![".".repeat(19) + "#"; 18].join("\n");
    format!(
        r##"game SceneStarts {{ target: dmg, edition: 1 }}
tiles pen (blank, solid)
map big cell 8 ram legend {{ '.': blank, '#': solid }} """
{big}
"""
map small cell 8 ram legend {{ '.': blank, '#': solid }} """
{small}
"""
actor Box 8x8 {{
  n: u8 = 7
  wide: u8[24] = [for i in 0..24: 3]
  every frame {{
    n = n +% 1
    wide[n & 15] = n
  }}
}}
pool boxes: Box[44]
pool others: Box[9]
var t: u8 = 0
var seen: u16 = 0
var sum: u16 = 0
scene BIG {{
  map big
  pad: u8[123]
  at: u8 = 0
  every frame {{
    pad[at & 63] = pad[at & 63] +% 1
    pad[122] = 200
    at = at +% 37
    seen = boxes.count
    sum = pad[3] as u16 + pad[40] as u16 + pad[122] as u16
    settile(big, t & 15, t & 7, pen.solid)
    t = t +% 1
    if (t & 7) == 7 {{ goto SMALL }}
  }}
  loop {{
    spawn Box(pos: (0, 0)) in boxes
    wait 2
  }}
}}
scene SMALL {{
  map small
  more: u8 = 9
  every frame {{
    seen = others.count
    settile(small, t & 15, t & 7, pen.blank)
    t = t +% 1
    if (t & 7) == 3 {{ goto BIG }}
  }}
  loop {{
    spawn Box(pos: (8, 8)) in others
    wait 3
  }}
}}
start BIG
"##
    )
}

#[test]
fn a_scene_start_covers_exactly_its_bytes_four_a_pass() {
    let source = source();
    let parses = [ldh_syntax::check("scenestarts", &source)];
    let checked = ldh_check::check(&parses);
    let program = ldh_lower::lower(&checked).expect("it lowers");
    let asm = lowered("scenestarts", &source).expect("emits").1;
    for (si, scene) in program.scenes.iter().enumerate() {
        let at = asm
            .find(&format!("\nSceneStart_{si}:"))
            .expect("a scene start");
        let body = &asm[at..];
        let body = &body[..body.find("\n\tret\n").expect("its end")];
        assert!(
            !body.contains("dec bc"),
            "scene {si} still counts in BC:\n{body}"
        );
        for (routine, want) in [
            ("ZeroQuads", usize::from(scene.clear_len)),
            ("CopyQuads", if si == 0 { 399 } else { 360 }),
        ] {
            assert_eq!(
                covered(body, routine),
                want,
                "scene {si}, {routine}:\n{body}"
            );
        }
    }
    assert!(
        program.scenes[0].clear_len > 1024,
        "the clear is too short: {}",
        program.scenes[0].clear_len
    );
}

/// The bytes `body` hands `routine`: four a pass of each `ld b, N` before
/// a call of it (0 is 256), and the single bytes after the last one.
fn covered(body: &str, routine: &str) -> usize {
    let lines: Vec<&str> = body.lines().map(str::trim).collect();
    let call = format!("call {routine}");
    let mut bytes = 0;
    let mut last = None;
    for (i, line) in lines.iter().enumerate() {
        if *line == call {
            let n = lines[i - 1].strip_prefix("ld b, ").expect("a count in B");
            let n: usize = match n.strip_prefix('$') {
                Some(hex) => usize::from_str_radix(hex, 16).unwrap(),
                None => n.parse().unwrap(),
            };
            bytes += 4 * if n == 0 { 256 } else { n };
            last = Some(i);
        }
    }
    let after = &lines[last.expect("a call") + 1..];
    let store = if routine == "ZeroQuads" {
        "ld [hl+], a"
    } else {
        "ld [de], a"
    };
    let single = after
        .iter()
        .take_while(|l| ["ld [hl+], a", "ld a, [hl+]", "ld [de], a", "inc de"].contains(l))
        .filter(|l| **l == store)
        .count();
    bytes + single
}

#[test]
fn scenes_that_trade_places_agree_with_the_interpreter() {
    must_agree("scenestarts", &source(), &ticks(60));
}
