// Game 9 — raster effects: wavy-water title and pseudo-3D road. Elm-TS, revision 2.
//
// Shape: `update` keeps a 144-entry SCX table in the model; `view` hands it to a hand-written asm
// module that plays it out a line at a time. A table presented in frame N is shown in frame N+1.
//
// CANNOT: Q3, Q4 (and the per-line half of Q2) — `view(m)` describes one screen per frame and
// `update` runs once per frame; neither can run at a scanline, and nothing in TypeScript can be
// timed into a 21-cycle HBlank window. `v.scroll(x, y)` sets one value for the whole frame.
// Escape hatch: the asm module imported below; its listing and cycle budget are at the end.
//
// Arithmetic note: this is the Elm-TS subset, not JavaScript. `/` on integer aliases truncates and
// fx products round to 1/256, so a plain-TS run would *not* reproduce Q2 or Q5. Divisions whose
// result must be an integer are written Math.trunc(...) so they agree under either reading.
// INVENTED: Math.trunc in the subset (truncate toward zero; on fx, take the integer part).
//
// Resolved spec gaps (same in all four files): see strain.md ▸ "Resolutions".

import { game, u8, i8, u16, i16, fx, pos, v2, assets, sin, min, max, clamp, abs, Io, View } from "gbhl";
// INVENTED: importing an asm module. Its functions are callable; `isr`/`vblankFirst` in game() bind its handlers.
import { rasterPresent } from "./raster.asm";
// INVENTED: FixedArray<T, N> — the primer says arrays have fixed capacity but shows no syntax for one.
import { FixedArray, pad } from "gbhl";

const A = assets({
  sprites: { car: "32x16 idle", rival_far: "8x8 idle", rival_mid: "16x8 idle", rival_near: "32x16 idle" },
  // INVENTED: `images` — whole background pictures by name; v.image(name) shows one.
  images: { title_pic: "256x144", race_bg: "256x144" }, // race_bg rows: 0-1 status, 2-5 mountains, 6-17 road
});

const LINES = 144, WATER_TOP = 96, SKY_TOP = 16, ROAD_TOP = 48;
const LAP = 1000, LAPS = 3;
const ACCEL: fx = 0.05078125;   // 13/256: 0.05 isn't representable in fx; exact so Q5 can't hinge on literal rounding
const COAST: fx = 0.01953125;   // 5/256 for 0.02
const VMAX: fx = 4.0;
const CAR_Y = 128, CAR_LINE = 136;
const ROAD_HALF = 48;           // half the road's width at CAR_LINE in race_bg (spec silent)
const VIEW = 300;               // rivals farther ahead aren't drawn (spec silent)
const TIME_MAX = 35999;         // 9'59"98: minutes stay one digit (Q1)
const TRACK = [
  { len: 300, curve: 0 }, { len: 200, curve: -2 }, { len: 150, curve: 0 }, { len: 250, curve: 3 }, { len: 100, curve: 0 },
] as const;

type Rival = { d: pos; v: fx };
type Model = {
  scene: "title" | "race";
  scx: FixedArray<u8, 144>;
  t: u8;
  speed: fx;
  dist: pos;          // 0 <= dist < LAP
  lap: u8;
  lapFrames: u16;
  total: u16;
  sky: pos;           // kept in 0..256 so its integer part is a valid SCX
  curve: i8;
  roadCurve: i8;      // curve the road lines of scx were built for; 99 = not built
  carX: pos;
  rivals: [Rival, Rival];
};

const curveAt = (d: pos): i8 => {
  let start = 0;
  for (const s of TRACK) {
    if (d < start + s.len) return s.curve;
    start += s.len;
  }
  return 0;
};

// The spec's offset(line), truncating toward zero: curve -2 at line 120 gives -40, not -41.
// |curve| <= 3 keeps curve * 95² = 27075 inside i16.
const offset = (line: u8, c: i8): i16 => Math.trunc((c * (line - ROAD_TOP) * (line - ROAD_TOP)) / 256);

// INVENTED: pad(n, width) — common.md's "{n:02}" zero-padding, spelled as a call so it stays valid TS.
// The subset has no runtime strings, so `clock` must be inlined into the v.text template that uses it.
const clock = (f: u16) => `${Math.trunc(f / 3600)}'${pad(Math.trunc(f / 60) % 60, 2)}"${pad(Math.trunc((f % 60) * 100 / 60), 2)}`;

const enterTitle = (m: Model) => {
  m.scene = "title";
  m.t = 0;
  for (let l = 0; l < WATER_TOP; l++) m.scx[l] = 0;
};

const enterRace = (m: Model) => {
  m.scene = "race";
  m.speed = 0; m.dist = 0; m.lap = 0; m.lapFrames = 0; m.total = 0; m.sky = 0; m.roadCurve = 99;
  m.carX = 64;
  m.rivals[0] = { d: 30, v: 2.5 };
  m.rivals[1] = { d: 70, v: 3.0 };
  for (let l = 0; l < SKY_TOP; l++) m.scx[l] = 0; // status bar never scrolls (Q1)
};

const ahead = (m: Model, r: Rival): i16 => Math.trunc(r.d - m.dist + (r.d < m.dist ? LAP : 0));

const drive = (m: Model, io: Io) => {
  // order: curve, throttle, off-road cap, steer + drift, advance
  m.curve = curveAt(m.dist);
  m.speed = io.held.up ? min(m.speed + ACCEL, VMAX) : max(m.speed - COAST, 0);
  if (abs(Math.trunc(m.carX) + 16 - (80 - offset(CAR_LINE, m.curve))) > ROAD_HALF) m.speed = min(m.speed, 1.0);
  m.carX = clamp(m.carX + io.dpad.x - (m.curve * m.speed) / 8, 0, 128); // + curve pushes left
  m.dist += m.speed;
  m.lapFrames = min(m.lapFrames + 1, TIME_MAX);
  m.total = min(m.total + 1, TIME_MAX);
  if (m.dist >= LAP) { m.dist -= LAP; m.lap += 1; m.lapFrames = 0; }
  m.sky += (m.curve * m.speed) / 32; // 1/4 of the drift
  if (m.sky < 0) m.sky += 256;
  if (m.sky >= 256) m.sky -= 256;
};

export default game<Model>({
  target: "dmg",
  isr: { stat: "raster_stat_isr", vblankFirst: "raster_vblank" }, // INVENTED (see the import)
  init: () => {
    const m: Model = {
      scene: "title", scx: FixedArray(144, 0), t: 0, speed: 0, dist: 0, lap: 0, lapFrames: 0, total: 0,
      sky: 0, curve: 0, roadCurve: 99, carX: 64, rivals: [{ d: 30, v: 2.5 }, { d: 70, v: 3.0 }],
    };
    enterTitle(m);
    return m;
  },

  update(m, io) {
    if (m.scene === "title") {
      if (io.pressed.start) { enterRace(m); return; }
      for (let l = WATER_TOP; l < LINES; l++) m.scx[l] = (Math.trunc(2 * sin(l + m.t, 32)) + 256) % 256;
      m.t += 1; // u8 wraps; 32 divides 256
      return;
    }
    if (m.lap < LAPS) drive(m, io);
    else if (io.pressed.start) { enterTitle(m); return; }
    for (const r of m.rivals) { r.d += r.v; if (r.d >= LAP) r.d -= LAP; }
    for (let l = SKY_TOP; l < ROAD_TOP; l++) m.scx[l] = Math.trunc(m.sky);
    if (m.curve !== m.roadCurve) {
      // road lines depend only on curve: rebuilt on change (96 multiplies are ~14k cycles on SM83)
      for (let l = ROAD_TOP; l < LINES; l++) m.scx[l] = (offset(l, m.curve) + 256) % 256;
      m.roadCurve = m.curve;
    }
  },

  view(m, v) {
    rasterPresent(m.scx); // shown from the next frame
    if (m.scene === "title") { v.image("title_pic"); return; }
    v.image("race_bg");
    if (m.lap < LAPS) {
      v.text(`LAP ${clock(m.lapFrames)}`, 0, 0);
      v.text(`SPEED ${pad(Math.trunc(m.speed * 25), 3)}`, 0, 1);
    } else {
      v.text("FINISH      ", 0, 0); // status bar rows: the road rows below are scrolled per line
      v.text(`TIME ${clock(m.total)}`, 0, 1);
    }
    v.sprite("car", 0, m.carX, CAR_Y);
    for (const r of m.rivals) {
      const a = ahead(m, r);
      if (a >= VIEW) continue;
      const yb = 48 + Math.trunc(1920 / (a + 20)); // bottom edge; 144 at 0 ahead
      const cx = 80 - offset(yb - 1, m.curve);     // road center on the rival's line
      if (a < 20) v.sprite("rival_near", 0, cx - 16, yb - 16);
      else if (a <= 60) v.sprite("rival_mid", 0, cx - 8, yb - 8);
      else v.sprite("rival_far", 0, cx - 4, yb - 8);
    }
  },
});

// With the construct proposed in strain.md, scx, rasterPresent, the isr binding and the CANNOT become:
//   view(m, v) { v.raster("scx", 96, 143, (line) => 2 * sin(line + m.t, 32)); }   // INVENTED (proposal only)
//
// ---- raster.asm: the escape hatch (rgbasm), identical in all four files ------------------------
// Budget (Pan Docs ▸ Rendering, ▸ Interrupts): 114 M-cycles a line; HBlank 87..204 dots = 21..51 M
// (10 objects on a line give the 87). Dispatch 5 M + up to 5 M finishing the instruction in flight.
// SCX's fine bits are read at mode 3's start (Pan Docs ▸ Scrolling), so line L+1's value is written
// in line L's HBlank from a byte staged during line L-1.
//
//   SECTION "stat_vec", ROM0[$48]   ; the vector's 8 bytes hold exactly this
//       push af               ; 4
//       ldh a, [hNext]        ; 3
//       ldh [rSCX], a         ; 3   lands <= 5+5+4+3+3 = 20 M = 80 dots into HBlank (min 87)
//       jp raster_stat_tail   ; 4
//   raster_stat_tail:
//       push hl               ; 4
//       ldh a, [rLY]          ; 3   line L's HBlank: stage L+2
//       add 2                 ; 2
//       ld l, a               ; 1
//       ldh a, [hFront]       ; 3   page-aligned 256-byte tables: entry for line L at page*256 + L
//       ld h, a               ; 1
//       ld a, [hl]            ; 2
//       ldh [hNext], a        ; 3
//       pop hl                ; 3
//       pop af                ; 3
//       reti                  ; 4   52 M/line with dispatch; x144 = 7488 M = 43% of the frame
//   raster_vblank:            ; first in the runtime's VBlank handler: on first run set STAT to
//                             ; HBlank-only, clear IF.STAT (DMG STAT-write quirk, Pan Docs ▸ STAT),
//                             ; set IE.STAT; swap pages if hReady; SCX = page[0]; hNext = page[1]. ~40 M.
//   raster_present:           ; hReady = 0; copy 144 bytes to the back page; hReady = 1. ~1000 M.
// (Full listing in raster.tick.) Contract: nothing holds IME=0 during lines 0-143; the runtime's VBlank
// work returns before line 0's HBlank; the runtime's hud() split can't be used (this module owns STAT).
