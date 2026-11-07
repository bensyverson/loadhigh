// Starfall — game 5, the vertical shmup, in Elm-TS.
// Positions are sprite top-left corners in screen pixels; spawn x in the wave table is pos.x.
// NOTE: common.md's fx tops out at 127.996, but x reaches 144 and y 128; this file assumes the
// compiler widens positions (see strain.md).
import {
  game, u8, i8, u16, fx, v2, Pool, Map, assets, Io, View,
  sin, aim, rotate, clamp, play, load, clear, flicker,
} from "gbhl";

const A = assets({
  sprites: {
    ship: "16x16 center bank", shot: "8x8", ebullet: "8x8", dart: "16x16",
    turret: "16x16", boss: "32x32", boom: "16x16 f1 f2 f3 f4",
  },
  tiles: ["space", "star1", "star2"],
  sfx: ["shoot", "boom"],
  palettes: ["flash"],
});

// ---------------------------------------------------------------- data

type Kind = "dart" | "turret" | "boss";
type Spawn = { at: u8; kind: Kind; x: u8 };          // `at`: frames after the wave starts
type Wave = { t: u16; spawns: Spawn[] };

// Each wave starts at the later of its time and "previous wave fully spawned and all gone".
const WAVES: Wave[] = [
  { t: 60, spawns: [
    { at: 0, kind: "dart", x: 24 }, { at: 20, kind: "dart", x: 48 }, { at: 40, kind: "dart", x: 72 },
    { at: 60, kind: "dart", x: 96 }, { at: 80, kind: "dart", x: 120 } ] },
  { t: 360, spawns: [ { at: 0, kind: "turret", x: 40 }, { at: 0, kind: "turret", x: 120 } ] },
  { t: 600, spawns: [
    { at: 0, kind: "dart", x: 80 },
    { at: 15, kind: "dart", x: 64 }, { at: 15, kind: "dart", x: 96 },
    { at: 30, kind: "dart", x: 48 }, { at: 30, kind: "dart", x: 112 } ] },
  { t: 900, spawns: [ { at: 0, kind: "boss", x: 64 } ] },
];

const HP: Record<Kind, u8> = { dart: 1, turret: 4, boss: 30 };
const PTS: Record<Kind, u16> = { dart: 100, turret: 300, boss: 5000 };
const SIZE: Record<Kind, u8> = { dart: 16, turret: 16, boss: 32 };
const RESPAWN: v2 = { x: 72, y: 120 };                // bottom center

// ---------------------------------------------------------------- model

type Ship = { pos: v2; dx: i8; cool: u8; invuln: u8; down: u8 };  // down > 0: exploding
type Shot = { pos: v2 };
type Bullet = { pos: v2; vel: v2 };
type Boom = { pos: v2; age: u8 };
type Enemy = {
  kind: Kind; pos: v2; hp: u8; age: u16;
  x0: fx;              // dart: sine center
  dir: i8; cd: u8;     // boss: heading and fire countdown
  flash: boolean;      // boss: hit this frame
};

type Model = {
  scene: "title" | "play" | "clear" | "over";
  t: u8;               // STAGE CLEAR countdown
  paused: boolean;
  clock: u16;          // wave clock; doesn't run while paused
  sy: u8;              // background scroll; u8 wraps at 256 px = 32 tiles
  wave: u8;            // waves started so far
  waveAt: u16;         // clock when the current wave started
  spawned: u8;         // entries of the current wave spawned so far
  score: u16;
  lives: u8;
  ship: Ship;
  shots: Pool<Shot, 4>;
  bullets: Pool<Bullet, 12>;
  enemies: Pool<Enemy, 8>;
  booms: Pool<Boom, 8>;
};

// ---------------------------------------------------------------- helpers

const at = (p: v2, dx: fx, dy: fx): v2 => ({ x: p.x + dx, y: p.y + dy });

const hit = (a: v2, aw: u8, ah: u8, b: v2, bw: u8, bh: u8): boolean =>
  a.x < b.x + bw && b.x < a.x + aw && a.y < b.y + bh && b.y < a.y + ah;

function fire(m: Model, from: v2, deg: i8) {      // from a center point at the ship's center
  const vel = rotate(aim(from, at(m.ship.pos, 8, 8), 1.5), deg);
  m.bullets.spawn({ pos: at(from, -4, -4), vel });
}

function boom(m: Model, pos: v2) {
  m.booms.spawn({ pos, age: 0 });
  play("boom");
}

function hurt(m: Model) {
  const s = m.ship;
  if (s.down > 0 || s.invuln > 0) return;
  m.lives--;
  s.down = 16;
  boom(m, at(s.pos, 0, 0));
}

function start(m: Model) {
  m.scene = "play"; m.paused = false;
  m.clock = 0; m.sy = 0; m.wave = 0; m.waveAt = 0; m.spawned = 0;
  m.score = 0; m.lives = 3;
  m.ship = { pos: { x: RESPAWN.x, y: RESPAWN.y }, dx: 0, cool: 0, invuln: 0, down: 0 };
  m.shots.clear(); m.bullets.clear(); m.enemies.clear(); m.booms.clear();  // INVENTED: Pool.clear()
  load("stars");
}

function leave(m: Model, scene: "title" | "clear" | "over") {
  m.scene = scene;
  m.t = 180;
  clear();
}

// ---------------------------------------------------------------- per-frame pieces

// Returns false when the last life has just run out.
function steerAndFire(m: Model, io: Io): boolean {
  const s = m.ship;
  if (s.invuln > 0) s.invuln--;
  if (s.down > 0) {
    if (--s.down > 0) return true;
    if (m.lives === 0) { leave(m, "over"); return false; }
    s.pos = { x: RESPAWN.x, y: RESPAWN.y };              // a copy: v2 is a record, and pos is mutated in place
    s.invuln = 120;
    return true;
  }
  s.pos.x = clamp(s.pos.x + io.dpad.x * 1.5, 0, 144);   // diagonals not normalized
  s.pos.y = clamp(s.pos.y + io.dpad.y * 1.5, 8, 128);
  s.dx = io.dpad.x;
  if (!io.held.a) { s.cool = 0; return true; }
  if (s.cool === 0) {
    if (m.shots.spawn({ pos: at(s.pos, 4, -8) })) play("shoot");
    s.cool = 8;
  }
  s.cool--;
  return true;
}

function runWaves(m: Model) {
  const prev = m.wave > 0 ? WAVES[m.wave - 1] : undefined;
  const prevDone = !prev || m.spawned === prev.spawns.length;
  if (m.wave < WAVES.length && m.clock >= WAVES[m.wave].t && prevDone && m.enemies.count === 0) {  // INVENTED: Pool.count
    m.wave++; m.waveAt = m.clock; m.spawned = 0;
  }
  if (m.wave === 0) return;
  const w = WAVES[m.wave - 1];
  while (m.spawned < w.spawns.length && w.spawns[m.spawned].at <= m.clock - m.waveAt) {
    const sp = w.spawns[m.spawned++];
    const y = sp.kind === "boss" ? -32 : -16;
    m.enemies.spawn({ kind: sp.kind, pos: { x: sp.x, y }, hp: HP[sp.kind], age: 0,
                      x0: sp.x, dir: 1, cd: 60, flash: false });
  }
  if (m.wave === WAVES.length && m.spawned === w.spawns.length
      && m.enemies.count === 0 && m.booms.count === 0) leave(m, "clear");
}

function stepBoss(m: Model, b: Enemy) {
  if (b.age <= 120) { b.pos.y = -32 + 56 * b.age / 120; return; }   // entry: y -32 -> 24
  const phase2 = b.hp <= 15;
  b.pos.x += (phase2 ? 1.0 : 0.5) * b.dir;
  if (b.pos.x <= 0) { b.pos.x = 0; b.dir = 1; }
  else if (b.pos.x >= 128) { b.pos.x = 128; b.dir = -1; }
  if (--b.cd > 0) return;
  const c = at(b.pos, 16, 16);
  if (phase2) { fire(m, c, -20); fire(m, c, 0); fire(m, c, 20); b.cd = 40; }
  else { fire(m, c, 0); b.cd = 60; }
}

function moveAll(m: Model) {
  for (const s of m.shots.live) {
    s.pos.y -= 4;
    if (s.pos.y < -8) m.shots.kill(s);                   // INVENTED: Pool.kill(item), safe inside .live
  }
  for (const b of m.bullets.live) {
    b.pos = at(b.pos, b.vel.x, b.vel.y);
    if (b.pos.x < -8 || b.pos.x > 160 || b.pos.y < -8 || b.pos.y > 144) m.bullets.kill(b);
  }
  for (const e of m.enemies.live) {
    e.age++;
    e.flash = false;
    switch (e.kind) {
      case "dart": e.pos = { x: e.x0 + 24 * sin(e.age, 120), y: e.pos.y + 1 }; break;
      case "turret":
        e.pos.y += 0.25;
        if (e.age % 45 === 0) fire(m, at(e.pos, 8, 8), 0);
        break;
      case "boss": stepBoss(m, e); break;
    }
    if (e.pos.y > 144) m.enemies.kill(e);
  }
  for (const x of m.booms.live) if (++x.age >= 16) m.booms.kill(x);
}

function collide(m: Model) {
  for (const s of m.shots.live) {
    for (const e of m.enemies.live) {
      const n = SIZE[e.kind];
      if (!hit(s.pos, 8, 8, e.pos, n, n)) continue;
      m.shots.kill(s);
      e.hp--;
      e.flash = e.kind === "boss";
      if (e.hp === 0) {
        m.enemies.kill(e);
        const mid = e.kind === "boss" ? 8 : 0;           // boom is 16x16; center it on the boss
        boom(m, at(e.pos, mid, mid));
        m.score += PTS[e.kind];
      }
      break;
    }
  }
  const s = m.ship;
  const hb = at(s.pos, 6, 6);                             // 4x4 hitbox at the ship's center
  for (const b of m.bullets.live) {
    if (s.down === 0 && s.invuln === 0 && hit(hb, 4, 4, b.pos, 8, 8)) { m.bullets.kill(b); hurt(m); }
  }
  for (const e of m.enemies.live) {
    const n = SIZE[e.kind];
    if (hit(hb, 4, 4, e.pos, n, n)) hurt(m);
  }
}

// ---------------------------------------------------------------- game

export default game<Model>({
  target: "dmg",
  maps: { stars: Map({ ".": "space", "+": "star1", "*": "star2" }, `
...........*.......+
..............+.+...
.+.+................
............*..+....
...*...+............
......+.+...........
..+.........+.......
..............+....*
+...+...............
.....++.............
..........+......*..
......+.............
.........+.+........
.....+..+...........
..........+........*
*.........+.........
.........+..........
..........+....+....
.....+..+...........
*..........+........
............*+......
+*..................
.....*+.............
.......+...*........
........+..*........
...*.......+........
.++.................
..........*........+
....+...*...........
.........*.......+..
.....+....+.........
....*....+..........`) },
  init: () => ({
    scene: "title", t: 0, paused: false, clock: 0, sy: 0, wave: 0, waveAt: 0, spawned: 0,
    score: 0, lives: 3, ship: { pos: { x: RESPAWN.x, y: RESPAWN.y }, dx: 0, cool: 0, invuln: 0, down: 0 },
    shots: Pool(4), bullets: Pool(12), enemies: Pool(8), booms: Pool(8),
  }),

  update(m, io) {
    switch (m.scene) {
      case "title": case "over":
        if (io.pressed.start) start(m);
        return;
      case "clear":
        if (--m.t === 0) leave(m, "title");
        return;
    }
    if (io.pressed.start) m.paused = !m.paused;
    if (m.paused) return;                                 // everything, the wave clock included, holds
    m.clock++;
    if (m.clock % 2 === 0) m.sy--;                        // 0.5 px/f downward
    if (!steerAndFire(m, io)) return;
    moveAll(m);
    collide(m);
    runWaves(m);
    flicker();                                            // a runtime setting, so it's called from update
  },

  view(m, v) {
    switch (m.scene) {
      case "title": v.center("STARFALL", 6); v.center("PRESS START", 12); return;
      case "over": v.center("GAME OVER", 8); return;
      case "clear": v.center("STAGE CLEAR", 8); return;
    }
    v.scroll(0, m.sy);
    v.window(0, 1);                                       // INVENTED: window(row, rows) — a 1-row band, so the HUD sits on top of the scrolling field
    v.text("SCORE", 0, 0, { layer: "win" });
    v.text(m.score, 6, 0, { layer: "win", digits: 6 });   // INVENTED: text() of a number, zero-padded to `digits`
    for (let i = 0; i < 3; i++) v.text(i < m.lives ? "♥" : " ", 14 + i, 0, { layer: "win" });

    const s = m.ship;
    if (s.down === 0 && ((s.invuln >> 2) & 1) === 0)      // blinks every 4 frames while invulnerable
      v.sprite("ship", s.dx === 0 ? "center" : "bank", s.pos.x, s.pos.y, s.dx < 0);
    for (const x of m.shots.live) v.sprite("shot", 0, x.pos.x, x.pos.y);
    for (const b of m.bullets.live) v.sprite("ebullet", 0, b.pos.x, b.pos.y);
    for (const e of m.enemies.live) v.sprite(e.kind, 0, e.pos.x, e.pos.y, false, e.flash ? "flash" : 0);
    for (const x of m.booms.live) v.sprite("boom", x.age >> 2, x.pos.x, x.pos.y);
    if (m.paused) v.center("PAUSE", ((m.sy >> 3) + 8) & 31);   // the background row now on screen row 8
  },
});
