//! Leaf Ei0QfK, the second half (default_stops.rs has the first): defaults
//! that kill, spawn and emit where the spawner is not a statement in a
//! trail: a map's legend, a streamed point, a scene's start, an emit that
//! kills the new actor, a `for` item.

use crate::rv114_probes::{must_agree, ticks};

const PRESS: &str = r#"{"ticks": 5, "keys": [[1, ["a"]], [2, []]], "pokes": []}"#;

/// A map's legend spawns run the kind's defaults too: one kind's default
/// kills its own actor, so the legend makes it dead and its slot is free
/// again in phase 5; another's spawns a third kind and bumps a counter,
/// in legend order.
const LEGEND: &str = r#"game DefaultLegend { target: dmg, edition: 1 }
tiles tt (empty, wall)
map lv cell 8 legend {
  '.': empty, '#': wall,
  'z': empty spawn Zap in zaps, 'p': empty spawn Par in pars,
} """
#z.p.p#
#######
"""
var n: u8 = 0
var seen: u16 = 0
var zruns: u8 = 0
proc zap(z: Zap) -> u8 {
  kill z
  return 1
}
proc bump() -> u8 {
  n += 1
  return n
}
proc make() -> u8 {
  spawn Kid in kids
  let b = bump()
  return b
}
actor Zap 8x8 {
  x: u8 = zap(self)
  loop {
    zruns += 1
    yield
  }
}
pool zaps: Zap[2]
actor Kid 8x8 {
  loop {
    seen += 1
    yield
  }
}
pool kids: Kid[3]
actor Par 8x8 {
  p: u8 = make()
  loop {
    seen += 10
    yield
  }
}
pool pars: Par[2]
scene S {
  map lv
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_legend_spawn_runs_defaults_that_kill_and_spawn() {
    must_agree("dstop-legend", LEGEND, &ticks(6));
}

/// A default registers its own actor in a `var`, then emits, and the
/// handler kills it through the `var`: the new actor dies mid-default (the
/// emit stops the defaults there), and a later default stays zero.
const SELF_BY_EMIT: &str = r#"game DefaultSelfEmit { target: dmg, edition: 1 }
var cur: K? = none
var after: u8 = 0
var runs: u8 = 0
proc reg(k: K) -> u8 {
  cur = k
  emit boom
  return 7
}
actor K 8x8 {
  a: u8 = 2
  x: u8 = reg(self)
  y: u8 = 5
  loop {
    runs += 1
    yield
  }
}
pool ks: K[2]
scene S {
  on boom {
    if let k = cur {
      kill k
    }
  }
  let b = spawn K(a: 3) in ks
  after = 1
  wait 1
  spawn K in ks
  after = 2
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_default_whose_emit_kills_its_own_actor_ends_the_defaults() {
    must_agree("dstop-self-emit", SELF_BY_EMIT, &ticks(5));
}

/// The spawner is a `for` item of a pool when its default's spawn kills
/// it: the walk's base is left and the trail stops.
const FOR_ITEM: &str = r#"game DefaultForItem { target: dmg, edition: 1 }
var after: u8 = 0
var n: u8 = 0
pool es: E[2]
proc doom() -> u8 {
  for e in es {
    kill e
  }
  return 1
}
actor K 8x8 {
  x: u8 = doom()
  loop { yield }
}
pool ks: K[2]
actor E 8x8 {
  on press a {
    n += 1
    let b = spawn K in ks
    after += 1
  }
  loop { yield }
}
scene S {
  spawn E in es
  spawn E in es
  loop { yield }
}
start S
"#;

#[test]
fn a_default_that_kills_every_pool_member_stops_each_spawner() {
    must_agree("dstop-for-item", FOR_ITEM, PRESS);
}

/// A streamed map's points run defaults as well: a point whose default
/// kills its actor is made dead, and one entering the band later spawns a
/// kind whose default spawns another.
fn streamed() -> String {
    let rows = crate::spawns::rows(&["..z......................p........."], 40, 18);
    r#"game DefaultStream { target: dmg, edition: 1 }
tiles ts (empty)
var t: u8 = 0
var seen: u16 = 0
var zruns: u8 = 0
proc zap(z: Zap) -> u8 {
  kill z
  return 1
}
proc make() -> u8 {
  spawn Kid in kids
  return 2
}
actor Zap 8x8 {
  x: u8 = zap(self)
  loop {
    zruns += 1
    yield
  }
}
pool zaps: Zap[2]
actor Kid 8x8 {
  loop {
    seen += 1
    yield
  }
}
pool kids: Kid[3]
actor Par 8x8 {
  p: u8 = make()
  loop {
    seen += 10
    yield
  }
}
pool pars: Par[2]
map wide cell 8 legend { '.': empty, 'z': empty spawn Zap in zaps, 'p': empty spawn Par in pars } """
@ROWS@
"""
scene Level {
  map wide
  every frame {
    t += 1
    if t <= 40 {
      camera.x += 4
    }
  }
  wait 9999
}
start Level
"#
    .replace("@ROWS@", &rows)
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_streamed_points_defaults_kill_and_spawn() {
    must_agree("dstop-stream", &streamed(), &ticks(50));
}

/// A scene's own defaults emit and spawn: its handler runs at the scene's
/// start, before the legend, and a kind with no other spawn is made there.
const SCENE_EMITS: &str = r#"game SceneEmits { target: dmg, edition: 1 }
var heard: u8 = 0
var seen: u8 = 0
actor K 8x8 {
  loop {
    seen += 1
    yield
  }
}
pool ks: K[2]
proc shout() -> u8 {
  emit ping
  spawn K in ks
  emit ping
  return heard
}
scene S {
  w: u8 = shout()
  x: u8 = w + heard
  on ping {
    heard += 1
    for k in ks {
      kill k
    }
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_scene_default_that_emits_and_spawns_runs_its_handlers_at_the_start() {
    must_agree("dstop-scene-emits", SCENE_EMITS, &ticks(5));
}
