// Game 3 — one-screen platformer, in Elm-TS.
import { game, u8, i8, v2, Map, assets, clamp, min, max, overlaps, move, tile, settile, load, play, Io, int, spawns } from "gbhl";
// INVENTED: int(fx) — truncates fx to an integer.
// INVENTED: spawns(map, kind) — the positions of a map's spawn characters, in literal order (the primer never says how
//           a map's spawns reach the model).
// INVENTED: wide positions — v2 used for `pos` is 16.8 fixed point; fx (max 127.996) can't hold x up to 159.

const A = assets({
  sprites: { hero: "16x16 idle run1 run2 jump fall dead", walker: "16x16 walk1 walk2 squashed" },
  tiles: ["floor", "block", "ledge", "spike", "coin_tile", "door", "door_open"], // `floor` is empty space
  sfx: ["stomp", "coin", "open"],
});

const ACCEL = 0.125, DECEL = 0.25, MAX_VX = 1.5;              // px/f², px/f², px/f
const GRAVITY = 0.25, TERMINAL = 4.0;
const JUMP_VY = -4.0, CUT_VY = -1.0, BOUNCE_VY = -3.0, WALK_VX = 0.5;
const COYOTE: u8 = 6;       // A still jumps on the 1st..6th frame that starts airborne
const BUFFER: u8 = 4;       // an A press 1..4 frames before the first grounded frame still jumps
const STOMP_REACH = 4;      // px: feet may be this far below a walker's top
const COINS: u8 = 8, DEATH_FRAMES: u8 = 90, SQUASH_FRAMES: u8 = 30;
const OFFSCREEN = 144.0;
const W = 20, H = 18;
const DIGITS = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"] as const;

// 20x18 cells in screen coordinates. Row 0 hides behind the window HUD and is a solid ceiling.
const LEVEL = Map({ ".": "floor", "#": "block", "=": "ledge", "^": "spike", "o": "coin_tile", "D": "door",
                    "@": "spawn hero", "w": "spawn walker" }, `
####################
#..................#
#..o..........o....#
#.=====....=====...#
#..................#
#.................D#
#...o......o......D#
#.....########.#####
#.............w....#
#........o.........#
#===..........====.#
#..................#
#.o.............o..#
#......#####.......#
#.@..........w.....#
#......o...........#
#####^^^^^##########
####################`);
const HERO_AT = spawns(LEVEL, "hero")[0];
const WALKERS_AT = spawns(LEVEL, "walker");

// INVENTED: `box` — move() and overlaps() read an object's hitbox (offset and size within its sprite) from `box`.
type Box = { x: u8; y: u8; w: u8; h: u8 };
const HERO_BOX: Box = { x: 2, y: 1, w: 12, h: 15 };  // bottom-centered: feet = pos.y + 16
const WALKER_BOX: Box = { x: 0, y: 0, w: 16, h: 16 };

type Hero = {
  pos: v2; vel: v2; box: Box; flip: boolean; alive: boolean;
  air: u8;     // frames started airborne; 0 = grounded
  sinceA: u8;  // frames since A was pressed
  runT: u8;    // frames already spent running
};
type Walker = { pos: v2; vel: v2; box: Box; dir: i8; state: "walk" | "squashed" | "gone"; t: u8 };
type Model = {
  scene: "play" | "gameover" | "win";
  lives: u8; coins: u8; deathT: u8;
  hero: Hero;
  walkers: Walker[];   // one per 'w' in the map, fixed at init
};

function placeHero(h: Hero) {
  h.pos.x = HERO_AT.x; h.pos.y = HERO_AT.y; h.vel.x = 0.0; h.vel.y = 0.0;
  h.alive = true; h.air = COYOTE + 1; h.sinceA = BUFFER + 1; h.runT = 0;
}

function restart(m: Model) {
  load(LEVEL);
  m.scene = "play"; m.lives = 3; m.coins = 0; m.deathT = 0;
  placeHero(m.hero);
  for (let i = 0; i < m.walkers.length; i++) {
    const w = m.walkers[i];
    w.pos.x = WALKERS_AT[i].x; w.pos.y = WALKERS_AT[i].y; w.dir = 1; w.state = "walk"; w.t = 0;
  }
}

function touching(b: Hero, t: "coin_tile" | "spike" | "door_open"): v2 | null {
  const x0 = int(b.pos.x) + b.box.x, y0 = int(b.pos.y) + b.box.y;
  for (let cy = y0 >> 3; cy <= (y0 + b.box.h - 1) >> 3; cy++)
    for (let cx = x0 >> 3; cx <= (x0 + b.box.w - 1) >> 3; cx++)
      if (tile(LEVEL, cx, cy) === t) return { x: cx, y: cy };
  return null;
}

function openDoor() {
  for (let y = 0; y < H; y++)
    for (let x = 0; x < W; x++)
      if (tile(LEVEL, x, y) === "door") settile(LEVEL, x, y, "door_open");
  play("open");
}

function die(m: Model, h: Hero) {
  h.alive = false; h.vel.x = 0.0; h.vel.y = BOUNCE_VY;
  m.deathT = DEATH_FRAMES;
}

function stepHero(m: Model, h: Hero, io: Io) {
  h.runT = h.air === 0 && h.vel.x !== 0 ? h.runT + 1 : 0;   // counts last frame

  const dx = io.dpad.x;
  if (dx !== 0) { h.vel.x = clamp(h.vel.x + ACCEL * dx, -MAX_VX, MAX_VX); h.flip = dx < 0; }
  else h.vel.x = h.vel.x > 0 ? max(h.vel.x - DECEL, 0.0) : min(h.vel.x + DECEL, 0.0);

  // the jump frame sets vy instead of applying gravity
  h.sinceA = io.pressed.a ? 0 : min(h.sinceA + 1, BUFFER + 1);
  if (h.sinceA <= BUFFER && h.air <= COYOTE) { h.vel.y = JUMP_VY; h.sinceA = BUFFER + 1; h.air = COYOTE + 1; }
  else h.vel.y = min(h.vel.y + GRAVITY, TERMINAL);
  if (io.released.a && h.vel.y < CUT_VY) h.vel.y = CUT_VY;

  const r = move(h, LEVEL, { solid: ["block"], oneway: ["ledge"] });
  h.air = r.ground ? 0 : min(h.air + 1, COYOTE + 1);

  const coin = touching(h, "coin_tile");
  if (coin) {
    settile(LEVEL, coin.x, coin.y, "floor");
    m.coins++;
    play("coin");
    if (m.coins === COINS) openDoor();
  }
  if (touching(h, "spike")) die(m, h);
  else if (touching(h, "door_open")) m.scene = "win";
}

// dead: hop, fall through everything until off-screen; the life goes 90 frames later
function stepCorpse(m: Model, h: Hero) {
  h.vel.y = min(h.vel.y + GRAVITY, TERMINAL);
  if (h.pos.y < OFFSCREEN) h.pos.y += h.vel.y;
  if (--m.deathT > 0) return;
  m.lives--;
  if (m.lives === 0) m.scene = "gameover";
  else placeHero(h);
}

function stepWalker(w: Walker) {
  if (w.state === "gone") return;
  if (w.state === "squashed") { if (--w.t === 0) w.state = "gone"; return; }
  // turn at a ledge: no block or ledge under the pixel just past the leading edge
  const ahead = w.dir > 0 ? w.pos.x + 16.0 : w.pos.x - 1.0;
  const under = tile(LEVEL, int(ahead) >> 3, (int(w.pos.y) >> 3) + 2);
  if (under !== "block" && under !== "ledge") w.dir = -w.dir;
  w.vel.x = WALK_VX * w.dir;
  if (move(w, LEVEL, { solid: ["block"] }).hitx) w.dir = -w.dir;
  w.t++;
}

function contact(m: Model, h: Hero, w: Walker) {
  if (h.vel.y > 0 && h.pos.y + 16 <= w.pos.y + STOMP_REACH) {
    w.state = "squashed"; w.t = SQUASH_FRAMES;
    h.vel.y = BOUNCE_VY;
    play("stomp");
  } else die(m, h);
}

export default game<Model>({
  target: "dmg",
  maps: { level: LEVEL },
  init: () => {
    const m: Model = {
      scene: "play", lives: 3, coins: 0, deathT: 0,
      hero: { pos: { x: 0.0, y: 0.0 }, vel: { x: 0.0, y: 0.0 }, box: HERO_BOX, flip: false,
              alive: true, air: 0, sinceA: 0, runT: 0 },
      walkers: WALKERS_AT.map(() => ({ pos: { x: 0.0, y: 0.0 }, vel: { x: 0.0, y: 0.0 }, box: WALKER_BOX,
                                       dir: 1, state: "walk", t: 0 })),
    };
    restart(m);
    return m;
  },
  update(m, io) {
    if (m.scene !== "play") { if (io.pressed.start) restart(m); return; }
    const h = m.hero;
    if (h.alive) stepHero(m, h, io); else stepCorpse(m, h);
    for (const w of m.walkers) stepWalker(w);
    for (const w of m.walkers) if (h.alive && w.state === "walk" && overlaps(h, w)) contact(m, h, w);
  },
  view(m, v) {
    if (m.scene === "gameover") { v.center("GAME OVER", 8); return; }
    if (m.scene === "win") { v.center("YOU WIN", 8); return; }
    v.map(LEVEL);        // INVENTED: v.map — show this map on the background (no call = blank background)
    v.window(0, 1);      // INVENTED: second argument — the HUD window covers 1 row; window(row) alone runs to the bottom
    v.text("♥", 0, 0, "win");             // INVENTED: layer as a 4th argument
    v.text(DIGITS[m.lives], 1, 0, "win");
    v.text("●", 4, 0, "win");
    v.text(DIGITS[m.coins], 5, 0, "win");
    v.text("/8", 6, 0, "win");

    const h = m.hero;
    const frame = !h.alive ? "dead"
      : h.air > 0 ? (h.vel.y < 0 ? "jump" : "fall")
      : h.vel.x === 0 ? "idle"
      : h.runT % 16 < 8 ? "run1" : "run2";
    v.sprite("hero", frame, h.pos.x, h.pos.y, h.flip);
    for (const w of m.walkers) {
      if (w.state === "gone") continue;
      const wf = w.state === "squashed" ? "squashed" : w.t % 16 < 8 ? "walk1" : "walk2";
      v.sprite("walker", wf, w.pos.x, w.pos.y, w.dir < 0);
    }
  },
});
