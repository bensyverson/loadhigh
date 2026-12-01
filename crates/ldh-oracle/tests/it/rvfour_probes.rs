//! Review rvfour's probes of commits 3ac62574, 1e3c9f2a and 3fdca4a3: the
//! forms that agree, and the red probe of a finding older than them.

use crate::rv114_probes::{must_agree, ticks};
use crate::streamer::{every, streams_as_the_interpreter};

const HEAD: &str = r#"game P { target: dmg, edition: 1 }
tiles t (empty, coin, wall)
map one cell 8 ram legend { '.': empty, 'o': coin, '#': wall } """
o...
"""
map two cell 8 ram legend { '.': empty, 'o': coin, '#': wall } """
#...
"""
map three cell 8 ram legend { '.': empty, 'o': coin, '#': wall } """
.o..
"""
"#;

/// Power-on reads through a defaulted parameter, a record, an array, two
/// levels of calls and a method chain; each scene then reads the values
/// after its own map has taken the union.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_power_on_param_shapes() {
    let src = format!(
        r#"{HEAD}record R {{ m: t.Tile = t.empty }}
fn dflt(x: i16, m: map = two) -> t.Tile {{ return tile_at(m, x, 0) }}
fn inner(m: map) -> t.Tile {{
  var q: map = m
  var r: t.Tile = tile_at(q, 0, 0)
  repeat 1 {{ r = tile_at(m, 0, 0) }}
  return r
}}
fn outer(x: i16, m: map) -> t.Tile {{
  var r: t.Tile = inner(m)
  repeat x {{ r = inner(m) }}
  return r
}}
fn pick(i: u8) -> t.Tile {{
  let all: map[2] = [one, three]
  var r: t.Tile = t.empty
  for m in all {{ if i > 0 {{ r = inner(m) }} }}
  return r
}}
var a: t.Tile = dflt(0)
var b: t.Tile = outer(1, three)
var c: t.Tile = pick(1)
var d: t.Tile = t.empty
var e: t.Tile = t.empty
var f: t.Tile = t.empty
scene A {{
  map one
  every frame {{ d = a; e = b; f = c }}
  wait 2
  goto B
}}
scene B {{
  map two
  every frame {{ d = tile_at(two, 0, 0) }}
  wait 2
  goto C
}}
scene C {{
  map three
  every frame {{ d = tile_at(three, 1, 0) }}
}}
start A
"#
    );
    must_agree("rv4-power", &src, &ticks(10));
}

/// Choosing scenes: a constant index, a doubled option, the start scene a
/// choosing one, a helper proc writing `map` and named maps from both a
/// naming and a choosing scene.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_chosen_shapes() {
    let src = format!(
        r#"{HEAD}let L: map[3] = [two, two, one]
var k: u8 = 0
var d: t.Tile = t.empty
var e: t.Tile = t.empty
var f: t.Tile = tile_at(one, 0, 0)
proc mark(m: map, x: i16) {{
  var i: i16 = x
  repeat 1 {{ settile(m, i, 0, t.wall); i += 1 }}
}}
fn look(m: map) -> t.Tile {{
  var r: t.Tile = tile_at(m, 1, 0)
  repeat 1 {{ r = tile_at(m, 1, 0) }}
  return r
}}
scene P {{
  map L[k]
  every frame {{
    d = look(map)
    e = look(one)
    f = look(two)
  }}
  mark(map, 1)
  wait 2
  mark(map, 2)
  wait 2
  k += 1
  if k < 3 {{ goto P }}
  goto N
}}
scene N {{
  map one
  every frame {{ d = look(map); e = look(one) }}
  mark(map, 1)
  wait 2
  goto M
}}
scene M {{
  map two
  every frame {{ d = look(map); e = look(two) }}
  mark(two, 3)
  wait 2
  k = 2
  goto P seamless
}}
start P
"#
    );
    streams_as_the_interpreter("rv4-shapes", &src, 40, &every(2, 40, &[1, 3, 5]));
}

/// A map named by one scene and chosen by another: a kind writes `map` in
/// both, a task writes through its parameter, entry seamless and cut.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_chosen_writes_by_kind_task_and_cut() {
    let src = r#"game P { target: dmg, edition: 1 }
tiles t (empty, coin, wall)
map one cell 8 ram legend { '.': empty, 'o': coin, '#': wall } """
o.o.o.
......
......
"""
map two cell 8 ram legend { '.': empty, 'o': coin, '#': wall } """
.#.#.#
......
......
"""
let LEVELS: map[2] = [one, two]
var level: u8 = 0
var a: t.Tile = t.empty
var b: t.Tile = t.empty
var c: t.Tile = t.empty
task paint(m: map, x: i16) {
  wait 1
  settile(m, x, 2, t.wall)
  wait 1
  repaint(m, x, 2)
}
actor Dig 8x8 {
  x: i16 = 0
  loop {
    settile(Play.map, x, 1, t.coin)
    x += 1
    yield
    if x == 4 { x = 0 }
  }
}
pool digs: Dig[1]
scene Title {
  map one
  every frame { a = tile_at(one, 1, 1) }
  await paint(map, 2)
  wait 2
  goto Play seamless
}
scene Play {
  map LEVELS[level]
  spawn Dig(x: 1) in digs
  every frame {
    a = tile_at(one, 1, 1)
    b = tile_at(two, 2, 1)
    c = tile_at(map, 2, 2)
  }
  await paint(map, 3)
  wait 3
  level = 1 - level
  if level == 1 { goto Play seamless }
  goto Title seamless
}
scene Other {
  map two
  wait 1
  goto Title
}
start Other
"#;
    streams_as_the_interpreter("rv4-chosen", src, 60, &every(3, 60, &[1, 2, 7, 8, 11]));
}

/// Pools of big records: recycle, `on hit`, events and a walk with `break`
/// that waits.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_big_records_recycle_hits_and_events() {
    for n in [183u32, 233] {
        let src = format!(
            r"game P {{ target: dmg, edition: 1 }}
event E(k: u8)
var n: u16 = 0
var h: u16 = 0
var i: u8 = 0
actor T 8x8 {{
  cells: u8[{n}]
  v: u8 = 3
  on E(k) {{
    yield
    cells[1] +%= k
    h +%= cells[1] as u16 +% v as u16
  }}
  loop {{ cells[0] += 1; yield }}
}}
actor U 8x8 {{
  w: u8 = 1
  on hit T as other {{ h +%= other.v as u16 *% 100 }}
  loop {{ yield }}
}}
pool ts: T[3] recycle
pool us: U[1]
scene S {{
  spawn U(pos: (0, 0)) in us
  loop {{
    i += 1
    spawn T(pos: (20, 0), v: i) in ts
    if i % 4 == 0 {{ spawn T(pos: (0, 0), v: i) in ts }}
    emit E(i)
    for t in ts {{
      if t.v % 3 == 0 {{ break }}
      n +%= t.v as u16
      n +%= t.cells[0] as u16
    }}
    yield
  }}
}}
start S
"
        );
        must_agree(&format!("rv4-rec{n}"), &src, &ticks(40));
    }
}

/// Binders in a `par` and a `finally` aborted by a kill and by a scene
/// change, with two handlers of one event in one owner.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_binders_aborted_and_doubled() {
    let src = r"game P { target: dmg, edition: 1 }
event E(k: u8)
var n: u16 = 0
var m: u16 = 0
var i: u8 = 0
actor T 8x8 {
  v: u8 = 1
  on E(k) {
    yield
    race {
      wait 6
      n +%= k as u16
    } with {
      wait 5
      n +%= k as u16 *% 7
    } finally {
      m +%= k as u16 +% v as u16
    }
  }
  on E(k) when k % 2 == 0 {
    yield
    race { wait 9 } with { wait 12 } finally { m +%= k as u16 *% 1000 }
  }
  loop { yield }
}
pool ts: T[2]
scene S {
  on E(k) {
    yield
    race { wait 20 } with { wait 25 } finally { m +%= k as u16 *% 300 }
  }
  spawn T(pos: (0, 0), v: 4) in ts
  spawn T(pos: (8, 0), v: 5) in ts
  loop {
    i += 1
    emit E(i)
    yield
    if i == 4 { if let t = ts.first { kill t } }
    if i == 11 { goto R }
  }
}
scene R {
  every frame { n +%= 1 }
  wait 3
  goto S
}
start S
";
    must_agree("rv4-abort", src, &ticks(40));
}

/// A `par` whose first branch ends first, in a handler fired again while the
/// later branch runs: scene `on E`, `on press`, `on every`.
#[test]
#[ignore = "red: leaf MEpsbB, a handler re-fired while a par's later branch runs"]
fn a_handler_stays_busy_while_a_pars_later_branch_runs() {
    let scene = |head: &str, fire: &str| {
        format!(
            "game P {{ target: dmg, edition: 1 }}
event E
var n: u16 = 0
var i: u8 = 0
scene S {{
  {head} {{
    yield
    par {{ wait 3
 n +%= 1 }} with {{ wait 5
 n +%= 100 }}
  }}
  loop {{
    i += 1
    {fire}
    yield
  }}
}}
start S
"
        )
    };
    let keys = format!(
        r#"{{"ticks": 24, "keys": [{}], "pokes": []}}"#,
        (0..11)
            .map(|k| format!(r#"[{}, ["a"]], [{}, []]"#, 2 * k + 1, 2 * k + 2))
            .collect::<Vec<_>>()
            .join(", ")
    );
    let cases = [
        ("scene-on", scene("on E", "emit E"), ticks(20)),
        ("press", scene("on press a", ""), keys),
        ("every", scene("every 2", ""), ticks(20)),
    ];
    let mut bad = Vec::new();
    for (name, src, input) in cases {
        let name = format!("rv4r-{name}");
        let r = std::panic::catch_unwind(|| must_agree(&name, &src, &input));
        if r.is_err() {
            bad.push(name.clone());
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}
