// Falling blocks: one piece's life, from spawn to lock. A tight per-tick loop.

const GRAVITY: u8[] = [48, 43, 38, 33, 28, 23, 18, 13, 8, 6, 5];
const DAS_FIRST = 16, DAS_REPEAT = 6, LOCK = 30, MAX_RESETS = 8;

type Falling = { k: "falling"; p: Piece; fall: u8; das: u8; lock: u8; resets: u8; landed: boolean };
type Flash = { k: "flash"; rows: u8[]; t: u8 };              // 24 ticks: blank/restore every 4
type PieceState = Falling | Flash | { k: "collapse"; rows: u8[]; h: Handle<void> } | { k: "topout" };

function spawn(m: Model): PieceState {
  const p: Piece = { kind: m.bag.next(), rot: 0, x: 3, y: 0 };
  if (collides(m, p)) return { k: "topout" };
  return { k: "falling", p, fall: gravity(m), das: 0, lock: 0, resets: 0, landed: false };
}

const gravity = (m: Model) => GRAVITY[min(m.level, 10)];

export function stepPiece(m: Model, io: Io) {
  const s = m.piece;
  switch (s.k) {
    case "falling": {
      let moved = false;
      const dx = (io.held.right ? 1 : 0) - (io.held.left ? 1 : 0);
      if (dx === 0) s.das = 0;
      else if (s.das === 0 || s.das === DAS_FIRST || (s.das > DAS_FIRST && (s.das - DAS_FIRST) % DAS_REPEAT === 0))
        moved = tryMove(m, s.p, dx, 0) || moved;
      if (dx !== 0) s.das++;
      if (io.pressed.a) moved = tryRotate(m, s.p, 1) || moved;
      if (io.pressed.b) moved = tryRotate(m, s.p, -1) || moved;
      if (s.landed && moved && s.resets < MAX_RESETS) { s.lock = 0; s.resets++; }
      const g = gravity(m);
      if (io.held.down) s.fall = min(s.fall, 2);
      s.fall--;
      if (s.fall <= 0) {
        s.fall = g;
        if (tryMove(m, s.p, 0, 1)) { if (io.held.down) m.score += 1; }
        else s.landed = true;
      }
      if (s.landed) {
        if (fits(m, s.p, 0, 1)) { s.landed = false; s.lock = 0; }
        else if (++s.lock >= LOCK) {
          settle(m, s.p);
          const full = fullRows(m);
          m.piece = full.length ? { k: "flash", rows: full, t: 0 } : spawn(m);
        }
      }
      return;
    }
    case "flash":
      if (s.t % 8 === 0) setRows(m, s.rows, "blank");
      if (s.t % 8 === 4) setRows(m, s.rows, "restore");
      if (++s.t === 24) m.piece = { k: "collapse", rows: s.rows, h: cutRows(m, s.rows) };
      return;
    case "collapse":
      if (step(s.h) === "running") return;
      m.score += [0, 40, 100, 300, 1200][s.rows.length] * (m.level + 1);
      m.piece = spawn(m);
      return;
    case "topout":
      return;
  }
}
