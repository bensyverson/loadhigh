// Falling blocks: one piece's life, from spawn to lock. A tight per-tick loop.

const GRAVITY: u8[] = [48, 43, 38, 33, 28, 23, 18, 13, 8, 6, 5];
const DAS_FIRST = 16, DAS_REPEAT = 6, LOCK = 30, MAX_RESETS = 8;

function* dropPiece(): Gen<boolean> {          // false if the piece can't spawn (top out)
  const p: Piece = { kind: bag.next(), rot: 0, x: 3, y: 0 };
  if (collides(p)) return false;
  const g = GRAVITY[min(level, 10)];
  let fall = g, das = 0, lock = 0, resets = 0, landed = false;
  for (;;) {
    let moved = false;
    const dx = (held("right") ? 1 : 0) - (held("left") ? 1 : 0);
    if (dx === 0) das = 0;
    else if (das === 0 || das === DAS_FIRST || (das > DAS_FIRST && (das - DAS_FIRST) % DAS_REPEAT === 0))
      moved = tryMove(p, dx, 0) || moved;
    if (dx !== 0) das++;
    if (pressed("a")) moved = tryRotate(p, 1) || moved;
    if (pressed("b")) moved = tryRotate(p, -1) || moved;
    if (landed && moved && resets < MAX_RESETS) { lock = 0; resets++; }
    if (held("down")) fall = min(fall, 2);      // soft drop: one row every 2 ticks
    fall--;
    if (fall <= 0) {
      fall = g;
      if (tryMove(p, 0, 1)) { if (held("down")) score += 1; }
      else landed = true;
    }
    if (landed) {
      if (fits(p, 0, 1)) { landed = false; lock = 0; }
      else if (++lock >= LOCK) break;
    }
    drawPiece(p);
    yield* tick();
  }
  settle(p);                                    // writes the piece into the background playfield
  const full = fullRows();
  if (full.length > 0) {
    for (let k = 0; k < 3; k++) {
      setRows(full, "blank"); yield* wait(4);
      setRows(full, "restore"); yield* wait(4);
    }
    yield* cutRows(full);                       // staged: the collapse appears in one frame
    score += [0, 40, 100, 300, 1200][full.length] * (level + 1);
  }
  return true;
}
