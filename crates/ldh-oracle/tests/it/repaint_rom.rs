//! `repaint(m, x, y)` on the ROM (05 ▸ Maps): the map's current tile for
//! the cell queued back on the background, as the `settile(m, x, y,
//! tile_at(m, x, y))` it stands for. The interpreter (ldh-interp
//! tests/it/repaint.rs) is the reference: each program's trace is compared
//! with it, and the bytes the ROM lands in the hardware map are read back
//! and held to those of the same program written with the statement.

use crate::edits_maps::{rom_bytes, top_row};
use crate::rv114_probes::{must_agree, ticks};

/// A program showing map `lv` (`storage`) that, at tick 2, turns cell
/// (1, 0) to a wall, blanks the background at tick 3, and at tick 4 puts
/// back cell (1, 0), which the data has as a coin, and cell (3, 0), which
/// it has as a coin too and nothing has changed; `call` is the statement
/// for each.
fn program(storage: &str, call: &dyn Fn(u8) -> String) -> String {
    format!(
        r#"game Repaint {{ target: dmg, edition: 1 }}
tiles t (empty, coin, wall)
map lv cell 8 {storage} legend {{ '.': empty, 'o': coin, '#': wall }} """
oooo..
......
######
"""
var n: u8 = 0
var k1: t.Tile = t.empty
var k3: t.Tile = t.empty
scene Level {{
  map lv
  every frame {{
    n += 1
    if n == 2 {{ settile(lv, 1, 0, t.wall) }}
    if n == 3 {{ cut {{ clear(bg) }} }}
    if n == 4 {{
      {a}
      {b}
    }}
    k1 = tile_at(lv, 1, 0)
    k3 = tile_at(lv, 3, 0)
  }}
}}
start Level
"#,
        a = call(1),
        b = call(3),
    )
}

fn repaint(x: u8) -> String {
    format!("repaint(lv, {x}, 0)")
}

fn settile(x: u8) -> String {
    format!("settile(lv, {x}, 0, tile_at(lv, {x}, 0))")
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_repaint_agrees_with_the_interpreter_on_a_ram_and_an_edits_map() {
    for storage in ["ram", "edits 4"] {
        let name = format!("repaint{}", storage.replace(' ', ""));
        must_agree(&name, &program(storage, &repaint), &ticks(8));
    }
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_repaint_lands_the_same_hardware_cells_as_the_statement_it_stands_for() {
    // Kinds: empty 0, coin 1, wall 2. After the clear (tick 3) the top row
    // is blank; the repaint at tick 4 puts the wall at 1 and the coin at 3
    // back, and leaves the cells it did not name blank.
    for storage in ["ram", "edits 4"] {
        let id = storage.replace(' ', "");
        let mut got = Vec::new();
        for (form, call) in [
            ("repaint", &repaint as &dyn Fn(u8) -> String),
            ("settile", &settile),
        ] {
            let Some((bytes, first)) = rom_bytes(
                &format!("rp{form}{id}"),
                &program(storage, call),
                6,
                &top_row(),
            ) else {
                return;
            };
            got.push((bytes, first));
        }
        assert_eq!(got[0], got[1], "{storage}");
        let (bytes, first) = &got[0];
        assert_eq!(bytes[1], first + 2, "{storage}: the wall is back");
        assert_eq!(bytes[3], first + 1, "{storage}: the coin is back");
        assert_ne!(bytes[0], first + 1, "{storage}: cell 0 was not repainted");
    }
}

/// A log of two takes a third cell as the statement it stands for does: the
/// ROM drops it (the interpreter stops it, a debug check), so the hardware
/// map and `tile_at` agree with the statement's.
#[test]
fn repaint_past_a_full_edits_log_does_what_the_statement_does() {
    let both = |call: &dyn Fn(u8) -> String| {
        format!(
            "game RepaintFull {{ target: dmg, edition: 1 }}\ntiles t (empty, coin, wall)\nmap lv cell 8 edits 2 legend {{ '.': empty, 'o': coin }} \"\"\"\noooo\n\"\"\"\nvar n: u8 = 0\nscene Level {{\n  map lv\n  every frame {{\n    n += 1\n    if n == 2 {{\n      {}\n      {}\n      {}\n      settile(lv, 3, 0, t.wall)\n    }}\n  }}\n}}\nstart Level\n",
            call(0),
            call(1),
            call(2),
        )
    };
    let mut got = Vec::new();
    for (form, call) in [
        ("repaint", &repaint as &dyn Fn(u8) -> String),
        ("settile", &settile),
    ] {
        let Some(r) = rom_bytes(&format!("rpfull{form}"), &both(call), 4, &top_row()) else {
            return;
        };
        got.push(r);
    }
    assert_eq!(got[0], got[1]);
}

/// The reach `repaint` adds: a `proc` of a bare `map` parameter in a game
/// of two tilesets, where `tile_at` and `settile` through the handle are
/// D-TILE-AT-TILESETS (std.bigsprite's `mend`, which takes the map as a
/// parameter). The handle is any `edits` map's, as for a `settile`.
const BARE: &str = r#"game RepaintBare { target: dmg, edition: 1 }
tiles t (empty, coin, wall)
tiles u (rock, sand)
map lv cell 8 edits 3 legend { '.': empty, 'o': coin, '#': wall } """
oooo..
"""
map vault cell 8 edits 3 tiles u legend { '.': rock, 's': sand } """
ss..
"""
var n: u8 = 0
var k1: t.Tile = t.empty
proc mend_row(level: map, count: u8) {
  var x: u8 = 0
  repeat count {
    repaint(level, x as i16, 0)
    x += 1
  }
}
scene Level {
  map lv
  every frame {
    n += 1
    if n == 2 { settile(lv, 1, 0, t.wall) }
    if n == 3 { cut { clear(bg) } }
    if n == 4 { mend_row(lv, 3) }
    k1 = tile_at(lv, 1, 0)
  }
}
start Level
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_repaint_through_a_bare_map_parameter_in_a_game_of_two_tilesets_agrees() {
    must_agree("repaintbare", BARE, &ticks(8));
    let Some((bytes, first)) = rom_bytes("repaintbare", BARE, 6, &top_row()) else {
        return;
    };
    assert_eq!(bytes[0], first + 1, "the coin is back");
    assert_eq!(bytes[1], first + 2, "the wall is back");
    assert_eq!(bytes[2], first + 1, "the coin is back");
    assert_ne!(bytes[3], first + 1, "cell 3 was not repainted");
}
