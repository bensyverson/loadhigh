//! Review rv267's probes of commit b969864f (a ring streamed from a `ram`
//! map's shadow, `cell 16` `edits` maps, settile through a handle): each
//! asserts what the interpreter does and the cartridge must do too, so a
//! red probe is a finding.

use crate::rv114_probes::{agrees_or_is_refused, must_agree, ticks};

/// A small deterministic generator (xorshift64*), so a failing seed is
/// reproducible.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

/// Body of an `every frame` block of `ticks` ticks over a map of `cols` x
/// `rows` cells of `side` tiles (1 or 2): random camera moves (single and
/// several columns at a time, both directions, both axes) and settiles
/// near the ring's edges, either side of the camera's move in the tick.
fn script(seed: u64, ticks: u32, cols: i64, rows: i64, side: i64) -> String {
    let mut r = Rng::new(seed);
    let mut cx: i64 = 0;
    let mut cy: i64 = 0;
    let mut dir = [1i64, 1];
    // The camera's pixel range (160 x 144 screen).
    let max_x = (cols * side * 8 - 160).max(0);
    let max_y = (rows * side * 8 - 144).max(0);
    let ring = 32 / side;
    let mut body = String::new();
    for t in 1..=ticks {
        let mut lines: Vec<String> = Vec::new();
        #[allow(clippy::needless_range_loop)]
        for axis in 0..2usize {
            if r.below(3) == 0 {
                continue;
            }
            let (pos, max, name) = if axis == 0 {
                (&mut cx, max_x, "x")
            } else {
                (&mut cy, max_y, "y")
            };
            if max == 0 {
                continue;
            }
            // A camera past 8 px a tick outruns the ring's lines: the
            // interpreter's CameraTooFast.
            let d = match r.below(3) {
                0 => 8,
                _ => r.below(8) as i64 + 1,
            };
            if r.below(14) == 0 {
                dir[axis] = -dir[axis];
            }
            let d = d * dir[axis];
            let to = (*pos + d).clamp(0, max);
            let d = to - *pos;
            *pos = to;
            if d > 0 {
                lines.push(format!("camera.{name} += {d}"));
            } else if d < 0 {
                lines.push(format!("camera.{name} -= {}", -d));
            }
        }
        // The ring's first cell on each axis now (a guess near the truth is
        // all the probe needs: it aims at the edges).
        let sx = ((cx / 8) / side - 5 / side).clamp(0, (cols - ring).max(0));
        let sy = ((cy / 8) / side - 5 / side).clamp(0, (rows - ring).max(0));
        for _ in 0..r.below(4) {
            let x = match r.below(5) {
                0 => sx - 1 + r.below(3) as i64,
                1 => sx + ring - 2 + r.below(4) as i64,
                2 => r.below(cols as u64) as i64,
                3 => sx + r.below(ring as u64) as i64,
                _ => sx + ring - 1,
            }
            .clamp(0, cols - 1);
            let y = match r.below(5) {
                0 => sy - 1 + r.below(3) as i64,
                1 => sy + ring - 2 + r.below(4) as i64,
                2 => r.below(rows as u64) as i64,
                3 => sy + r.below(ring as u64) as i64,
                _ => sy + ring - 1,
            }
            .clamp(0, rows - 1);
            let k = ["a", "b", "c", "d"][r.below(4) as usize];
            let at = r.below(lines.len() as u64 + 1) as usize;
            lines.insert(at, format!("settile(big, {x}, {y}, ts.{k})"));
        }
        for l in lines {
            body.push_str(&format!("  {l}\n"));
        }
        let _ = t;
        body.push_str("  wait 1\n");
    }
    format!("scene Level {{\n  map big\n{body}  wait 9999\n}}\nstart Level\n")
}

fn all_ticks(n: u32) -> Vec<u32> {
    (1..=n).collect()
}

fn ring8(name: &str, cols: usize, rows: usize, seed: u64) {
    ring8_for(name, cols, rows, seed, 150);
}

fn ring8_for(name: &str, cols: usize, rows: usize, seed: u64, n: u32) {
    let rest = script(seed, n, cols as i64, rows as i64, 1);
    let src = crate::streamer::program(cols, rows, "ram", &rest);
    crate::streamer::streams_as_the_interpreter(name, &src, n, &all_ticks(n));
}

fn ring16(name: &str, cols: usize, rows: usize, seed: u64) {
    ring16_for(name, cols, rows, seed, 150);
}

fn ring16_for(name: &str, cols: usize, rows: usize, seed: u64, n: u32) {
    let rest = script(seed, n, cols as i64, rows as i64, 2);
    let src = crate::streamer_cell16::program_in(cols, rows, "ram", &rest);
    crate::streamer_cell16::streams_as_the_interpreter(name, &src, n, &all_ticks(n));
}

#[test]
#[ignore = "pre-release: 14 to 90 s of ROM runs; rv267_ring_smoke keeps one short seed of each geometry in the warm suite"]
fn prerelease_rv267_ring_cell8_wide() {
    for s in 0..3 {
        ring8(&format!("rv267w{s}"), 64, 18, s);
    }
}

#[test]
#[ignore = "pre-release: 14 to 90 s of ROM runs; rv267_ring_smoke keeps one short seed of each geometry in the warm suite"]
fn prerelease_rv267_ring_cell8_both() {
    for s in 0..3 {
        ring8(&format!("rv267b{s}"), 45, 40, 10 + s);
    }
}

#[test]
#[ignore = "pre-release: 14 to 90 s of ROM runs; rv267_ring_smoke keeps one short seed of each geometry in the warm suite"]
fn prerelease_rv267_ring_cell8_tall() {
    for s in 0..3 {
        ring8(&format!("rv267t{s}"), 20, 64, 20 + s);
    }
}

#[test]
#[ignore = "pre-release: 14 to 90 s of ROM runs; rv267_ring_smoke keeps one short seed of each geometry in the warm suite"]
fn prerelease_rv267_ring_cell8_just_over() {
    for s in 0..2 {
        ring8(&format!("rv267o{s}"), 33, 33, 30 + s);
    }
    ring8("rv267o2", 33, 20, 40);
    ring8("rv267o3", 20, 33, 41);
}

#[test]
#[ignore = "pre-release: 14 to 90 s of ROM runs; rv267_ring_smoke keeps one short seed of each geometry in the warm suite"]
fn prerelease_rv267_ring_cell16() {
    for s in 0..3 {
        ring16(&format!("rv267c16w{s}"), 40, 12, 50 + s);
        ring16(&format!("rv267c16b{s}"), 24, 24, 60 + s);
        ring16(&format!("rv267c16t{s}"), 12, 40, 70 + s);
    }
}

/// One short seed of each ring geometry, in the warm suite; the full
/// scripts are the `prerelease_rv267_ring_` tests.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv267_ring_smoke() {
    ring8_for("rv267sw", 64, 18, 0, 40);
    ring8_for("rv267sb", 45, 40, 10, 40);
    ring8_for("rv267st", 20, 64, 20, 40);
    ring8_for("rv267so", 33, 33, 30, 40);
    ring16_for("rv267sc", 40, 12, 50, 40);
}

/// Every `(cols, rows)` of a `ram` map the program shows is either built
/// and agrees with the interpreter, or refused cleanly by the lowering or
/// the emitter; never a link error (a panic in `build`).
fn ram_floor_outcome(name: &str, cols: usize, rows: usize, side: usize) -> Result<(), String> {
    let rest = "scene Level {\n  map big\n  every frame { camera.x += 1\n camera.y += 1 }\n  wait 9999\n}\nstart Level\n";
    let src = if side == 1 {
        crate::streamer::program(cols, rows, "ram", rest)
    } else {
        crate::streamer_cell16::program_in(cols, rows, "ram", rest)
    };
    let r = std::panic::catch_unwind(|| agrees_or_is_refused(name, &src, &ticks(4), ""));
    match r {
        Ok(()) => Ok(()),
        Err(e) => Err(e
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| e.downcast_ref::<&str>().map(|s| (*s).to_owned()))
            .unwrap_or_default()),
    }
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv267_shadow_size_sweep() {
    let mut bad = Vec::new();
    let sizes: [(usize, usize, usize); 14] = [
        (64, 51, 1),
        (64, 52, 1),
        (64, 53, 1),
        (64, 54, 1),
        (52, 64, 1),
        (53, 64, 1),
        (128, 26, 1),
        (128, 27, 1),
        (100, 33, 1),
        (255, 13, 1),
        (33, 100, 1),
        (255, 255, 1),
        (40, 20, 2),
        (60, 30, 2),
    ];
    for (i, &(c, r, s)) in sizes.iter().enumerate() {
        if let Err(e) = ram_floor_outcome(&format!("rv267sz{i}"), c, r, s) {
            bad.push(format!(
                "{c}x{r} cell {}: {}",
                8 * s,
                e.lines().next().unwrap_or("")
            ));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv267_print_layout() {
    for &(c, r) in &[
        (64usize, 52usize),
        (52, 64),
        (64, 53),
        (128, 27),
        (128, 26),
        (100, 33),
    ] {
        let rest = "scene Level {\n  map big\n  every frame { camera.x += 1 }\n  wait 9999\n}\nstart Level\n";
        let src = crate::streamer::program(c, r, "ram", rest);
        let parses = vec![ldh_syntax::check("x.ldh", &src)];
        let checked = ldh_check::check(&parses);
        match ldh_lower::lower(&checked) {
            Err(e) => eprintln!("{c}x{r}: {e}"),
            Ok(lir) => {
                let m = &lir.memory;
                eprintln!(
                    "{c}x{r}: shadow {:?} bytes {} union {:#06x}+{:#x} end {:#06x}",
                    lir.maps[0].shadow.map(|s| format!("{s:#06x}")),
                    c * r,
                    m.union_start,
                    m.union_len,
                    m.end
                );
                for s in &m.symbols {
                    if s.address >= 0xC800 {
                        eprintln!("   {:#06x} +{:#x} {}", s.address, s.bytes, s.name);
                    }
                }
            }
        }
    }
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv267_shadow_never_crosses_or_overlaps() {
    let mut bad = Vec::new();
    let mut ok = 0;
    for w in (33..=255).step_by(7).chain([64, 128, 255]) {
        for h in 1..=255usize {
            let bytes = w * h;
            if !(2000..=4600).contains(&bytes) {
                continue;
            }
            let rest = "scene Level {\n  map big\n  every frame { camera.x += 1 }\n  wait 9999\n}\nstart Level\n";
            let src = crate::streamer::program(w, h.min(255), "ram", rest);
            let parses = vec![ldh_syntax::check("x.ldh", &src)];
            let checked = ldh_check::check(&parses);
            let Ok(lir) = ldh_lower::lower(&checked) else {
                continue;
            };
            ok += 1;
            let s = u32::from(lir.maps[0].shadow.expect("shadow"));
            let e = s + bytes as u32;
            if s < 0xD000 && e > 0xD000 {
                bad.push(format!("{w}x{h}: shadow {s:#x}..{e:#x} crosses $D000"));
            }
            if e > 0xE000 {
                bad.push(format!("{w}x{h}: shadow {s:#x}..{e:#x} past WRAM"));
            }
            for sym in &lir.memory.symbols {
                let a = u32::from(sym.address);
                let b = a + u32::from(sym.bytes);
                let in_union = a >= u32::from(lir.memory.union_start)
                    && b <= u32::from(lir.memory.union_start) + u32::from(lir.memory.union_len);
                if !in_union && a < e && b > s {
                    bad.push(format!(
                        "{w}x{h}: shadow {s:#x}..{e:#x} overlaps {} {a:#x}..{b:#x}",
                        sym.name
                    ));
                }
            }
        }
    }
    eprintln!("{ok} lowered");
    assert!(bad.is_empty(), "{}", bad[..bad.len().min(20)].join("\n"));
}

/// A banked game (every map in bank 4, scripts in 2, routines in 3): an
/// `edits` map streamed in one scene, a 64 x 18 `ram` map streamed in the
/// next, each written through a handle and by name, the camera moving while
/// both are written.
fn banked_ring_game() -> String {
    use crate::map_banks::{LEGEND, pattern};
    format!(
        r#"game MapBanks {{ target: dmg, edition: 1 }}
tiles ts (a, b, c, d)
tileprops ts {{ solid: [b, d] }}
map wide cell 8 edits 4 bank Levels {LEGEND} """
{}
"""
map room cell 8 ram bank Rooms {LEGEND} """
{}
"""
var t: u8 = 0
var k0: ts.Tile = ts.a
var s0: bool = false
proc put(m: map, cx: i16, cy: i16, k: ts.Tile) {{
  var n: u8 = 0
  repeat 1 {{
    settile(m, cx, cy, k)
    n += 1
  }}
}}
scene Level {{
  map wide
  every frame {{
    t += 1
    camera.x += 3
    if t == 4 {{ put(wide, 40, 3, ts.d) }}
    if t == 20 {{ put(wide, 60, 3, ts.b) }}
    k0 = tile_at(wide, 40, 3)
  }}
  wait 70
  goto Room
}}
scene Room {{
  map room
  camera.x = 0
  put(room, 50, 3, ts.d)
  every frame {{
    t += 1
    camera.x += 5
    if t == 74 {{ put(room, 33, 4, ts.d) }}
    if t == 78 {{ put(room, 20, 5, ts.b) }}
    if t == 82 {{ settile(room, 45, 6, ts.c) }}
    if t == 86 {{ put(room, 36, 6, ts.b) }}
    if t == 90 {{ put(wide, 3, 3, ts.c) }}
    if t == 94 {{ settile(room, 2, 3, ts.c) }}
    k0 = tile_at(room, 50, 3)
    s0 = props_at(room, 45, 6).solid
  }}
}}
start Level
"#,
        pattern(96, 18, 0),
        pattern(64, 18, 3)
    )
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv267_banked_ram_ring_through_handle() {
    let Some(bin) = crate::support::gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    crate::map_banks::hand_agrees(&bin, "rv267bank", &banked_ring_game());
}

/// A `cell 16` `edits` map the hardware map holds whole (16 x 16 cells):
/// cells at every corner and edge, a cell logged twice, a log filled to N,
/// a scene away (settile unqueued) and back (the picture patched), a
/// `clear_edits`, then the same cells written again.
const EDITS16_EDGES: &str = "var t: u16 = 0
var visits: u8 = 0
var k: ts.Tile = ts.a
scene Level {
  map big
  every frame {
    t += 1
    if visits == 0 {
      if t == 2 {
        settile(big, 15, 15, ts.d)
        settile(big, 0, 15, ts.c)
        settile(big, 15, 0, ts.b)
        settile(big, 0, 0, ts.d)
      }
      if t == 3 { settile(big, 15, 15, ts.a) }
      if t == 4 {
        settile(big, 7, 8, ts.c)
        settile(big, 8, 7, ts.b)
      }
      if t == 6 { goto Away }
    } else if visits == 1 {
      if t == 3 { clear_edits(big) }
      if t == 5 {
        settile(big, 15, 15, ts.b)
        settile(big, 14, 15, ts.c)
        settile(big, 15, 14, ts.d)
      }
      if t == 7 { goto Away }
    } else {
      if t == 3 { settile(big, 1, 1, ts.c) }
    }
    k = tile_at(big, 15, 15)
  }
}
scene Away {
  every frame {
    t += 1
    if t == 9 { settile(big, 3, 3, ts.d) }
    if t == 10 { settile(big, 15, 15, ts.c) }
    if t == 12 {
      visits += 1
      t = 0
      goto Level
    }
  }
}
start Level
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv267_cell16_edits_at_the_edges() {
    let src = crate::streamer_cell16::program_in(16, 16, "edits 8", EDITS16_EDGES);
    let at: Vec<u32> = (1..=40).collect();
    crate::streamer_cell16::streams_as_the_interpreter("rv267e16", &src, 40, &at);
}

/// A `cell 8` and a `cell 16` `edits` map (two tilesets) and a `ram` map,
/// each scene showing one, written by name and through a handle with the
/// log full (N cells) and a cell rewritten in place; and `clear_edits` of
/// each by handle.
const MIXED: &str = "game Mixed { target: dmg, edition: 1 }
tiles t8 (a, b, c)
tiles t16 (a, b, c)
map e8 cell 8 tiles t8 edits 4 legend { 'a': a, 'b': b, 'c': c } \"\"\"
abab
caca
\"\"\"
map e16 cell 16 tiles t16 edits 4 legend { 'a': a, 'b': b, 'c': c } \"\"\"
abab
caca
\"\"\"
map r8 cell 8 tiles t8 ram legend { 'a': a, 'b': b, 'c': c } \"\"\"
abab
caca
\"\"\"
var t: u8 = 0
var k: t8.Tile = t8.a
proc put8(m: t8.Map, x: i16, y: i16, v: t8.Tile) {
  var n: u8 = 0
  repeat 1 {
    settile(m, x, y, v)
    n += 1
  }
}
proc put16(m: t16.Map, x: i16, y: i16, v: t16.Tile) {
  var n: u8 = 0
  repeat 1 {
    settile(m, x, y, v)
    n += 1
  }
}
proc wipe8(m: map) {
  var n: u8 = 0
  repeat 1 {
    clear_edits(m)
    n += 1
  }
}
proc wipe16(m: map) {
  var n: u8 = 0
  repeat 1 {
    clear_edits(m)
    n += 1
  }
}
scene One {
  map e8
  every frame {
    t += 1
    if t == 2 { put8(e8, 0, 0, t8.c) }
    if t == 3 { put8(e8, 3, 1, t8.b) }
    if t == 4 { put8(e8, 0, 0, t8.b) }
    if t == 5 { put16(e16, 1, 1, t16.c) }
    if t == 6 { wipe8(e8) }
    if t == 7 { put8(e8, 2, 1, t8.a) }
    if t == 8 { goto Two }
  }
}
scene Two {
  map e16
  every frame {
    t += 1
    if t == 10 { put16(e16, 3, 1, t16.b) }
    if t == 11 { put16(e16, 0, 0, t16.c) }
    if t == 12 { put16(e16, 3, 1, t16.a) }
    if t == 13 { put8(e8, 1, 1, t8.c) }
    if t == 14 { wipe16(e16) }
    if t == 15 { put16(e16, 2, 0, t16.c) }
    if t == 16 { goto Three }
  }
}
scene Three {
  map r8
  every frame {
    t += 1
    if t == 18 { put8(r8, 1, 1, t8.c) }
    if t == 19 { put8(e8, 3, 0, t8.c) }
    if t == 20 { put16(e16, 1, 0, t16.b) }
    k = tile_at(r8, 1, 1)
    if t == 22 { goto One }
  }
}
start One
";

/// [`MIXED`] starting at scene `start`, with `e16` renamed so it is the
/// first map (`first`: the comparators read the first map's tiles; maps are
/// in name order) or the last.
fn mixed_from(start: &str, first: bool) -> String {
    let m = MIXED.replace("start One", &format!("start {start}"));
    m.replace("e16", if first { "a16" } else { "z16" })
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv267_mixed_cell_sizes_edits_and_ram_through_handles() {
    assert!(
        crate::handle_maps::handle_settiles("rv267mixedops", MIXED) >= 4,
        "the maps stay values"
    );
    must_agree("rv267mixed", &mixed_from("One", false), &ticks(30));
    let one: Vec<u32> = (1..=7).collect();
    crate::streamer::streams_as_the_interpreter("rv267mixed8", &mixed_from("One", false), 30, &one);
    let three: Vec<u32> = (18..=21).collect();
    crate::streamer::streams_as_the_interpreter(
        "rv267mixed8r",
        &mixed_from("Three", false),
        30,
        &three,
    );
    let two: Vec<u32> = (10..=15).collect();
    crate::streamer_cell16::streams_as_the_interpreter(
        "rv267mixed16",
        &mixed_from("Two", true),
        30,
        &two,
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv267_print_first_tiles() {
    let parses = vec![ldh_syntax::check("x.ldh", MIXED)];
    let checked = ldh_check::check(&parses);
    let lir = ldh_lower::lower(&checked).unwrap();
    for m in &lir.maps {
        eprintln!("{} first_tile {} tiles {}", m.name, m.first_tile, m.tiles);
    }
}

/// The sizes of ldh-lower's `a_ram_maps_shadow_does_not_straddle_d000`:
/// that test lets a refusal through, so it holds for the claim it makes
/// ("64 x 64 lowers with its shadow at $D000") only if they lower.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv267_which_straddle_sizes_lower() {
    for (cols, rows) in [(64usize, 64usize), (64, 48), (60, 50), (48, 64), (32, 33)] {
        let row = ".".repeat(cols);
        let rows_s = vec![row; rows].join("\n");
        let src = format!(
            "game Floor {{ target: dmg, edition: 1 }}\ntiles t (empty, wall)\nvar pad: u8[3000]\nmap lv cell 8 ram legend {{ '.': empty, '#': wall }} \"\"\"\n{rows_s}\n\"\"\"\nscene S {{\n  map lv\n  every frame {{ pad[0] +%= 1 }}\n  wait 9999\n}}\nstart S\n"
        );
        let parses = vec![ldh_syntax::check("x.ldh", &src)];
        let checked = ldh_check::check(&parses);
        match ldh_lower::lower(&checked) {
            Ok(l) => eprintln!(
                "{cols}x{rows}: lowers, shadow {:#06x}",
                l.maps[0].shadow.unwrap()
            ),
            Err(e) => eprintln!("{cols}x{rows}: refused: {e}"),
        }
    }
}

/// One `proc` writing through a handle that names a streamed `ram` map in
/// one scene and a streamed `edits` map in the next (each scene shows its
/// own map), and the other map's written from the scene that does not show
/// it (the `edits` one's log only: a shown-`ram` write from there is
/// refused).
fn two_scene_handle_program() -> String {
    let rest = "var t: u16 = 0
proc put(m: ts.Map, cx: i16, cy: i16, k: ts.Tile) {
  var n: u8 = 0
  repeat 1 {
    settile(m, cx, cy, k)
    n += 1
  }
}
scene A {
  map aedit
  every frame {
    t += 1
    if t <= 30 { camera.x += 8 }
    if t == 5 { put(aedit, 40, 3, ts.d) }
    if t == 10 { put(aedit, 20, 4, ts.c) }
    if t == 12 { put(aedit, 35, 5, ts.b) }
    if t == 31 { goto Z }
  }
}
scene Z {
  map zram
  every frame {
    t += 1
    if t <= 70 { camera.x += 8 }
    if t == 34 { put(zram, 40, 3, ts.d) }
    if t == 40 { put(zram, 52, 4, ts.c) }
    if t == 44 { put(aedit, 45, 6, ts.a) }
    if t == 50 { put(zram, 36, 5, ts.b) }
    if t == 56 { put(zram, 3, 1, ts.a) }
  }
}
start A
";
    // Two maps over one tileset, built by hand from streamer::program's
    // pattern.
    let base = crate::streamer::program(64, 18, "ram", "");
    let body = base.split("\"\"\"\n").nth(1).unwrap().to_owned();
    format!(
        "game Stream {{ target: dmg, edition: 1 }}\ntiles ts (a, b, c, d)\nmap aedit cell 8 edits 6 legend {{ 'a': a, 'b': b, 'c': c, 'd': d }} \"\"\"\n{body}\"\"\"\nmap zram cell 8 ram legend {{ 'a': a, 'b': b, 'c': c, 'd': d }} \"\"\"\n{body}\"\"\"\n{rest}"
    )
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv267_a_handle_names_ram_in_one_scene_and_edits_in_the_next() {
    let src = two_scene_handle_program();
    assert!(crate::handle_maps::handle_settiles("rv267two", &src) > 0);
    must_agree("rv267two", &src, &ticks(80));
    // Scene A's ticks 1..30 (first map: aedit); Z's later ones show zram,
    // the same tileset.
    let at: Vec<u32> = (2..30).chain(36..76).collect();
    crate::streamer::streams_as_the_interpreter("rv267twohw", &src, 80, &at);
}

/// A handle held in a `var`, a `ram` map R shown, and a `ram` map U that
/// nothing mentions (no scene, no array, no call): the handle cannot name
/// U, yet the lowering reasons by type.
#[test]
#[ignore = "red probe: rv267 F2, a handle refused for a ram map nothing mentions (lowering reasons by tileset type)"]
fn rv267_unmentioned_unshown_ram_map_does_not_refuse_a_handle() {
    let src = "game G { target: dmg, edition: 1 }
tiles ts (a, b)
map r cell 8 ram legend { 'a': a, 'b': b } \"\"\"
ab
\"\"\"
map u cell 8 ram legend { 'a': a, 'b': b } \"\"\"
ab
\"\"\"
var cur: ts.Map = r
scene S {
  map r
  every frame { settile(cur, 0, 0, ts.b) }
  wait 9999
}
start S
";
    let parses = vec![ldh_syntax::check("u.ldh", src)];
    let checked = ldh_check::check(&parses);
    match ldh_lower::lower(&checked) {
        Ok(_) => eprintln!("lowers"),
        Err(e) => panic!("refused: {e}"),
    }
}

/// The camera placed far from the ring's start in the scene's first tick,
/// with cells written before it in the start body (in the ring at 0 to 31
/// and in the ring the camera will make), after it, and by handle, then a
/// scroll back.
const FAR_START: &str = "var t: u16 = 0
proc put(m: ts.Map, cx: i16, cy: i16, k: ts.Tile) {
  var n: u8 = 0
  repeat 1 {
    settile(m, cx, cy, k)
    n += 1
  }
}
scene Level {
  map big
  settile(big, 3, 2, ts.d)
  settile(big, 45, 3, ts.d)
  camera.x = 300
  camera.y = 20
  settile(big, 38, 4, ts.c)
  put(big, 31, 5, ts.b)
  put(big, 55, 6, ts.a)
  every frame {
    t += 1
    if t == 1 { settile(big, 33, 7, ts.d) }
    if t > 2 && t <= 40 { camera.x -= 8 }
    if t == 10 { put(big, 20, 8, ts.d) }
    if t == 20 { settile(big, 40, 9, ts.c) }
  }
  wait 9999
}
start Level
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv267_a_far_start_with_cells_written_around_it() {
    let src = crate::streamer::program(64, 18, "ram", FAR_START);
    crate::streamer::streams_as_the_interpreter("rv267far", &src, 50, &all_ticks(50));
    let src16 = crate::streamer_cell16::program_in(
        40,
        12,
        "ram",
        &FAR_START
            .replace("300", "200")
            .replace("(big, 45,", "(big, 25,")
            .replace("(big, 55,", "(big, 30,")
            .replace("(big, 38,", "(big, 22,")
            .replace("(big, 40,", "(big, 28,")
            .replace("camera.y = 20", "camera.y = 8"),
    );
    crate::streamer_cell16::streams_as_the_interpreter("rv267far16", &src16, 50, &all_ticks(50));
}

/// A `cell 16` `edits` map with no `settile` at all (and one with only a
/// `clear_edits`): the EDITS16 routines assemble without the settile ones.
#[test]
fn rv267_cell16_edits_without_settile_assembles() {
    for (name, body) in [("none", ""), ("clear", "if t == 3 { clear_edits(m) }")] {
        let src = format!(
            "game G {{ target: dmg, edition: 1 }}
tiles ts (e, w)
map m cell 16 edits 2 legend {{ '.': e, '#': w }} \"\"\"
.#
#.
\"\"\"
var t: u8 = 0
scene S {{
  map m
  every frame {{
    t += 1
    {body}
  }}
  wait 9999
}}
start S
"
        );
        must_agree(&format!("rv267nos-{name}"), &src, &ticks(8));
    }
}

/// A `cell 8` and a `cell 16` streamed `ram` map in two scenes (two
/// tilesets), each written by `settile` by name and `repaint` through one
/// bare-`map` proc: RINGRAM16 is defined with a `cell 8` ring in the
/// program, and `ST_CELL` picks the shape at run time.
fn two_rings(start: &str, first16: bool) -> String {
    let cell = |_side: usize, w: usize, h: usize| -> String {
        (0..h)
            .map(|r| {
                (0..w)
                    .map(|c| ['a', 'b', 'c'][(5 * c + 3 * r + c / 16) % 3])
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let (n8, n16) = if first16 {
        ("b8", "a16")
    } else {
        ("a8", "b16")
    };
    format!(
        "game Two {{ target: dmg, edition: 1 }}
tiles t8 (a, b, c)
tiles t16 (a, b, c)
map {n8} cell 8 tiles t8 ram legend {{ 'a': a, 'b': b, 'c': c }} \"\"\"
{}
\"\"\"
map {n16} cell 16 tiles t16 ram legend {{ 'a': a, 'b': b, 'c': c }} \"\"\"
{}
\"\"\"
var t: u16 = 0
proc mend(m: map, x: i16, y: i16) {{
  var n: u8 = 0
  repeat 1 {{
    repaint(m, x, y)
    n += 1
  }}
}}
scene One {{
  map {n8}
  every frame {{
    t += 1
    if t <= 40 {{ camera.x += 8 }}
    if t == 3 {{ settile({n8}, 40, 3, t8.c) }}
    if t == 6 {{ settile({n8}, 36, 4, t8.b) }}
    if t == 9 {{ mend({n8}, 36, 4) }}
    if t == 12 {{ settile({n8}, 20, 2, t8.c) }}
    if t == 41 {{ goto Two }}
  }}
}}
scene Two {{
  map {n16}
  every frame {{
    t += 1
    if t <= 80 {{ camera.x += 8 }}
    if t == 44 {{ settile({n16}, 20, 3, t16.c) }}
    if t == 48 {{ settile({n16}, 18, 4, t16.b) }}
    if t == 52 {{ mend({n16}, 18, 4) }}
    if t == 56 {{ settile({n16}, 8, 2, t16.c) }}
    if t == 90 {{ goto One }}
  }}
}}
start {start}
",
        cell(1, 64, 18),
        cell(2, 40, 12)
    )
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv267_cell8_and_cell16_rings_in_one_program() {
    must_agree("rv267rings", &two_rings("One", false), &ticks(120));
    let one: Vec<u32> = (1..40).collect();
    crate::streamer::streams_as_the_interpreter("rv267rings8", &two_rings("One", false), 41, &one);
    let two: Vec<u32> = (42..88).collect();
    crate::streamer_cell16::streams_as_the_interpreter(
        "rv267rings16",
        &two_rings("Two", true),
        90,
        &two,
    );
}
