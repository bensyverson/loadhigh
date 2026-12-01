//! Leaf 56aLhQ: a map write a field default runs (a record field's default
//! may call a proc) reaches no screen, since no map is shown while a scene's
//! fields or a `var`'s power-on start are computed (ldh-interp assets.rs ▸
//! queue_cell). The ROM holds such writes back from its write queue. Each
//! program is compared with the interpreter by trace and by the hardware
//! tile map's bytes (streamer.rs).

use crate::rv114_probes::{must_agree, ticks};
use crate::streamer::{every, program, streams_as_the_interpreter};

const HEAD: &str = r#"game DefaultSet { target: dmg, edition: 1 }
tiles t (empty, coin, wall)
map lv cell 8 ram legend { '.': empty, 'o': coin, '#': wall } """
o...
....
"""
map ed cell 8 edits 8 legend { '.': empty, 'o': coin, '#': wall } """
o.o.
....
"""
var n: u8 = 0
record Mark { x: u8 = put(2) }
"#;

/// An `edits` map written and cleared by defaults: of a scene with no map,
/// entered from one showing it (whose screen stays), and of the scene that
/// shows it. The log keeps what they wrote, which the next picture draws.
#[test]
fn a_defaults_writes_to_an_edits_map_reach_no_screen() {
    let src = format!(
        r#"{HEAD}proc put(x: u8) -> u8 {{
  clear_edits(ed)
  settile(ed, x as i16, 1, t.wall)
  return x
}}
scene A {{
  map ed
  settile(ed, 1, 0, t.coin)
  wait 3
  goto B
}}
scene B {{
  mark: Mark = Mark()
  every frame {{ n +%= 1 }}
  wait 4
  goto A
}}
start A
"#
    );
    streams_as_the_interpreter("default-edits", &src, 20, &every(2, 20, &[1, 3, 5]));
}

/// The same through a map parameter (the routine for handles), which
/// leaves the writes a scene's trails make after it.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_defaults_write_through_a_handle_reaches_no_screen() {
    let src = format!(
        r#"{HEAD}proc mark(m: map, x: i16) {{
  var row: i16 = 1
  repeat 1 {{
    settile(m, x, row, t.wall)
    repaint(m, x, row)
    row += 1
  }}
}}
proc put(x: u8) -> u8 {{
  mark(lv, x as i16)
  return x
}}
scene S {{
  map lv
  mark_: Mark = Mark()
  every frame {{ n +%= 1 }}
  wait 3
  mark(lv, 3)
  wait 3
  goto S
}}
start S
"#
    );
    streams_as_the_interpreter("default-handle", &src, 20, &every(2, 20, &[1, 3, 5]));
}

/// A streamed `ram` map: the ring a default's write would land in is the
/// last scene's.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_defaults_write_to_a_streamed_ram_map_reaches_no_screen() {
    let src = program(
        64,
        18,
        "ram",
        "var n: u16 = 0
record Mark { x: u8 = put(2) }
proc put(x: u8) -> u8 {
  settile(big, x as i16, 3, ts.d)
  return x
}
scene S {
  map big
  mark: Mark = Mark()
  every frame { n +%= 1 }
  wait 5
  settile(big, 5, 3, ts.d)
  wait 5
  goto S
}
start S
",
    );
    streams_as_the_interpreter("default-ring", &src, 30, &every(3, 30, &[1, 2, 11, 12]));
}

/// A `cell 16` `ram` map.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_defaults_write_to_a_cell_16_ram_map_reaches_no_screen() {
    let src = r#"game Default16 { target: dmg, edition: 1 }
tiles t (empty, coin, wall)
map lv cell 16 ram legend { '.': empty, 'o': coin, '#': wall } """
o...
....
"""
var n: u8 = 0
record Mark { x: u8 = put(2) }
proc put(x: u8) -> u8 {
  settile(lv, x as i16, 1, t.wall)
  return x
}
scene S {
  map lv
  mark: Mark = Mark()
  every frame { n +%= 1 }
  wait 3
  settile(lv, 1, 0, t.wall)
  wait 3
  goto S
}
start S
"#;
    crate::streamer_cell16::streams_as_the_interpreter(
        "default16",
        src,
        20,
        &every(2, 20, &[1, 3, 5]),
    );
}

/// An actor a scene's default spawns writes in its own default, no map
/// shown yet; a legend's actor, made once its map shows, still writes the
/// screen. (A `var`'s power-on start cannot call a `proc`: the checker.)
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_spawned_actors_default_writes_no_screen_and_a_legend_ones_does() {
    let src = r##"game DefaultSpawn { target: dmg, edition: 1 }
tiles t (empty, coin, wall)
map lv cell 8 ram legend { '.': empty, 'o': coin, '#': wall, '@': coin spawn Late in lates } """
o...@...
........
"""
map ed cell 8 edits 8 legend { '.': empty, 'o': coin, '#': wall } """
o.o.
....
"""
record Mark { x: u8 = put(2) }
proc put(x: u8) -> u8 {
  settile(ed, x as i16, 1, t.wall)
  return x
}
proc late(x: u8) -> u8 {
  settile(lv, x as i16, 1, t.wall)
  return x
}
var n: u8 = 0
actor Late 8x8 {
  k: u8 = late(5)
}
pool lates: Late[4]
actor Early 8x8 {
  k: u8 = late(2)
}
pool earlies: Early[1]
proc make() -> u8 {
  spawn Early() in earlies
  return 1
}
scene S {
  map lv
  made: u8 = make()
  every frame { n +%= 1 }
}
start S
"##;
    streams_as_the_interpreter("default-spawn", src, 12, &every(2, 12, &[1, 3]));
}

/// A default's `emit` runs its handlers at once, so a write one of them
/// makes, here through a second `emit`, is the default's own.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_write_by_a_handler_a_default_emits_to_reaches_no_screen() {
    let src = format!(
        r#"{HEAD}event Poke
event Again
proc put(x: u8) -> u8 {{
  emit Poke
  return x
}}
scene A {{
  map ed
  wait 2
  goto B
}}
scene B {{
  mark: Mark = Mark()
  on Poke {{ emit Again }}
  on Again {{ settile(ed, 2, 1, t.wall) }}
  every frame {{ n +%= 1 }}
  wait 3
  goto A
}}
start A
"#
    );
    streams_as_the_interpreter("default-emit", &src, 20, &every(2, 20, &[1, 3, 4]));
}

/// A program no default of which writes a map builds with no gate.
#[test]
fn a_ram_map_no_default_writes_agrees() {
    let src = format!(
        r#"{HEAD}proc put(x: u8) -> u8 {{
  return x
}}
scene S {{
  map lv
  mark: Mark = Mark()
  every frame {{ n +%= 1 }}
  wait 3
  settile(lv, 1, 0, t.wall)
}}
start S
"#
    );
    must_agree("default-none", &src, &ticks(8));
    let parses = [ldh_syntax::check("d.ldh", &src)];
    let checked = ldh_check::check(&parses);
    let lir = ldh_lower::lower(&checked).expect("lowers");
    assert!(lir.memory.symbol("wMapHidden").is_none());
}
