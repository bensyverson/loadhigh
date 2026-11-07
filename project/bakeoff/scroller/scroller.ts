// Game 6 — scrolling platformer (camera, streaming, banking), in Elm-TS revision 2.
// Game 3's physics, walkers, coins, lives and death carry over; see specs.md §3 and §6.
import {
  game, u8, i8, u16, i16, fx, pos, v2, vel2, Pool, Map, assets, Io, View,
  overlaps, move, tile, settile, tiles_under, cells_under, load, play, clamp, min, max, sign,
  int, // INVENTED (see sx below)
} from "gbhl";

const A = assets({
  sprites: { hero: "16x16 idle run1 run2 jump fall dead", walker: "16x16 walk1 walk2 squashed", lift: "24x8" },
  tiles: ["sky", "ground", "plat", "spikes", "gold", "door", "door_open", "flag", "flag_on"],
  animtiles: { water: { frames: ["water1", "water2", "water3", "water4"], every: 16 } }, // INVENTED: Elm-TS spelling of common.md's animtiles
  sfx: ["coin", "stomp", "open"],
  bank: "auto", // INVENTED: a bank for tile graphics (common.md gives `bank` only to maps)
});

const CAM_MAX: pos = 864;  // 128 tiles * 8 - 160
const COINS: u8 = 8;
const DOOR2_X: u8 = 124;   // level 2's door (top cell); it opens when its 8 coins are in
const DOOR2_Y: u8 = 13;
const SOLID = ["ground"] as const;
const ONEWAY = ["plat"] as const;

// Lower case is where a lift starts, upper case its far end; both are spawn records, paired below.
const LEGEND = {
  ".": "sky", "#": "ground", "=": "plat", "^": "spikes", "~": "water", "o": "gold", "C": "flag",
  "@": "spawn hero", "w": "spawn walker",
  "a": "spawn lift_a", "A": "spawn end_a", "b": "spawn lift_b", "B": "spawn end_b",
} as const;

// INVENTED: Map's third argument, { bank }, spelling common.md's `bank auto`.
const level1 = Map({ ...LEGEND, "D": "door_open" }, `
#{.*126}#
#{.*126}#
#{.*126}#
#{.*126}#
#{.*126}#
#{.*98}o{.*27}#
#{.*91}B{.*34}#
#{.*97}##{.*27}#
#{.*97}##{.*27}#
#{.*69}o{.*27}##{.*27}#
#{.*11}oo{.*84}##{.*27}#
#{.*9}{=*6}{.*32}{#*4}{.*46}##{.*14}{=*4}{.*9}#
#{.*24}o{.*14}oo{.*6}{#*4}{.*10}a{.*14}A{.*20}##{.*10}o{.*16}#
#.@{.*17}w{.*24}w..{#*4}{.*46}##{.*5}w{.*12}w{.*5}D..#
#{.*29}^^^{.*15}{#*4}{.*32}C{.*7}b{.*5}##{.*24}D..#
{#*62}{~*18}{#*48}
{#*128}`, { bank: "auto" });

const level2 = Map({ ...LEGEND, "D": "door" }, `
#{.*126}#
#{.*126}#
#{.*126}#
#{.*126}#
#{.*126}#
#{.*126}#
#{.*126}#
#{.*126}#
#{.*126}#
#{.*23}oo{.*46}o{.*31}oo{.*21}#
#{.*21}{=*6}{.*43}###{.*53}#
#{.*45}##{.*56}##{.*21}#
#{.*17}o{.*23}o...##{.*8}a{.*11}A{.*7}b{.*5}B{.*21}##{.*8}o{.*12}#
#.@{.*12}w{.*22}w{.*7}##{.*42}w{.*13}##{.*4}w{.*13}D..#
#{.*29}{^*4}{.*12}##{.*4}C{.*41}^^{.*8}##{.*18}D..#
{#*8}{~*4}{#*44}{~*30}{#*42}
{#*128}`, { bank: "auto" });

const LEVELS = [level1, level2];

type Hero = {
  pos: v2; size: [u8, u8]; hitbox: [u8, u8, u8, u8]; vel: vel2;
  grounded: boolean; air: u8; buf: u8; run: u8; flip: boolean;
  riding: Lift | null;        // INVENTED: model fields that reference other model objects (or null)
  respawn: v2;
};
type Lift = { pos: v2; size: [u8, u8]; start: v2; end: v2; step: vel2 };
type Spawn = { pos: v2; state: "ready" | "live" | "gone" };
type Walker = { pos: v2; size: [u8, u8]; vel: vel2; dir: i8; flip: boolean; flat: u8; anim: u8; home: Spawn };

type Model = {
  scene: "play" | "dying" | "gameover" | "win";
  level: u8;
  lives: u8;
  coins: u8;
  camx: pos;                  // map x at the screen's left edge
  cut: boolean;               // the camera just jumped: spawners anywhere in the band may wake
  dying: u8;
  hero: Hero;
  lifts: Pool<Lift, 4>;
  spawns: Pool<Spawn, 8>;
  walkers: Pool<Walker, 6>;
};

// v2 is an object, so assigning one aliases it; positions taken from elsewhere are copied.
const cp = (p: v2): v2 => ({ x: p.x, y: p.y });
const cell = (x: u8, y: u8): v2 => ({ x: x * 8, y: y * 8 });

function newHero(at: v2): Hero {
  return { pos: cp(at), size: [16, 16], hitbox: [12, 15, 2, 1], vel: { x: 0, y: 0 },
           grounded: false, air: 0, buf: 0, run: 0, flip: false, riding: null, respawn: cp(at) };
}

function startLevel(m: Model, level: u8) {
  const map = LEVELS[level];
  load(map);                  // back to its literal: coins and door as authored
  m.level = level; m.coins = 0; m.camx = 0; m.cut = true; m.scene = "play";
  m.lifts.clear(); m.spawns.clear(); m.walkers.clear();
  for (const s of map.spawns) {
    if (s.kind === "hero") m.hero = newHero(s.pos);
    else if (s.kind === "walker") m.spawns.spawn({ pos: cp(s.pos), state: "ready" });
    else if (s.kind === "lift_a" || s.kind === "lift_b") {
      const want = s.kind === "lift_a" ? "end_a" : "end_b";
      for (const e of map.spawns) if (e.kind === want) {
        m.lifts.spawn({ pos: cp(s.pos), size: [24, 8], start: cp(s.pos), end: cp(e.pos),
                        step: { x: sign(e.pos.x - s.pos.x) * 0.5, y: sign(e.pos.y - s.pos.y) * 0.5 } });
      }
    }
  }
}

function newGame(m: Model) { m.lives = 3; startLevel(m, 0); }

// ------------------------------------------------------------------ update, in order

function stepLifts(m: Model) {
  const map = LEVELS[m.level];
  for (const l of m.lifts.live) {
    l.pos.x += l.step.x; l.pos.y += l.step.y;
    if (m.hero.riding === l) {  // carry the rider through move(), so a lift can't push it into a wall
      const vx = m.hero.vel.x, vy = m.hero.vel.y;
      m.hero.vel = { x: l.step.x, y: l.step.y };
      move(m.hero, map, { solid: SOLID }); // INVENTED: common.md's keyword arguments as an options object
      m.hero.vel = { x: vx, y: vy };
    }
    if ((l.pos.x === l.end.x && l.pos.y === l.end.y) || (l.pos.x === l.start.x && l.pos.y === l.start.y)) {
      l.step.x = -l.step.x; l.step.y = -l.step.y;
    }
  }
}

function stepWalkers(m: Model) {
  const map = LEVELS[m.level];
  for (const w of m.walkers.live) {
    if (w.flat > 0) {         // squashed: shown 30 frames, then gone
      if (w.flat === 1) m.walkers.kill(w); else w.flat -= 1;
      continue;
    }
    if (w.pos.x + 16 < m.camx - 32 || w.pos.x > m.camx + 192) { // 4 tiles off either edge
      w.home.state = "ready";
      m.walkers.kill(w);
      continue;
    }
    w.vel.x = 0.5 * w.dir;    // move() zeroes vel.x at a wall, so the heading lives in dir
    const r = move(w, map, { solid: SOLID });
    const below = tile(map, (w.dir > 0 ? w.pos.x + 16 : w.pos.x - 1) / 8, (w.pos.y + 16) / 8);
    if (r.hitx || (below !== "ground" && below !== "plat")) { w.dir = -w.dir; w.flip = w.dir < 0; }
    w.anim += 1;
  }
}

function die(m: Model) {
  m.scene = "dying"; m.dying = 90;
  m.hero.vel = { x: 0, y: -3 }; m.hero.riding = null;
}

function stepHero(m: Model, io: Io) {
  const h = m.hero, map = LEVELS[m.level];
  // velocities first ...
  if (io.dpad.x !== 0) { h.vel.x = clamp(h.vel.x + 0.125 * io.dpad.x, -1.5, 1.5); h.flip = io.dpad.x < 0; }
  else if (h.vel.x > 0) h.vel.x = max(h.vel.x - 0.25, 0);
  else if (h.vel.x < 0) h.vel.x = min(h.vel.x + 0.25, 0);
  if (io.pressed.a) h.buf = 5;
  if (h.buf > 0 && h.air <= 6) { h.vel.y = -4; h.buf = 0; h.air = 7; } // replaces gravity; spends coyote time
  else h.vel.y = min(h.vel.y + 0.25, 4);
  if (io.released.a && h.vel.y < -1) h.vel.y = -1;
  if (h.buf > 0) h.buf -= 1;

  // ... then position
  const feet = h.pos.y + 16;
  h.grounded = move(h, map, { solid: SOLID, oneway: ONEWAY }).ground;
  h.riding = null;
  if (h.vel.y >= 0) for (const l of m.lifts.live) { // a lift is one-way from above, like '='
    if (feet <= l.pos.y && h.pos.y + 16 >= l.pos.y && h.pos.x + 14 > l.pos.x && h.pos.x + 2 < l.pos.x + 24) {
      h.pos.y = l.pos.y - 16; h.vel.y = 0; h.grounded = true; h.riding = l;
    }
  }
  h.air = h.grounded ? 0 : min(h.air + 1, 7);
  h.run = h.grounded && h.vel.x !== 0 ? h.run + 1 : 0;

  // what it touches
  const under = tiles_under(h, map);
  if (under.has("spikes") || under.has("water")) return die(m); // INVENTED: the tile-kind set's .has
  for (const c of cells_under(h, map, "gold")) {
    settile(map, c.x, c.y, "sky"); // persists when the column scrolls away and back
    m.coins += 1; play("coin");
    if (m.level === 1 && m.coins === COINS) {
      settile(map, DOOR2_X, DOOR2_Y, "door_open"); settile(map, DOOR2_X, DOOR2_Y + 1, "door_open"); play("open");
    }
  }
  for (const c of cells_under(h, map, "flag")) {
    settile(map, c.x, c.y, "flag_on");
    h.respawn = { x: c.x * 8, y: c.y * 8 - 8 };
  }
  for (const w of m.walkers.live) {
    if (w.flat > 0 || !overlaps(h, w)) continue;
    if (h.vel.y > 0 && h.pos.y + 16 <= w.pos.y + 4) { w.flat = 30; w.home.state = "gone"; h.vel.y = -3; play("stomp"); }
    else return die(m);
  }
  if (under.has("door_open")) {
    if (m.level === 0) startLevel(m, 1); // level 2 needs no coins
    else m.scene = "win";
  }
}

function stepDeath(m: Model) {
  const h = m.hero;
  h.pos.y += h.vel.y;         // the hop's first frame moves -3, later frames add gravity first
  h.vel.y = min(h.vel.y + 0.25, 4);
  m.dying -= 1;
  if (m.dying > 0) return;
  m.lives -= 1;
  if (m.lives === 0) { m.scene = "gameover"; return; }
  h.pos = cp(h.respawn); h.vel = { x: 0, y: 0 }; h.air = 0; h.buf = 0; h.flip = false;
  m.scene = "play";
  m.cut = true;               // follow() may jump the camera a whole screen: a cut the runtime must redraw
}

function follow(m: Model) {   // dead zone: the hero's center stays between screen x 64 and 96
  const c = m.hero.pos.x + 8 - m.camx;
  if (c > 96) m.camx = clamp(m.hero.pos.x + 8 - 96, 0, CAM_MAX);
  else if (c < 64) m.camx = clamp(m.hero.pos.x + 8 - 64, 0, CAM_MAX);
}

function stepSpawns(m: Model) { // a cell within 2 tiles of the screen, but not on it (no pop-in) unless the camera cut
  for (const s of m.spawns.live) {
    if (s.state !== "ready") continue;
    const x = s.pos.x;
    const band = x > m.camx - 24 && x < m.camx + 176;
    const seen = x > m.camx - 16 && x < m.camx + 160;
    if (band && (m.cut || !seen) &&
        m.walkers.spawn({ pos: cp(s.pos), size: [16, 16], vel: { x: -0.5, y: 0 }, dir: -1, flip: true, flat: 0, anim: 0, home: s }))
      s.state = "live";
  }
  m.cut = false;
}

// ------------------------------------------------------------------ view helpers

type HeroFrame = "idle" | "run1" | "run2" | "jump" | "fall" | "dead";
function heroFrame(m: Model): HeroFrame {
  const h = m.hero;
  if (m.scene === "dying") return "dead";
  if (!h.grounded) return h.vel.y < 0 ? "jump" : "fall";
  if (h.vel.x === 0) return "idle";
  return ((h.run - 1) / 8) % 2 === 0 ? "run1" : "run2"; // run is 1 on the first running frame
}

// Screen position of a map position: whole pixels on both sides, so sprites stay locked to the
// background, and one row down for the HUD band.
// INVENTED: int(p) truncates a pos to whole pixels (common.md names no such function).
const sx = (m: Model, p: v2): i16 => int(p.x) - int(m.camx);
const sy = (p: v2): i16 => int(p.y) + 8;

export default game<Model>({
  target: "dmg",
  maps: { level1, level2 },
  init: () => {
    const m: Model = {
      scene: "play", level: 0, lives: 3, coins: 0, camx: 0, cut: true, dying: 0,
      hero: newHero(cell(2, 13)), lifts: Pool(4), spawns: Pool(8), walkers: Pool(6),
    };
    newGame(m);
    return m;
  },
  update(m, io) {
    if (m.scene === "gameover" || m.scene === "win") { if (io.pressed.start) newGame(m); return; }
    stepLifts(m);             // lifts first, carrying a rider ...
    stepWalkers(m);           // ... walkers (a stomp's 30 frames start counting next frame) ...
    if (m.scene === "play") stepHero(m, io); else stepDeath(m); // ... the hero against both ...
    if (m.scene !== "play" && m.scene !== "dying") return;
    follow(m);                // ... the camera from where the hero ended up ...
    stepSpawns(m);            // ... and spawning from where the camera ended up.
  },
  view(m, v) {                // a view that shows no map is a blank screen
    if (m.scene === "gameover") { v.center("GAME OVER", 8); return; }
    if (m.scene === "win") { v.center("YOU WIN", 8); return; }
    v.hud("top", 1);
    v.text(`♥${m.lives}  ●${m.coins}/8`, 0, 0, { layer: "hud" }); // INVENTED: a template string (the subset allows only literals); the runtime is assumed to skip unchanged cells
    v.map(LEVELS[m.level], { x: m.camx, y: 0 }); // INVENTED: the camera argument's shape
    // CANNOT: X7 — the view describes the screen, not the writes; nothing here can state or read the per-frame VRAM budget, or order HUD, settile and column writes against it.
    for (const l of m.lifts.live) v.sprite("lift", 0, sx(m, l.pos), sy(l.pos));
    for (const w of m.walkers.live)
      v.sprite("walker", w.flat > 0 ? "squashed" : (w.anim / 8) % 2 === 0 ? "walk1" : "walk2", sx(m, w.pos), sy(w.pos), w.flip);
    v.sprite("hero", heroFrame(m), sx(m, m.hero.pos), sy(m.hero.pos), m.hero.flip);
  },
});
