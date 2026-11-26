//! Review rv126's probes of commits 4b930f30 (maps, the HUD, animations,
//! `settile`) and 57a5bcef (tile numbering, fn record results, by-value
//! record arguments): small programs built through gbcli and compared
//! with the interpreter. A red probe is a finding.

use crate::rv114_probes::{must_agree, ticks};
use crate::rv117_probes::refused_by_name;

/// A `ram` map read by `props_at` from a scene that does not show it: the
/// interpreter reloads every shadow at each scene start and reads the
/// map's data in a scene with none (ldh-interp lifecycle.rs ▸ start_scene),
/// but the ROM's row table points at the shadow in the showing scene's arm
/// whatever scene runs (ldh-gb maps.rs ▸ data), so Away reads what Level
/// left there. Leaf b4Y4JK: refused by name (the integrator's ruling;
/// patterns.md Errata 23), so the probe expects the refusal.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv126_props_at_of_a_ram_map_from_another_scene() {
    refused_by_name(
        "rv126-other-read",
        r#"game OtherRead { target: dmg, edition: 1 }
tiles tt (empty, wall)
tileprops tt { solid: [wall] }
map lv cell 8 ram legend { '.': empty, '#': wall } """
##
##
"""
var seen: bool = false
var n: u8 = 0
scene Level {
  map lv
  settile(lv, 0, 0, tt.empty)
  wait 3
  goto Away
}
scene Away {
  loop {
    seen = props_at(lv, 0, 0).solid
    n += 1
    yield
  }
}
start Level
"#,
        "a `props_at` of `ram` map `lv` from code that can run in scene `Away`, which does not show it",
    );
}

/// `settile` on a `ram` map from a scene that does not show it: the ROM
/// writes the shadow's bytes in the showing scene's arm, which belong to
/// the running scene's memory, and reads back the stale shadow. Leaf
/// b4Y4JK: refused by name, as the read above is.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv126_settile_of_a_ram_map_from_another_scene() {
    refused_by_name(
        "rv126-other-set",
        r#"game OtherSet { target: dmg, edition: 1 }
tiles tt (empty, wall)
tileprops tt { solid: [wall] }
map lv cell 8 ram legend { '.': empty, '#': wall } """
##
##
"""
var a: bool = false
var b: bool = false
scene Level {
  map lv
  settile(lv, 0, 0, tt.empty)
  wait 3
  goto Away
}
scene Away {
  settile(lv, 1, 1, tt.empty)
  loop {
    a = props_at(lv, 0, 0).solid
    b = props_at(lv, 1, 1).solid
    yield
  }
}
start Level
"#,
        "a `settile` of `ram` map `lv` from code that can run in scene `Away`, which does not show it",
    );
}

/// Legend spawn arguments of several field types: a `px`, an `i16`, a
/// negative `i8`, a `bool` and a vector.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv126_legend_spawn_argument_types() {
    must_agree(
        "rv126-legend-args",
        r#"game LegendArgs { target: dmg, edition: 1 }
tiles tt (empty, wall)
tileprops tt { solid: [wall] }
map lv cell 8 legend {
  '.': empty, '#': wall,
  'w': empty spawn Walker(speed: 2, far: -300, dir: -1, lit: true, vel: (1, -2)) in walkers,
} """
#....#
#.w..#
######
"""
actor Walker 8x8 {
  speed: px = 0
  far: i16 = 0
  dir: i8 = 1
  lit: bool = false
  vel: vel2 = (0, 0)
  every frame {
    pos.x += speed
    far += 1
  }
}
pool walkers: Walker[2]
scene Level {
  map lv
  loop { yield }
}
start Level
"#,
        &ticks(6),
    );
}

/// Many `settile`s in one tick back the visible lane up: the backlog the
/// interpreter charges and the ROM's are compared (`display`).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv126_settile_backs_the_lane_up() {
    must_agree(
        "rv126-set-backlog",
        r#"game SetMany { target: dmg, edition: 1 }
tiles tt (empty, wall)
tileprops tt { solid: [wall] }
map lv cell 8 ram legend { '.': empty, '#': wall } """
####################
####################
####################
####################
"""
var n: u8 = 0
scene Level allow tear {
  map lv
  r: i16 = 0
  c: i16 = 0
  wait 2
  loop {
    n += 1
    if n == 3 {
      r = 0
      while r < 4 max 4 {
        c = 0
        while c < 20 max 20 {
          settile(lv, c, r, tt.empty)
          c += 1
        }
        r += 1
      }
    }
    yield
  }
}
start Level
"#,
        &ticks(30),
    );
}

/// Map cells read with `u8` and negative `i8` coordinates (the lowering's
/// widening `Cast`), and a map held in a `var` and swapped.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv126_map_reads_of_narrow_coordinates_and_a_map_var() {
    must_agree(
        "rv126-map-narrow",
        r#"game MapNarrow { target: dmg, edition: 1 }
tiles tt (empty, wall, ledge)
tileprops tt { oneway: [ledge], solid: [wall] }
map m cell 8 legend { '.': empty, '#': wall, '=': ledge } """
#.=
=#.
"""
map k cell 8 legend { '.': empty, '#': wall, '=': ledge } """
=
"""
var cur: map = m
var x: i8 = -3
var y: u8 = 0
var s: bool = false
var o: bool = false
scene S {
  every frame {
    s = props_at(cur, x, y).solid
    o = props_at(cur, x, y).oneway
    x += 1
    if x > 4 {
      x = -3
      y += 1
      if y > 3 {
        y = 0
        cur = k
      }
    }
  }
  loop { yield }
}
start S
"#,
        &ticks(70),
    );
}

/// rv126_map_reads_of_narrow_coordinates_and_a_map_var without the `var`
/// of type `map` (whose trace path alone diverges there): the narrow
/// coordinates and a property order other than the record's agree.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv126_map_reads_of_narrow_coordinates() {
    must_agree(
        "rv126-map-narrow2",
        r#"game MapNarrow2 { target: dmg, edition: 1 }
tiles tt (empty, wall, ledge)
tileprops tt { oneway: [ledge], solid: [wall] }
map m cell 8 legend { '.': empty, '#': wall, '=': ledge } """
#.=
=#.
"""
map k cell 8 legend { '.': empty, '#': wall, '=': ledge } """
=
"""
var x: i8 = -3
var y: u8 = 0
var s: bool = false
var o: bool = false
var ks: bool = false
var ko: bool = false
scene S {
  every frame {
    s = props_at(m, x, y).solid
    o = props_at(m, x, y).oneway
    ks = props_at(k, x, y).solid
    ko = props_at(k, x, y).oneway
    x += 1
    if x > 4 {
      x = -3
      y += 1
      if y > 3 { y = 0 }
    }
  }
  loop { yield }
}
start S
"#,
        &ticks(40),
    );
}

/// `settile` past the hardware map's 32 columns on a `ram` map: the
/// camera streamer's ring holds it (leaf MbIu2X, question 80 (4)), so the
/// write is the shadow's alone and `props_at` reads it back on both
/// executors; before the streamer drew a shadow, the interpreter stopped it
/// and the ROM's origin + 32 cy + cx landed it on the next row.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv126_settile_past_the_hardware_map_agrees() {
    let wide = "#".repeat(48);
    let src = format!(
        r#"game Wide {{ target: dmg, edition: 1 }}
tiles tt (empty, wall)
tileprops tt {{ solid: [wall] }}
map lv cell 8 ram legend {{ '.': empty, '#': wall }} """
{wide}
{wide}
"""
var s: bool = true
scene Level {{
  map lv
  settile(lv, 40, 0, tt.empty)
  loop {{
    s = props_at(lv, 40, 0).solid
    yield
  }}
}}
start Level
"#
    );
    must_agree("rv126-settile-past", &src, &ticks(6));
}

/// A `text` with no layer in an actor kind that two scenes hold, one with
/// a `hud` (default layer fixed) and one without (the background): the
/// interpreter takes the running scene's default (ldh-interp draw.rs:129),
/// but ldh-lower text.rs ▸ text_stmt sends it to the fixed layer if any
/// owner scene's default is fixed, so in Away the ROM writes the window's
/// map, which Away does not show. The oracle cannot see it (it compares the
/// lane's backlog, not the address), so this reads the emitted assembly:
/// a build that is right either refuses or writes the background's cell
/// ($9821, column 1 row 1) somewhere.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv126_text_default_layer_of_a_kind_in_two_scenes() {
    let src = r#"game TwoLayers { target: dmg, edition: 1 }
var n: u8 = 0
actor Sign 8x8 {
  every frame {
    n +%= 1
    if n == 10 { text "HI" at (1, 1) }
  }
}
scene Level {
  hud top 2
  spawn Sign()
  wait 30
  goto Away
}
scene Away {
  spawn Sign()
  loop { yield }
}
start Level
"#;
    let parses = vec![ldh_syntax::check("two.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    let checked = ldh_check::check(&parses);
    let errs: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| d.message.clone())
        .collect();
    assert!(errs.is_empty(), "{errs:?}");
    let input = ldh_ir::Input::from_json(&ticks(80)).unwrap();
    ldh_interp::trace(&checked, &input).expect("the interpreter runs it");
    let built = ldh_lower::lower(&checked)
        .map(crate::built_roms::optimized)
        .map_err(|e| e.to_string())
        .and_then(|l| ldh_gb::emit(&l).map_err(|e| e.to_string()));
    if let Ok(asm) = built {
        assert!(
            asm.contains("$9821"),
            "no text to the background's (1, 1) (to the window's $9C21: {}); Away's text goes to the window's map",
            asm.contains("$9C21")
        );
    }
}

/// A pool slot reused after a kill: the new actor's `anim` and `anim_t`
/// start fresh, so its `anim walk` restarts the cycle rather than being a
/// no-op over the dead actor's.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv126_anim_of_a_reused_slot() {
    must_agree(
        "rv126-anim-reuse",
        r#"game AnimReuse { target: dmg, edition: 1 }
sprite bug 8x8 (a, b, c) {
  walk: [a, b, c] every 20
}
var n: u8 = 0
actor Bug 8x8 sprite bug {
  anim walk
  wait 37
  kill
}
pool bugs: Bug[1]
scene S {
  loop {
    n +%= 1
    if n == 1 || n == 45 { spawn Bug() in bugs }
    yield
  }
}
start S
"#,
        &ticks(100),
    );
}

/// Animations stored through a reference (`b.anim = …`, an `Ind`
/// operand), by a pool member on itself, compared, and a 256-tick cycle
/// (the step's `cp` dropped at the byte's wrap).
#[test]
#[ignore = "pre-release: about 0.8 s alone; a 256-tick cycle on a ROM; rv126_anim_of_a_reused_slot and anims.rs keep animations warm"]
fn prerelease_rv126_anims_through_references_and_a_long_cycle() {
    must_agree(
        "rv126-anims-ref",
        r#"game AnimsRef { target: dmg, edition: 1 }
sprite bug 8x8 (a, b, c, d) {
  walk: [a, b] every 128
  run: [c, d, b] every 2
  idle: [d] every 1
}
var n: u8 = 0
actor Bug 8x8 sprite bug {
  anim walk
}
pool bugs: Bug[3]
scene S {
  spawn Bug() in bugs
  spawn Bug() in bugs
  loop {
    n +%= 1
    for b in bugs {
      if n == 7 { b.anim = bug.run }
      if n == 9 { b.anim = bug.run }
      if n == 15 { b.anim = bug.idle }
      if n == 20 { b.anim = bug.walk }
    }
    yield
  }
}
start S
"#,
        &ticks(300),
    );
}

/// The same argument types as rv126_legend_spawn_argument_types, few
/// enough that the spawn's `jr z` past the argument stores reaches.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv126_legend_spawn_few_arguments() {
    must_agree(
        "rv126-legend-few",
        r#"game LegendFew { target: dmg, edition: 1 }
tiles tt (empty, wall)
tileprops tt { solid: [wall] }
map lv cell 8 legend {
  '.': empty, '#': wall,
  'w': empty spawn Walker(speed: 2, far: -300) in walkers,
  'v': empty spawn Walker(dir: -1, lit: true) in walkers,
} """
#....#
#.wv.#
######
"""
actor Walker 8x8 {
  speed: px = 0
  far: i16 = 0
  dir: i8 = 1
  lit: bool = false
  every frame {
    pos.x += speed
    far += 1
  }
}
pool walkers: Walker[2]
scene Level {
  map lv
  loop { yield }
}
start Level
"#,
        &ticks(6),
    );
}

/// A spawn statement with as many argument bytes as the legend's above:
/// whether the `jr` out of range is the legend's or every spawn's.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv126_spawn_statement_many_arguments() {
    must_agree(
        "rv126-spawn-many",
        r#"game SpawnMany { target: dmg, edition: 1 }
actor Walker 8x8 {
  speed: px = 0
  far: i16 = 0
  dir: i8 = 1
  lit: bool = false
  vel: vel2 = (0, 0)
  every frame {
    pos.x += speed
    far += 1
  }
}
pool walkers: Walker[2]
scene Level {
  spawn Walker(pos: (8, 16), speed: 2, far: -300, dir: -1, lit: true, vel: (1, -2)) in walkers
  loop { yield }
}
start Level
"#,
        &ticks(6),
    );
}

/// Leaf b4Y4JK: rv126_text_default_layer_of_a_kind_in_two_scenes's
/// program, built and run: the kind's text goes to the window's map in
/// Level and the background's in Away by a test of the scene byte, and
/// the lane's backlog agrees in both.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv126_text_default_layer_of_a_kind_in_two_scenes_runs() {
    must_agree(
        "rv126-two-layers",
        r#"game TwoLayersRun { target: dmg, edition: 1 }
var n: u8 = 0
actor Sign 8x8 {
  every frame {
    n +%= 1
    if n == 5 || n == 40 { text "HI" at (1, 1) }
  }
}
scene Level {
  hud top 2
  spawn Sign()
  wait 20
  goto Away
}
scene Away {
  spawn Sign()
  loop { yield }
}
start Level
"#,
        &ticks(50),
    );
}

/// Leaf b4Y4JK: a spawn's vector argument other than `pos` lands on its
/// field's two leaves (a `vel2`'s `fx`s, two bytes apart); before, every
/// vector took `pos`'s three-byte stride, so `vel.y` missed by a byte.
#[test]
fn rv126_spawn_of_a_vector_field() {
    must_agree(
        "rv126-spawn-vec",
        r#"game SpawnVec { target: dmg, edition: 1 }
actor Walker 8x8 {
  vel: vel2 = (0, 0)
  every frame { pos.x += 1 }
}
pool walkers: Walker[2]
scene Level {
  spawn Walker(vel: (1, -2)) in walkers
  spawn Walker(pos: (8, 16), vel: (-3, 2)) in walkers
  loop { yield }
}
start Level
"#,
        &ticks(4),
    );
}

/// Leaf b4Y4JK: a `settile` on a map wider than the hardware's at its
/// last hardware column (31), with a run-time column, builds and agrees:
/// MapSetTile's stop past the hardware map leaves the cells inside alone.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv126_settile_at_the_last_hardware_column() {
    let wide = "#".repeat(40);
    must_agree(
        "rv126-set-col31",
        &format!(
            r#"game SetCol31 {{ target: dmg, edition: 1 }}
tiles tt (empty, wall)
tileprops tt {{ solid: [wall] }}
map lv cell 8 ram legend {{ '.': empty, '#': wall }} """
{wide}
{wide}
"""
var c: i16 = 29
var s: bool = true
scene Level {{
  map lv
  loop {{
    if c < 32 {{ settile(lv, c, 1, tt.empty) }}
    s = props_at(lv, 30, 1).solid
    c += 1
    if c > 31 {{ c = 31 }}
    yield
  }}
}}
start Level
"#
        ),
        &ticks(8),
    );
}
