// Blocks — game 8: falling blocks with a two-player link mode.
//
// Layout. The map WELL is 32 columns wide and holds TWO copies of the
// playfield: buffer 0 at map columns 0–11 (wall, 10 cells, wall) and buffer 1
// at columns 16–27. The view scrolls to one of them (x 0 or 128). A line clear
// or garbage rise rebuilds the stack into the hidden buffer over several
// frames, within the VRAM budget, then flips in one frame, so the playfield is
// never seen half-moved (T5). The side panel is the window layer at screen
// column 12, so it does not move with the flip.
//
// The settled stack is only background tiles: collision and line tests read
// tile(WELL, ...) from the front buffer. The falling piece and NEXT are sprites.

import { game, u8, i8, u16, Map, assets, rand, seed, tile, settile, load, link, linked, min, max, play, reg, Io, View } from "gbhl";

type u32 = number; // INVENTED: a u32 alias (common.md stops at u16; scores reach 999999)

const A = assets({
  sprites: { block: "8x8 I O T S Z J L" },      // one frame per piece; same art as its block tile
  tiles: ["empty", "wall", "garbage", "bI", "bO", "bT", "bS", "bZ", "bJ", "bL"],
  sfx: ["lock", "cleared", "four", "over"],
});

const W = 10, H = 18, SPAWN_X = 3;
const LOCK_FRAMES = 30, MAX_RESETS = 8;
const DAS_DELAY = 16, DAS_REPEAT = 6, SOFT_EVERY = 2;
const ROWS_PER_FRAME = 4;          // a rebuild writes 4 rows = 40 tiles per frame (assumes budget >= 40 + panel text)
const SCORE_MAX: u32 = 999999;
const NO_ROW = 255;                // src/post entry: an empty row
const GARB_ROW = 128;              // src entry: 128 + gap column = a garbage row
const PANEL_WX = 103;              // WX = screen x + 7; the panel starts at screen x 96 (column 12)
const PREVIEW_X = 112, PREVIEW_Y = 8;
const WIN = { layer: "win" } as const;   // INVENTED: an options object for common.md's `layer=` keyword

// Link protocol: one byte each way per frame, tag in the high nibble (see strain.md).
const L_NOP = 0x00, L_LOBBY = 0x10, L_SEED_HI = 0x20, L_SEED_LO = 0x30;
const L_GARB = 0x40, L_GARB_END = 0x50, L_TOPOUT = 0x60;

const BUF: u8[] = [1, 17];         // map column of field column 0, per buffer
const SCX: u8[] = [0, 128];        // scroll x that shows each buffer
const GRAVITY: u8[] = [48, 43, 38, 33, 28, 23, 18, 13, 8, 6, 5];   // frames per row by level; 10+ uses the last
const LINE_SCORE: u16[] = [0, 40, 100, 300, 1200];
const GARBAGE_SENT: u8[] = [0, 0, 1, 2, 4];
const KICKS: i8[] = [0, -1, 1];
const PIECE_TILE = [A.tiles.bI, A.tiles.bO, A.tiles.bT, A.tiles.bS, A.tiles.bZ, A.tiles.bJ, A.tiles.bL];
const EMPTY = A.tiles.empty, GARBAGE = A.tiles.garbage;

// Pieces 0..6 = I O T S Z J L. Four rotation states each (0 = spawn, then
// clockwise), four cells each, as (x, y) pairs inside the piece's box.
// 3-wide pieces rotate about cell (1,1); I and O about the point (1.5, 0.5),
// so the I's vertical states reach row -1 of the box (above the field: open).
const CELLS: i8[] = [
  /* I */ 0,0, 1,0, 2,0, 3,0,   2,-1, 2,0, 2,1, 2,2,   0,1, 1,1, 2,1, 3,1,   1,-1, 1,0, 1,1, 1,2,
  /* O */ 1,0, 2,0, 1,1, 2,1,   1,0, 2,0, 1,1, 2,1,    1,0, 2,0, 1,1, 2,1,   1,0, 2,0, 1,1, 2,1,
  /* T */ 1,0, 0,1, 1,1, 2,1,   1,0, 1,1, 2,1, 1,2,    0,1, 1,1, 2,1, 1,2,   1,0, 0,1, 1,1, 1,2,
  /* S */ 1,0, 2,0, 0,1, 1,1,   1,0, 1,1, 2,1, 2,2,    1,1, 2,1, 0,2, 1,2,   0,0, 0,1, 1,1, 1,2,
  /* Z */ 0,0, 1,0, 1,1, 2,1,   2,0, 1,1, 2,1, 1,2,    0,1, 1,1, 1,2, 2,2,   1,0, 0,1, 1,1, 0,2,
  /* J */ 0,0, 0,1, 1,1, 2,1,   1,0, 2,0, 1,1, 1,2,    0,1, 1,1, 2,1, 2,2,   1,0, 1,1, 0,2, 1,2,
  /* L */ 2,0, 0,1, 1,1, 2,1,   1,0, 1,1, 1,2, 2,2,    0,1, 1,1, 2,1, 0,2,   0,0, 1,0, 1,1, 1,2,
];

const WELL = Map({ "#": "wall", ".": "empty", "-": "empty" }, `
#{.*10}#{-*4}#{.*10}#{-*4}
#{.*10}#{-*4}#{.*10}#{-*4}
#{.*10}#{-*4}#{.*10}#{-*4}
#{.*10}#{-*4}#{.*10}#{-*4}
#{.*10}#{-*4}#{.*10}#{-*4}
#{.*10}#{-*4}#{.*10}#{-*4}
#{.*10}#{-*4}#{.*10}#{-*4}
#{.*10}#{-*4}#{.*10}#{-*4}
#{.*10}#{-*4}#{.*10}#{-*4}
#{.*10}#{-*4}#{.*10}#{-*4}
#{.*10}#{-*4}#{.*10}#{-*4}
#{.*10}#{-*4}#{.*10}#{-*4}
#{.*10}#{-*4}#{.*10}#{-*4}
#{.*10}#{-*4}#{.*10}#{-*4}
#{.*10}#{-*4}#{.*10}#{-*4}
#{.*10}#{-*4}#{.*10}#{-*4}
#{.*10}#{-*4}#{.*10}#{-*4}
#{.*10}#{-*4}#{.*10}#{-*4}`);

type Result = "none" | "over" | "win" | "lose" | "draw";

type Model = {
  scene: "title" | "lobby" | "play";
  phase: "fall" | "flash" | "rebuild" | "flip" | "over";
  twoP: boolean;
  frames: u8;                      // free-running; the player's timing seeds the randomizer
  seed: u8;
  // lobby
  seen: boolean; lstep: u8; leading: boolean; partnerLed: boolean; theirs: u8;
  // field
  front: u8;
  full: boolean[];                 // [H]
  clrN: u8; clrRows: u8[];         // [4]
  flashSave: u8[];                 // [40] the cleared rows' tiles, restored between flashes
  flashT: u8;
  post: u8[]; src: u8[];           // [H] rebuild plan
  rb: u8;
  // piece
  cur: u8; next: u8; rot: u8; px: i8; py: i8;
  grav: u8; lockT: u8; resets: u8;
  das: u8; dasDir: i8; shift: i8;
  bag: u8[]; bagI: u8;             // [7]
  score: u32; lines: u16; level: u8;
  // link
  outQ: u8[]; outHead: u8; outN: u8;   // [8]
  stage: u8[]; stageN: u8;             // [4] garbage rows of a batch still arriving
  inQ: u8[]; inN: u8;                  // [H] complete rows waiting for our next spawn
  gapState: u8;
  topoutPending: boolean;
  result: Result;
};

// ---- field queries ---------------------------------------------------------

const cell = (k: u8, r: u8, i: u8): u8 => ((k * 4 + r) * 4 + i) * 2;

function fits(m: Model, k: u8, r: u8, x: i8, y: i8): boolean {
  for (let i = 0; i < 4; i++) {
    const j = cell(k, r, i);
    const cx = x + CELLS[j], cy = y + CELLS[j + 1];
    if (cx < 0 || cx >= W || cy >= H) return false;
    if (cy >= 0 && tile(WELL, BUF[m.front] + cx, cy) !== EMPTY) return false;
  }
  return true;
}

function rowFull(m: Model, r: u8): boolean {
  for (let c = 0; c < W; c++) if (tile(WELL, BUF[m.front] + c, r) === EMPTY) return false;
  return true;
}

function rowEmpty(m: Model, r: u8): boolean {
  for (let c = 0; c < W; c++) if (tile(WELL, BUF[m.front] + c, r) !== EMPTY) return false;
  return true;
}

// ---- pieces ----------------------------------------------------------------

function drawPiece(m: Model): u8 {
  if (m.bagI === 7) {
    for (let i = 0; i < 7; i++) m.bag[i] = i;
    for (let i = 6; i >= 1; i--) {          // Fisher–Yates
      const k = rand(0, i);
      const t = m.bag[i]; m.bag[i] = m.bag[k]; m.bag[k] = t;
    }
    m.bagI = 0;
  }
  return m.bag[m.bagI++];
}

function spawn(m: Model) {
  m.cur = m.next;
  m.next = drawPiece(m);
  m.rot = 0; m.px = SPAWN_X; m.py = 0;
  m.grav = 0; m.lockT = 0; m.resets = 0;
  if (fits(m, m.cur, m.rot, m.px, m.py)) m.phase = "fall";
  else topOut(m);
}

function tryRotate(m: Model, dir: u8): boolean {   // dir 1 = clockwise, 3 = counterclockwise
  const r = (m.rot + dir) & 3;
  for (const dx of KICKS) {
    if (fits(m, m.cur, r, m.px + dx, m.py)) { m.rot = r; m.px += dx; return true; }
  }
  return false;
}

function addScore(m: Model, n: u32) { m.score = min(m.score + n, SCORE_MAX); }

function topOut(m: Model) {
  m.phase = "over";
  if (!m.twoP) { m.result = "over"; play("over"); }
  else if (m.result === "none") m.topoutPending = true;   // sent next frame; the reply decides lose or draw
}

// ---- input timing ----------------------------------------------------------

function trackDas(m: Model, io: Io) {      // every Play frame; moves only happen while falling
  m.shift = 0;
  if (io.pressed.left) { m.dasDir = -1; m.das = 0; m.shift = -1; }
  else if (io.pressed.right) { m.dasDir = 1; m.das = 0; m.shift = 1; }
  else if ((m.dasDir < 0 && io.held.left) || (m.dasDir > 0 && io.held.right)) {
    m.das++;
    if (m.das === DAS_DELAY || m.das === DAS_DELAY + DAS_REPEAT) {   // frames 16, 22, 28, ... after the press
      m.das = DAS_DELAY;
      m.shift = m.dasDir;
    }
  } else m.dasDir = 0;
}

function fallStep(m: Model, io: Io) {
  let moved = false;
  if (io.pressed.a) moved = tryRotate(m, 1);
  else if (io.pressed.b) moved = tryRotate(m, 3);
  if (m.shift !== 0 && fits(m, m.cur, m.rot, m.px + m.shift, m.py)) { m.px += m.shift; moved = true; }
  if (moved && m.lockT > 0 && m.resets < MAX_RESETS) { m.lockT = 0; m.resets++; }

  let every = GRAVITY[min(m.level, 10)];
  const soft = io.held.down && SOFT_EVERY < every;
  if (soft) every = SOFT_EVERY;
  if (++m.grav >= every) {
    m.grav = 0;
    if (fits(m, m.cur, m.rot, m.px, m.py + 1)) { m.py++; if (soft) addScore(m, 1); }
  }

  if (!fits(m, m.cur, m.rot, m.px, m.py + 1)) {
    if (m.lockT >= LOCK_FRAMES) lockPiece(m);
    else m.lockT++;
  }
}

// ---- locking, clearing, garbage ------------------------------------------

function sendGarbage(m: Model, n: u8) {
  for (let i = 0; i < n; i++) {
    m.gapState = (m.gapState * 109 + 89) & 0xff;      // sender-side LCG, separate from rand so both bags stay equal
    const gap = ((m.gapState >> 4) * 10) >> 4;        // 0..9
    m.outQ[(m.outHead + m.outN) & 7] = (i === n - 1 ? L_GARB_END : L_GARB) | gap;
    m.outN++;
  }
}

function lockPiece(m: Model) {
  for (let i = 0; i < 4; i++) if (m.py + CELLS[cell(m.cur, m.rot, i) + 1] < 0) return topOut(m);
  for (let i = 0; i < 4; i++) {
    const j = cell(m.cur, m.rot, i);
    settile(WELL, BUF[m.front] + m.px + CELLS[j], m.py + CELLS[j + 1], PIECE_TILE[m.cur]);
  }
  play("lock");
  m.clrN = 0;
  for (let r = 0; r < H; r++) {
    m.full[r] = rowFull(m, r);
    if (m.full[r]) {
      for (let c = 0; c < W; c++) m.flashSave[m.clrN * W + c] = tile(WELL, BUF[m.front] + c, r);
      m.clrRows[m.clrN++] = r;
    }
  }
  if (m.clrN > 0) {
    addScore(m, LINE_SCORE[m.clrN] * (m.level + 1));   // the level before these lines count (T3)
    m.lines += m.clrN;
    m.level = (m.lines / 10) | 0;
    if (m.twoP) sendGarbage(m, GARBAGE_SENT[m.clrN]);
    play(m.clrN === 4 ? "four" : "cleared");
    m.phase = "flash"; m.flashT = 0;
  } else if (m.inN > 0) {
    m.phase = "rebuild"; m.rb = 0;                     // starts next frame
  } else spawn(m);
}

function setRows(m: Model, show: boolean) {
  for (let n = 0; n < m.clrN; n++)
    for (let c = 0; c < W; c++)
      settile(WELL, BUF[m.front] + c, m.clrRows[n], show ? m.flashSave[n * W + c] : EMPTY);
}

function planRebuild(m: Model): boolean {   // false = garbage pushed blocks out the top
  let w = H - 1;                            // surviving rows pack toward the bottom
  for (let r = H - 1; r >= 0; r--) if (!m.full[r]) m.post[w--] = r;
  while (w >= 0) m.post[w--] = NO_ROW;
  const take = m.inN;
  for (let t = 0; t < take; t++) if (m.post[t] !== NO_ROW && !rowEmpty(m, m.post[t])) return false;
  for (let r = 0; r < H; r++)
    m.src[r] = r + take < H ? m.post[r + take] : GARB_ROW + m.inQ[r + take - H];  // first row received ends up highest
  m.inN = 0;
  return true;
}

function copyRow(m: Model, r: u8) {
  const s = m.src[r];
  for (let c = 0; c < W; c++) {
    const t = s === NO_ROW ? EMPTY
      : s >= GARB_ROW ? (c === s - GARB_ROW ? EMPTY : GARBAGE)
      : tile(WELL, BUF[m.front] + c, s);
    settile(WELL, BUF[1 - m.front] + c, r, t);
  }
}

// ---- link ------------------------------------------------------------------

function exchange(m: Model) {               // the one link() call of the frame
  let out = L_NOP;
  if (m.topoutPending) out = L_TOPOUT;
  else if (m.outN > 0) { out = m.outQ[m.outHead]; m.outHead = (m.outHead + 1) & 7; m.outN--; }
  const rx = link(out);
  const tag = rx & 0xf0;
  if (tag === L_GARB || tag === L_GARB_END) {
    if (m.stageN < 4) m.stage[m.stageN++] = rx & 0x0f;
    if (tag === L_GARB_END) {               // a batch counts only once complete (T6)
      for (let i = 0; i < m.stageN; i++) if (m.inN < H) m.inQ[m.inN++] = m.stage[i];
      m.stageN = 0;
    }
  }
  if (m.topoutPending) {
    m.topoutPending = false;
    if (m.result === "none") m.result = rx === L_TOPOUT ? "draw" : "lose";
  } else if (rx === L_TOPOUT && m.result === "none") {
    m.result = "win";
    m.phase = "over";
  }
}

// ---- scenes ----------------------------------------------------------------

function startPlay(m: Model) {
  load(WELL);
  reg.wx = PANEL_WX;
  m.scene = "play"; m.front = 0;
  m.score = 0; m.lines = 0; m.level = 0; m.dasDir = 0; m.bagI = 7;
  m.outN = 0; m.stageN = 0; m.inN = 0; m.topoutPending = false; m.result = "none";
  seed(m.seed);
  m.gapState = m.seed;
  m.next = drawPiece(m);
  spawn(m);
}

function updateTitle(m: Model, io: Io) {
  if (io.pressed.up || io.pressed.down) m.twoP = !m.twoP;
  if (!io.pressed.start) return;
  if (!m.twoP) { m.seed = m.frames; startPlay(m); }
  else if (linked()) { m.scene = "lobby"; m.seen = false; m.lstep = 0; }
}

function updateLobby(m: Model, io: Io) {     // seed handshake; see strain.md
  if (io.pressed.b) { m.scene = "title"; return; }
  if (m.lstep === 1) {                       // second frame of the handshake
    const rx = link(m.leading ? L_SEED_LO | (m.seed & 0x0f) : L_LOBBY);
    if (m.partnerLed) {
      const theirs = m.theirs | (rx & 0x0f);
      m.seed = m.leading ? max(m.seed, theirs) : theirs;   // a tie: both take the larger seed
    }
    startPlay(m);
    return;
  }
  const leading = m.seen && io.pressed.start;
  if (leading) m.seed = m.frames;
  const rx = link(leading ? L_SEED_HI | (m.seed >> 4) : L_LOBBY);
  if ((rx & 0xf0) === L_SEED_HI) {          // the partner pressed Start, maybe on this same frame
    m.lstep = 1; m.leading = leading; m.partnerLed = true; m.theirs = (rx & 0x0f) << 4;
  } else if (leading) {                      // we alone pressed Start
    m.lstep = 1; m.leading = true; m.partnerLed = false;
  } else if (rx === L_LOBBY) m.seen = true;
}

function updatePlay(m: Model, io: Io) {
  if (m.twoP) exchange(m);                   // first, so this frame's garbage and results are known
  trackDas(m, io);
  switch (m.phase) {
    case "fall":
      fallStep(m, io);
      break;
    case "flash":                            // frames L+1 … L+24 after the lock at L
      m.flashT++;
      if (m.flashT === 24) { m.phase = "rebuild"; m.rb = 0; }
      else if (((m.flashT - 1) & 3) === 0) setRows(m, (((m.flashT - 1) >> 2) & 1) === 1);  // blank at 1, 9, 17; restore at 5, 13, 21
      break;
    case "rebuild":                          // 5 frames of copying
      if (m.rb === 0 && !planRebuild(m)) { topOut(m); break; }
      for (let i = 0; i < ROWS_PER_FRAME && m.rb < H; i++) copyRow(m, m.rb++);
      if (m.rb === H) m.phase = "flip";
      break;
    case "flip":                             // the view scrolls to the new front this frame
      m.front = 1 - m.front;
      spawn(m);
      break;
    case "over":
      if (m.result !== "none" && io.pressed.start) m.scene = "title";
      break;
  }
}

const zeros = (n: u8): u8[] => new Array(n).fill(0);

export default game<Model>({
  target: "dmg",
  maps: { well: WELL },
  init: () => ({
    scene: "title", phase: "fall", twoP: false, frames: 0, seed: 0,
    seen: false, lstep: 0, leading: false, partnerLed: false, theirs: 0,
    front: 0, full: new Array(H).fill(false), clrN: 0, clrRows: zeros(4), flashSave: zeros(40), flashT: 0,
    post: zeros(H), src: zeros(H), rb: 0,
    cur: 0, next: 0, rot: 0, px: 0, py: 0, grav: 0, lockT: 0, resets: 0,
    das: 0, dasDir: 0, shift: 0, bag: zeros(7), bagI: 7,
    score: 0, lines: 0, level: 0,
    outQ: zeros(8), outHead: 0, outN: 0, stage: zeros(4), stageN: 0, inQ: zeros(H), inN: 0,
    gapState: 0, topoutPending: false, result: "none",
  }),
  update(m, io) {
    m.frames = (m.frames + 1) & 0xff;
    if (m.scene === "title") updateTitle(m, io);
    else if (m.scene === "lobby") updateLobby(m, io);
    else updatePlay(m, io);
  },
  view(m, v) {
    if (m.scene === "title") {
      v.center("BLOCKS", 3);
      v.text("1 PLAYER", 6, 9);
      v.text("2 PLAYER", 6, 11);
      v.text("▶", 4, m.twoP ? 11 : 9);
      return;
    }
    if (m.scene === "lobby") {
      v.center("2 PLAYER LINK", 4);
      v.center(m.seen ? "PRESS START" : "WAITING...", 9);
      v.center("B: BACK", 15);
      return;
    }
    v.map(WELL);
    v.scroll(SCX[m.front], 0);
    v.window(0);
    v.text("NEXT", 1, 0, WIN);
    v.text("SCORE", 1, 4, WIN);
    v.text(fmt(m.score, 6), 1, 5, WIN);      // INVENTED: fmt(n, width) → zero-padded digits; the subset has no template strings
    v.text("LEVEL", 1, 7, WIN);
    v.text(fmt(m.level, 2), 1, 8, WIN);
    v.text("LINES", 1, 10, WIN);
    v.text(fmt(m.lines, 3), 1, 11, WIN);
    if (m.twoP) v.text("LINK", 1, 14, WIN);

    if (m.phase === "fall") {
      for (let i = 0; i < 4; i++) {
        const j = cell(m.cur, m.rot, i);
        const y = m.py + CELLS[j + 1];
        if (y >= 0) v.sprite("block", m.cur, 8 * (1 + m.px + CELLS[j]), 8 * y);
      }
    }
    if (m.result === "none") {
      for (let i = 0; i < 4; i++) {
        const j = cell(m.next, 0, i);
        v.sprite("block", m.next, PREVIEW_X + 8 * CELLS[j], PREVIEW_Y + 8 * CELLS[j + 1]);
      }
    }
    const col = BUF[m.front];
    if (m.result === "over") v.text("GAME OVER", col, 8);
    else if (m.result === "win") v.text(" YOU WIN", col, 8);
    else if (m.result === "lose") v.text(" YOU LOSE", col, 8);
    else if (m.result === "draw") v.text("   DRAW", col, 8);
  },
});
