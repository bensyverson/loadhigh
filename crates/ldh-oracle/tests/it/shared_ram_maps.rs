//! Leaf maiLfa: a `ram` map several scenes show. Its one shadow lives with
//! the `var`s (06 ▸ Memory layout, review F14) and every showing scene's
//! start loads it again, as the interpreter's scene start has it (04 §7 ▸
//! A scene resets itself at every start): a cell written in one scene is
//! its map's data again in the next, and on coming back. Each program is
//! compared with the interpreter by trace, whose `maps` cells are read in
//! every showing scene, and by the hardware tile map's bytes
//! (streamer.rs).

use std::collections::BTreeMap;

use ldh_gb::{BankPlan, Place, Unit};

use crate::built_roms::build;
use crate::edits_maps::rom_bytes;
use crate::map_banks::{diverges, lowered};
use crate::rv114_probes::{must_agree, ticks};
use crate::streamer::{every, program, streams_as_the_interpreter};
use crate::support::{gbcli, workdir};

/// Title, Play and Results show `lv` (cell size `cell`), and Away shows no
/// map, so the big scene memory Away's pool takes overlays the others'.
/// Each showing scene reads the map before and after writing it, through
/// the map's name, a handle (`mark`'s `map` parameter), the scene's own
/// `map`, and a pooled kind every showing scene holds; a `finally` writes
/// it before its scene is left. Title is entered twice, plainly, by a cut and
/// by a faded cut, and its field default reads the map before its start.
fn round(cell: &str) -> String {
    format!(
        r#"game Shared {{ target: dmg, edition: 1 }}
tiles t (empty, coin, wall)
tileprops t {{ solid: [wall], pickup: [coin] }}
map lv {cell} ram legend {{ '.': empty, 'o': coin, '#': wall, '@': coin spawn Peck in pecks }} """
oooooooo
o.#.o.#.
..@...@.
########
"""
var n: u8 = 0
var k0: t.Tile = t.empty
var k1: t.Tile = t.empty
var k2: t.Tile = t.empty
var seen: u8 = 0
var solid: bool = false
proc mark(m: map, x: i16, k: t.Tile) {{
  var row: i16 = 1
  repeat 1 {{
    settile(m, x, row, k)
    row += 1
  }}
}}
actor Peck 8x8 {{
  at: i16 = 0
  every frame {{
    if tile_at(lv, at, 0) == t.coin {{
      settile(lv, at, 0, t.empty)
      seen +%= 1
    }}
    at += 1
    if at > 7 {{ at = 0 }}
  }}
}}
pool pecks: Peck[2]
actor Filler 8x8 {{
  a: u16[4] = [1, 2, 3, 4]
  every frame {{ a[0] +%= 1 }}
}}
pool fill: Filler[6]
fn corner(m: map) -> t.Tile {{
  return tile_at(m, 7, 0)
}}
scene Title {{
  map lv
  at_start: t.Tile = tile_at(lv, 0, 0)
  every frame {{
    k0 = at_start
    k1 = tile_at(lv, 0, 1)
    k2 = corner(map)
    solid = props_at(lv, 0, 3).solid
    n +%= 1
  }}
  wait 3
  settile(lv, 0, 1, t.wall)
  mark(lv, 3, t.coin)
  race {{
    wait 3
  }} with {{
    wait 99
  }} finally {{
    settile(lv, 0, 0, t.wall)
  }}
  goto Play
}}
scene Play {{
  map lv
  at_start: t.Tile = tile_at(lv, 0, 1)
  every frame {{
    k0 = at_start
    k1 = tile_at(lv, 0, 0)
    k2 = corner(map)
    n +%= 1
  }}
  wait 3
  settile(lv, 1, 1, t.coin)
  mark(map, 5, t.wall)
  repaint(lv, 5, 1)
  wait 3
  cut {{ goto Results }}
}}
scene Results {{
  map lv
  every frame {{
    k0 = tile_at(lv, 1, 1)
    k1 = tile_at(lv, 5, 1)
    n +%= 1
  }}
  wait 3
  settile(lv, 7, 0, t.wall)
  wait 3
  cut fade 4 {{ goto Away }}
}}
scene Away {{
  every frame {{ n +%= 1 }}
  repeat 6 {{ spawn Filler() in fill }}
  wait 3
  goto Title
}}
start Title
"#
    )
}

/// Past two whole rounds of [`round`].
const ROUNDS: u32 = 90;

#[test]
fn a_ram_map_three_scenes_show_agrees_as_each_loads_it_again() {
    streams_as_the_interpreter(
        "shared8",
        &round("cell 8"),
        ROUNDS,
        &every(4, ROUNDS, &[1, 2, 5, 8, 9]),
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_cell_16_ram_map_several_scenes_show_agrees() {
    crate::streamer_cell16::streams_as_the_interpreter(
        "shared16",
        &round("cell 16"),
        ROUNDS,
        &every(4, ROUNDS, &[1, 2, 5, 8, 9]),
    );
}

/// The shared shadow itself: after Title writes it and Play starts, its
/// bytes are the map's data again but for what Play has written.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_next_scenes_start_reloads_the_shared_shadow() {
    let src = r#"game Reload { target: dmg, edition: 1 }
tiles t (empty, coin, wall)
map lv cell 8 ram legend { '.': empty, 'o': coin, '#': wall } """
oooo
"""
scene Title {
  map lv
  settile(lv, 0, 0, t.wall)
  settile(lv, 1, 0, t.empty)
  wait 4
  goto Play
}
scene Play {
  map lv
  settile(lv, 2, 0, t.wall)
  loop { yield }
}
start Title
"#;
    must_agree("shared-reload", src, &ticks(12));
    for (at, want) in [(2, [2, 0, 1, 1]), (10, [1, 1, 2, 1])] {
        let name = format!("shared-reload-ram{at}");
        let parses = vec![ldh_syntax::check("r.ldh", src)];
        let checked = ldh_check::check(&parses);
        let lir = ldh_lower::lower(&checked).expect("lowers");
        let shadow = lir.memory.symbol("wMapShadow_lv").expect("the shadow");
        let reads: Vec<String> = (0..4)
            .map(|c| format!("u8[${:04X}]", shadow.address + c))
            .collect();
        let Some((bytes, _)) = rom_bytes(&name, src, at, &reads) else {
            return;
        };
        assert_eq!(bytes, want, "after {at} ticks");
    }
}

/// Seamless changes between showing scenes, plain and faded: the new
/// scene's draw is its map's data, and it writes the shadow in its first
/// tick, behind that draw.
const SEAMLESS: &str = r#"game SharedSeam { target: dmg, edition: 1 }
tiles t (empty, coin, wall)
map lv cell 8 ram legend { '.': empty, 'o': coin, '#': wall } """
oooooooo
o.#.o.#.
########
"""
var k0: t.Tile = t.empty
var k1: t.Tile = t.empty
scene A {
  map lv
  settile(lv, 0, 0, t.wall)
  every frame {
    k0 = tile_at(lv, 0, 0)
    k1 = tile_at(lv, 1, 0)
  }
  wait 8
  settile(lv, 2, 0, t.wall)
  wait 2
  goto B seamless
}
scene B {
  map lv
  settile(lv, 1, 0, t.wall)
  every frame {
    k0 = tile_at(lv, 0, 0)
    k1 = tile_at(lv, 1, 0)
  }
  wait 8
  settile(lv, 3, 1, t.coin)
  wait 4
  goto A seamless fade 3
}
start A
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_seamless_changes_between_scenes_sharing_a_ram_map_agree() {
    streams_as_the_interpreter(
        "shared-seam",
        SEAMLESS,
        70,
        &every(5, 70, &[1, 2, 12, 13, 14]),
    );
}

/// Two scenes share a 64 × 18 streamed map: each ring is drawn from the
/// shadow, loaded again, as the camera runs past cells either wrote.
const STREAMED: &str = "var t: u16 = 0
var k50: ts.Tile = ts.a
scene One {
  map big
  settile(big, 50, 3, ts.d)
  every frame {
    t += 1
    if t <= 30 { camera.x += 8 }
    if t == 10 { settile(big, 40, 5, ts.d) }
    k50 = tile_at(big, 50, 3)
    if t == 40 { goto Two }
  }
  wait 9999
}
scene Two {
  map big
  settile(big, 45, 2, ts.c)
  every frame {
    t += 1
    if t <= 80 { camera.x += 8 }
    if t > 80 && t <= 90 { camera.x -= 8 }
    k50 = tile_at(big, 50, 3)
    if t == 100 {
      t = 0
      goto One
    }
  }
  wait 9999
}
start One
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_streamed_ram_map_two_scenes_show_agrees() {
    let src = program(64, 18, "ram", STREAMED);
    streams_as_the_interpreter(
        "shared-stream",
        &src,
        160,
        &every(8, 160, &[11, 31, 41, 42, 81, 101]),
    );
}

/// A shared `ram` map beside a shared `edits` one, two shared `ram` maps
/// and a handle that can name either kind: the log outlives each scene,
/// the shadows are loaded again, and a save and a restore of a `var` leave
/// the maps alone.
const BESIDE: &str = r#"game Beside { target: dmg, edition: 1, sram: 8192, save_slots: 1 }
tiles t (empty, coin, wall)
map ra cell 8 ram legend { '.': empty, 'o': coin, '#': wall } """
oooo
....
"""
map rb cell 8 ram legend { '.': empty, 'o': coin, '#': wall } """
....
oooo
"""
map ed cell 8 edits 4 legend { '.': empty, 'o': coin, '#': wall } """
oooo
....
"""
var best: u8 = 0 saved
var a: t.Tile = t.empty
var b: t.Tile = t.empty
var c: t.Tile = t.empty
proc put(m: map, x: i16) {
  var row: i16 = 0
  repeat 1 {
    settile(m, x, row, t.wall)
    row += 1
  }
}
scene One {
  map ra
  every frame {
    a = tile_at(ra, 0, 0)
    c = tile_at(ed, 1, 0)
  }
  wait 2
  put(ra, 0)
  put(ed, 1)
  best = 7
  save(0)
  wait 2
  goto Two
}
scene Two {
  map rb
  every frame {
    b = tile_at(rb, 0, 0)
    c = tile_at(ed, 1, 0)
  }
  wait 2
  put(rb, 0)
  best = 0
  restore(0)
  wait 2
  goto Three
}
scene Three {
  map ra
  every frame {
    a = tile_at(ra, 0, 0)
    c = tile_at(ed, 2, 0)
  }
  wait 2
  put(ra, 1)
  put(ed, 2)
  wait 2
  goto Four
}
scene Four {
  map rb
  every frame {
    b = tile_at(rb, 0, 0)
    c = tile_at(ed, 2, 0)
  }
  wait 4
  goto One
}
start One
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_shared_ram_maps_beside_an_edits_log_and_a_save_agree() {
    streams_as_the_interpreter("shared-beside", BESIDE, 48, &every(3, 48, &[1, 2, 4, 6]));
}

/// A map whose one scene has a field default that writes it (a record
/// field's default may call a proc).
const DEFAULT_WRITE: &str = r#"game DefaultWrite { target: dmg, edition: 1 }
tiles t (empty, coin)
map lv cell 8 ram legend { '.': empty, 'o': coin } """
o...
....
"""
var seen: t.Tile = t.empty
record Mark { x: u8 = put(2) }
proc put(x: u8) -> u8 {
  settile(lv, x as i16, 1, t.coin)
  return x
}
scene S {
  map lv
  mark: Mark = Mark()
  every frame { seen = tile_at(lv, 2, 1) }
}
start S
"#;

/// A scene's start loads its `ram` map again after its field defaults, so a
/// `settile` one of them runs is the map's data again from the first tick.
#[test]
fn a_field_defaults_settile_is_gone_when_the_scenes_map_shows() {
    must_agree("shared-default-write", DEFAULT_WRITE, &ticks(6));
}

/// The same program's screen: the default's write is held back from the
/// ROM's write queue, as the interpreter queues none (default_settile.rs).
#[test]
fn a_field_defaults_settile_is_not_on_the_screen_either() {
    streams_as_the_interpreter("shared-default-screen", DEFAULT_WRITE, 6, &[1, 3, 6]);
}

/// A scene's field default reading its own `ram` map reads the map's data:
/// the ROM's start loads the shadow before the defaults run, not into the
/// scene memory it just zeroed.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_field_default_reads_the_scenes_ram_map_as_its_data() {
    must_agree(
        "shared-default",
        r#"game Default { target: dmg, edition: 1 }
tiles t (empty, coin)
map lv cell 8 ram legend { '.': empty, 'o': coin } """
oooo
"""
var seen: u8 = 0
var n: u8 = 0
scene S {
  map lv
  k: bool = tile_at(lv, 0, 0) == t.coin
  every frame {
    n += 1
    if k { seen += 1 }
    if n == 3 { settile(lv, 0, 0, t.empty) }
    if n == 5 { goto Away }
  }
}
scene Away {
  wait 2
  goto S
}
start S
"#,
        &ticks(14),
    );
}

/// Computed `var` starts read maps at power-on, before any scene
/// has started: a `ram` map's cells are its data there, whether one scene
/// shows it or several, however the start reaches the read (by name,
/// through a `fn`'s `map` parameter, a handle from an array). A `let`
/// cannot read a map (the checker).
/// `one` and `two`, each one scene's, are read together, and a later write
/// leaves the values power-on took.
const POWER_ON: &str = r#"game PowerRead { target: dmg, edition: 1 }
tiles t (empty, coin, wall)
tileprops t { solid: [wall] }
map one cell 8 ram legend { '.': empty, 'o': coin, '#': wall } """
o#.o
"""
map two cell 8 ram legend { '.': empty, 'o': coin, '#': wall } """
.oo#
"""
map both cell 8 ram legend { '.': empty, 'o': coin, '#': wall } """
##o.
"""
map ed cell 8 edits 2 legend { '.': empty, 'o': coin, '#': wall } """
o.o.
"""
let HANDLES: map[3] = [one, two, both]
fn coins(m: map) -> u8 {
  var n: u8 = 0
  for x in 0..4 {
    if tile_at(m, x, 0) == t.coin { n += 1 }
  }
  return n
}
var a: t.Tile = tile_at(one, 0, 0)
var b: t.Tile = tile_at(two, 1, 0)
var c: bool = props_at(both, 0, 0).solid
var d: u8 = coins(one)
var e: u8 = coins(HANDLES[1])
var f: u8 = coins(both)
var g: t.Tile = tile_at(ed, 2, 0)
var n: u8 = 0
scene S {
  map one
  settile(one, 0, 0, t.wall)
  every frame {
    n +%= 1
    d = d +% coins(one)
  }
  wait 3
  goto T
}
scene T {
  map two
  settile(two, 1, 0, t.empty)
  every frame { e = e +% coins(two) }
  wait 3
  goto U
}
scene U {
  map both
  every frame { f = f +% coins(map) }
  wait 3
  goto V
}
scene V {
  map both
  settile(both, 0, 0, t.empty)
  every frame { f = f +% coins(both) }
  wait 3
  goto S
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_power_on_starts_read_ram_maps_as_their_data() {
    must_agree("shared-power", POWER_ON, &ticks(30));
}

/// A start's read through `map` parameters loads only what the callers
/// pass: `two`, which no start reads, keeps its scene's arm, and both
/// agree.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_power_on_reads_through_map_parameters_agree() {
    must_agree(
        "shared-power-params",
        r#"game PowerParams { target: dmg, edition: 1 }
tiles t (empty, coin, wall)
map one cell 8 ram legend { '.': empty, 'o': coin, '#': wall } """
o#.o
"""
map two cell 8 ram legend { '.': empty, 'o': coin, '#': wall } """
.oo#
"""
map three cell 8 ram legend { '.': empty, 'o': coin, '#': wall } """
##o.
"""
fn peek(m: map, x: i16) -> t.Tile {
  return tile_at(m, x, 0)
}
fn via(m: map = three) -> t.Tile {
  return peek(m, 2)
}
var a: t.Tile = peek(one, 1)
var b: t.Tile = via()
var c: t.Tile = t.empty
scene S {
  map one
  settile(one, 1, 0, t.coin)
  every frame { c = peek(one, 1) }
  wait 3
  goto T
}
scene T {
  map two
  every frame { c = tile_at(two, 3, 0) }
  wait 3
  goto U
}
scene U {
  map three
  settile(three, 2, 0, t.wall)
  every frame { c = peek(three, 2) }
  wait 3
  goto S
}
start S
"#,
        &ticks(20),
    );
}

/// The same with the power-on routine in one switchable bank and the maps
/// in another: the shadows' load and the starts' reads switch the map in.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_banked_power_on_starts_read_ram_maps_as_their_data() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let p = lowered("shared-power-banked", POWER_ON, true);
    assert!(p.power_on.is_some(), "a power-on routine");
    let mut places = BTreeMap::new();
    for s in 0..p.scripts.len() {
        places.insert(Unit::Script(s), Place::Bank(2));
    }
    for r in 0..p.routines.len() {
        places.insert(Unit::Routine(r), Place::Bank(3));
    }
    for h in 0..p.maps.len() {
        places.insert(Unit::Map(h), Place::Bank(4));
    }
    let plan = BankPlan {
        scene_banks: vec![2; p.scenes.len()],
        places,
        used: Vec::new(),
    };
    let asm = ldh_gb::emit_banked(&p, &plan).expect("banked assembly");
    let work = workdir("shared-maps", "power-banked");
    let Some(rom) = build(&bin, &work, "powerbanked", &asm) else {
        return;
    };
    let verdict = diverges(&bin, &work, "powerbanked", POWER_ON, &p, &rom, 30);
    assert!(verdict.is_none(), "{}", verdict.unwrap_or_default());
}
