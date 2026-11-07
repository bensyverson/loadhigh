/* Blocks — game 8: falling blocks with a two-player link mode.
 *
 * Layout. The map `well` is 32 columns wide and holds TWO copies of the
 * playfield: buffer 0 at map columns 0–11 (wall, 10 cells, wall) and buffer 1
 * at columns 16–27. SCX shows one of them (0 or 128). A line clear or garbage
 * rise rebuilds the stack into the hidden buffer over several frames, within
 * the VRAM budget, then flips SCX in one frame, so the playfield is never seen
 * half-moved (T5). The side panel is the window layer at screen column 12, so
 * it does not move with the flip.
 *
 * The settled stack is only background tiles: collision and line tests read
 * tile(&well, ...) from the front buffer. The falling piece and NEXT are sprites.
 */
#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include "gbhl.h"

SPRITE(block, 8, 8, I, O, T, S, Z, J, L);   /* one frame per piece; same art as its block tile */
TILES(empty, wall, garbage, bI, bO, bT, bS, bZ, bJ, bL);
SFX(lock, cleared, four, over);

#define WELL_ROW "#..........#----#..........#----"
MAP(well, WELL_ROW, WELL_ROW, WELL_ROW, WELL_ROW, WELL_ROW, WELL_ROW, WELL_ROW, WELL_ROW, WELL_ROW,
          WELL_ROW, WELL_ROW, WELL_ROW, WELL_ROW, WELL_ROW, WELL_ROW, WELL_ROW, WELL_ROW, WELL_ROW);
const legend_t well_legend[] =   /* INVENTED: legend_t and pairing a legend to MAP by name */
  { {'#', wall}, {'.', empty}, {'-', empty}, {0, 0} };

#define W 10
#define H 18
#define SPAWN_X 3
#define LOCK_FRAMES 30
#define MAX_RESETS 8
#define DAS_DELAY 16
#define DAS_REPEAT 6
#define SOFT_EVERY 2
#define ROWS_PER_FRAME 4      /* a rebuild writes 4 rows = 40 tiles per frame (assumes budget >= 40 + panel text) */
#define SCORE_MAX 999999UL
#define NO_ROW 255            /* src/post entry: an empty row */
#define GARB_ROW 128          /* src entry: 128 + gap column = a garbage row */
#define PANEL_WX 103          /* WX = screen x + 7; the panel starts at screen x 96 (column 12) */
#define PREVIEW_X 112
#define PREVIEW_Y 8

/* Link protocol: one byte each way per frame, tag in the high nibble (see strain.md). */
#define L_NOP      0x00
#define L_LOBBY    0x10
#define L_SEED_HI  0x20
#define L_SEED_LO  0x30
#define L_GARB     0x40
#define L_GARB_END 0x50
#define L_TOPOUT   0x60

enum { R_NONE, R_OVER, R_WIN, R_LOSE, R_DRAW };
enum { PH_FALL, PH_FLASH, PH_REBUILD, PH_FLIP, PH_OVER };

static const uint8_t BUF[2] = { 1, 17 };     /* map column of field column 0, per buffer */
static const uint8_t SCX[2] = { 0, 128 };
static const uint8_t GRAVITY[11] = { 48, 43, 38, 33, 28, 23, 18, 13, 8, 6, 5 };  /* by level; 10+ uses the last */
static const uint16_t LINE_SCORE[5] = { 0, 40, 100, 300, 1200 };
static const uint8_t GARBAGE_SENT[5] = { 0, 0, 1, 2, 4 };
static const int8_t KICKS[3] = { 0, -1, 1 };
static const uint8_t PIECE_TILE[7] = { bI, bO, bT, bS, bZ, bJ, bL };

/* Pieces 0..6 = I O T S Z J L. Four rotation states each (0 = spawn, then
 * clockwise), four cells each, as (x, y) pairs inside the piece's box.
 * 3-wide pieces rotate about cell (1,1); I and O about the point (1.5, 0.5),
 * so the I's vertical states reach row -1 of the box (above the field: open). */
static const int8_t CELLS[7][4][4][2] = {
  /* I */ {{{0,0},{1,0},{2,0},{3,0}}, {{2,-1},{2,0},{2,1},{2,2}}, {{0,1},{1,1},{2,1},{3,1}}, {{1,-1},{1,0},{1,1},{1,2}}},
  /* O */ {{{1,0},{2,0},{1,1},{2,1}}, {{1,0},{2,0},{1,1},{2,1}},  {{1,0},{2,0},{1,1},{2,1}}, {{1,0},{2,0},{1,1},{2,1}}},
  /* T */ {{{1,0},{0,1},{1,1},{2,1}}, {{1,0},{1,1},{2,1},{1,2}},  {{0,1},{1,1},{2,1},{1,2}}, {{1,0},{0,1},{1,1},{1,2}}},
  /* S */ {{{1,0},{2,0},{0,1},{1,1}}, {{1,0},{1,1},{2,1},{2,2}},  {{1,1},{2,1},{0,2},{1,2}}, {{0,0},{0,1},{1,1},{1,2}}},
  /* Z */ {{{0,0},{1,0},{1,1},{2,1}}, {{2,0},{1,1},{2,1},{1,2}},  {{0,1},{1,1},{1,2},{2,2}}, {{1,0},{0,1},{1,1},{0,2}}},
  /* J */ {{{0,0},{0,1},{1,1},{2,1}}, {{1,0},{2,0},{1,1},{1,2}},  {{0,1},{1,1},{2,1},{2,2}}, {{1,0},{1,1},{0,2},{1,2}}},
  /* L */ {{{2,0},{0,1},{1,1},{2,1}}, {{1,0},{1,1},{1,2},{2,2}},  {{0,1},{1,1},{2,1},{0,2}}, {{0,0},{1,0},{1,1},{1,2}}},
};

/* ---- state ---------------------------------------------------------------- */

static bool two_p;
static uint8_t frames;        /* free-running; the player's timing seeds the randomizer */
static uint8_t seed_v;

static uint8_t phase, front, result;
static bool full[H];
static uint8_t clr_n, clr_rows[4], flash_save[4 * W], flash_t;
static uint8_t post[H], src[H], rb;

static uint8_t cur, next, rot, grav, lock_t, resets;
static int8_t px, py;
static uint8_t das;
static int8_t das_dir, shift;
static uint8_t bag[7], bag_i;

static uint32_t score;
static uint16_t lines;
static uint8_t level;
static bool panel_dirty;

static uint8_t out_q[8], out_head, out_n;
static uint8_t stage[4], stage_n;      /* garbage rows of a batch still arriving */
static uint8_t in_q[H], in_n;          /* complete rows waiting for our next spawn */
static uint8_t gap_state;
static bool topout_pending;

/* ---- field queries -------------------------------------------------------- */

static bool fits(uint8_t k, uint8_t r, int8_t x, int8_t y) {
  for (uint8_t i = 0; i < 4; i++) {
    int8_t cx = x + CELLS[k][r][i][0], cy = y + CELLS[k][r][i][1];
    if (cx < 0 || cx >= W || cy >= H) return false;
    if (cy >= 0 && tile(&well, BUF[front] + cx, cy) != empty) return false;
  }
  return true;
}

static bool row_full(uint8_t r) {
  for (uint8_t c = 0; c < W; c++) if (tile(&well, BUF[front] + c, r) == empty) return false;
  return true;
}

static bool row_empty(uint8_t r) {
  for (uint8_t c = 0; c < W; c++) if (tile(&well, BUF[front] + c, r) != empty) return false;
  return true;
}

/* ---- pieces --------------------------------------------------------------- */

static uint8_t draw_piece(void) {
  if (bag_i == 7) {
    for (uint8_t i = 0; i < 7; i++) bag[i] = i;
    for (uint8_t i = 6; i >= 1; i--) {      /* Fisher–Yates */
      uint8_t k = rnd(0, i), t = bag[i];
      bag[i] = bag[k]; bag[k] = t;
    }
    bag_i = 0;
  }
  return bag[bag_i++];
}

static void top_out(void) {
  phase = PH_OVER;
  if (!two_p) { result = R_OVER; play(over); }
  else if (result == R_NONE) topout_pending = true;  /* sent next frame; the reply decides lose or draw */
}

static void spawn(void) {
  cur = next;
  next = draw_piece();
  rot = 0; px = SPAWN_X; py = 0;
  grav = 0; lock_t = 0; resets = 0;
  if (fits(cur, rot, px, py)) phase = PH_FALL;
  else top_out();
}

static bool try_rotate(uint8_t dir) {   /* dir 1 = clockwise, 3 = counterclockwise */
  uint8_t r = (rot + dir) & 3;
  for (uint8_t i = 0; i < 3; i++) {
    if (fits(cur, r, px + KICKS[i], py)) { rot = r; px += KICKS[i]; return true; }
  }
  return false;
}

static void add_score(uint32_t n) {
  score += n;
  if (score > SCORE_MAX) score = SCORE_MAX;
  panel_dirty = true;
}

/* ---- input timing --------------------------------------------------------- */

static void track_das(void) {            /* every Play frame; moves only happen while falling */
  shift = 0;
  if (pressed(J_LEFT)) { das_dir = -1; das = 0; shift = -1; }
  else if (pressed(J_RIGHT)) { das_dir = 1; das = 0; shift = 1; }
  else if ((das_dir < 0 && held(J_LEFT)) || (das_dir > 0 && held(J_RIGHT))) {
    das++;
    if (das == DAS_DELAY || das == DAS_DELAY + DAS_REPEAT) {   /* frames 16, 22, 28, ... after the press */
      das = DAS_DELAY;
      shift = das_dir;
    }
  } else das_dir = 0;
}

/* ---- locking, clearing, garbage ------------------------------------------- */

static void send_garbage(uint8_t n) {
  for (uint8_t i = 0; i < n; i++) {
    gap_state = (uint8_t)(gap_state * 109 + 89);     /* sender-side LCG, separate from rnd so both bags stay equal */
    uint8_t gap = ((gap_state >> 4) * 10) >> 4;      /* 0..9 */
    out_q[(out_head + out_n) & 7] = (i == n - 1 ? L_GARB_END : L_GARB) | gap;
    out_n++;
  }
}

static void lock_piece(void) {
  for (uint8_t i = 0; i < 4; i++) if (py + CELLS[cur][rot][i][1] < 0) { top_out(); return; }
  for (uint8_t i = 0; i < 4; i++)
    settile(&well, BUF[front] + px + CELLS[cur][rot][i][0], py + CELLS[cur][rot][i][1], PIECE_TILE[cur]);
  play(lock);
  clr_n = 0;
  for (uint8_t r = 0; r < H; r++) {
    full[r] = row_full(r);
    if (full[r]) {
      for (uint8_t c = 0; c < W; c++) flash_save[clr_n * W + c] = tile(&well, BUF[front] + c, r);
      clr_rows[clr_n++] = r;
    }
  }
  if (clr_n) {
    add_score((uint32_t)LINE_SCORE[clr_n] * (level + 1));   /* the level before these lines count (T3) */
    lines += clr_n;
    level = lines / 10;
    if (two_p) send_garbage(GARBAGE_SENT[clr_n]);
    play(clr_n == 4 ? four : cleared);
    phase = PH_FLASH; flash_t = 0;
  } else if (in_n) {
    phase = PH_REBUILD; rb = 0;                             /* starts next frame */
  } else spawn();
}

static void set_rows(bool show) {
  for (uint8_t n = 0; n < clr_n; n++)
    for (uint8_t c = 0; c < W; c++)
      settile(&well, BUF[front] + c, clr_rows[n], show ? flash_save[n * W + c] : empty);
}

static bool plan_rebuild(void) {          /* false = garbage pushed blocks out the top */
  int8_t w = H - 1;                       /* surviving rows pack toward the bottom */
  for (int8_t r = H - 1; r >= 0; r--) if (!full[r]) post[w--] = r;
  while (w >= 0) post[w--] = NO_ROW;
  uint8_t take = in_n;
  for (uint8_t t = 0; t < take; t++) if (post[t] != NO_ROW && !row_empty(post[t])) return false;
  for (uint8_t r = 0; r < H; r++)
    src[r] = r + take < H ? post[r + take] : GARB_ROW + in_q[r + take - H];  /* first row received ends up highest */
  in_n = 0;
  return true;
}

static void copy_row(uint8_t r) {
  uint8_t s = src[r];
  for (uint8_t c = 0; c < W; c++) {
    uint8_t t;
    if (s == NO_ROW) t = empty;
    else if (s >= GARB_ROW) t = (c == s - GARB_ROW) ? empty : garbage;
    else t = tile(&well, BUF[front] + c, s);
    settile(&well, BUF[1 - front] + c, r, t);
  }
}

/* ---- link ------------------------------------------------------------------ */

static void exchange(void) {              /* the one link() call of the frame */
  uint8_t out = L_NOP;
  if (topout_pending) out = L_TOPOUT;
  else if (out_n) { out = out_q[out_head]; out_head = (out_head + 1) & 7; out_n--; }
  uint8_t rx = link(out);
  uint8_t tag = rx & 0xF0;
  if (tag == L_GARB || tag == L_GARB_END) {
    if (stage_n < 4) stage[stage_n++] = rx & 0x0F;
    if (tag == L_GARB_END) {              /* a batch counts only once complete (T6) */
      for (uint8_t i = 0; i < stage_n; i++) if (in_n < H) in_q[in_n++] = stage[i];
      stage_n = 0;
    }
  }
  if (topout_pending) {
    topout_pending = false;
    if (result == R_NONE) result = (rx == L_TOPOUT) ? R_DRAW : R_LOSE;
  } else if (rx == L_TOPOUT && result == R_NONE) {
    result = R_WIN;
    phase = PH_OVER;
  }
}

/* ---- drawing --------------------------------------------------------------- */

static void draw_panel(void) {
  char buf[8];
  sprintf(buf, "%06lu", score); text_win(buf, 1, 5);   /* INVENTED: text_win(s, col, row) = text(..., layer=win) */
  sprintf(buf, "%02u", level);  text_win(buf, 1, 8);
  sprintf(buf, "%03u", lines);  text_win(buf, 1, 11);
}

static void draw_sprites(void) {          /* sprite() draws for this frame only; undrawn sprites vanish */
  if (phase == PH_FALL)
    for (uint8_t i = 0; i < 4; i++) {
      int8_t y = py + CELLS[cur][rot][i][1];
      if (y >= 0) sprite(block, cur, 8 * (1 + px + CELLS[cur][rot][i][0]), 8 * y, false, 0);
    }
  if (result == R_NONE)
    for (uint8_t i = 0; i < 4; i++)
      sprite(block, next, PREVIEW_X + 8 * CELLS[next][0][i][0], PREVIEW_Y + 8 * CELLS[next][0][i][1], false, 0);
}

/* ---- scenes ---------------------------------------------------------------- */

static void title(void) {
  clear();
  window(WINDOW_OFF);                     /* INVENTED: WINDOW_OFF, C's spelling of window(off) */
  scroll(0, 0);
  center("BLOCKS", 3);
  text("1 PLAYER", 6, 9);
  text("2 PLAYER", 6, 11);
  for (;;) {
    frames++;
    if (pressed(J_UP) || pressed(J_DOWN)) two_p = !two_p;
    text(two_p ? " " : "▶", 4, 9);
    text(two_p ? "▶" : " ", 4, 11);
    if (pressed(J_START)) {
      if (!two_p) { seed_v = frames; return; }
      if (linked()) return;
    }
    wait_vbl();
  }
}

static bool lobby(void) {                 /* seed handshake; false = B pressed. See strain.md */
  bool seen = false;
  clear();
  center("2 PLAYER LINK", 4);
  center("WAITING...", 9);
  center("B: BACK", 15);
  for (;;) {
    wait_vbl();
    frames++;
    if (pressed(J_B)) return false;
    bool leading = seen && pressed(J_START);
    if (leading) seed_v = frames;
    uint8_t rx = link(leading ? L_SEED_HI | (seed_v >> 4) : L_LOBBY);
    if ((rx & 0xF0) == L_SEED_HI) {       /* the partner pressed Start, maybe on this same frame */
      uint8_t theirs = (rx & 0x0F) << 4;
      wait_vbl();
      rx = link(leading ? L_SEED_LO | (seed_v & 0x0F) : L_LOBBY);
      theirs |= rx & 0x0F;
      seed_v = leading ? (seed_v > theirs ? seed_v : theirs) : theirs;   /* a tie: both take the larger seed */
      return true;
    }
    if (leading) {                        /* we alone pressed Start */
      wait_vbl();
      link(L_SEED_LO | (seed_v & 0x0F));
      return true;
    }
    if (rx == L_LOBBY && !seen) { seen = true; center("PRESS START", 9); }
  }
}

static void play_game(void) {
  load(&well);
  front = 0;
  scroll(0, 0);
  window(0);
  WX_REG = PANEL_WX;
  text_win("NEXT", 1, 0);
  text_win("SCORE", 1, 4);
  text_win("LEVEL", 1, 7);
  text_win("LINES", 1, 10);
  if (two_p) text_win("LINK", 1, 14);
  score = 0; lines = 0; level = 0; das_dir = 0; bag_i = 7;
  out_n = 0; stage_n = 0; in_n = 0; topout_pending = false; result = R_NONE;
  seed(seed_v);
  gap_state = seed_v;
  next = draw_piece();
  spawn();
  draw_panel();
  draw_sprites();

  for (;;) {
    wait_vbl();
    if (two_p) exchange();                /* first, so this frame's garbage and results are known */
    track_das();
    panel_dirty = false;

    switch (phase) {
    case PH_FALL: {
      bool moved = false;
      if (pressed(J_A)) moved = try_rotate(1);
      else if (pressed(J_B)) moved = try_rotate(3);
      if (shift && fits(cur, rot, px + shift, py)) { px += shift; moved = true; }
      if (moved && lock_t > 0 && resets < MAX_RESETS) { lock_t = 0; resets++; }

      uint8_t every = GRAVITY[level < 10 ? level : 10];
      bool soft = held(J_DOWN) && SOFT_EVERY < every;
      if (soft) every = SOFT_EVERY;
      if (++grav >= every) {
        grav = 0;
        if (fits(cur, rot, px, py + 1)) { py++; if (soft) add_score(1); }
      }
      if (!fits(cur, rot, px, py + 1)) {
        if (lock_t >= LOCK_FRAMES) lock_piece();
        else lock_t++;
      }
      break;
    }
    case PH_FLASH:                        /* frames L+1 … L+24 after the lock at L */
      flash_t++;
      if (flash_t == 24) { phase = PH_REBUILD; rb = 0; }
      else if (((flash_t - 1) & 3) == 0) set_rows(((flash_t - 1) >> 2) & 1);   /* blank 1, 9, 17; restore 5, 13, 21 */
      break;
    case PH_REBUILD:                      /* 5 frames of copying */
      if (rb == 0 && !plan_rebuild()) { top_out(); break; }
      for (uint8_t i = 0; i < ROWS_PER_FRAME && rb < H; i++) copy_row(rb++);
      if (rb == H) phase = PH_FLIP;
      break;
    case PH_FLIP:
      front = 1 - front;
      scroll(SCX[front], 0);
      spawn();
      break;
    case PH_OVER:
      break;
    }

    if (panel_dirty) draw_panel();
    draw_sprites();

    if (phase == PH_OVER && result != R_NONE) {
      if (result == R_OVER) text("GAME OVER", BUF[front], 8);
      else if (result == R_WIN) text(" YOU WIN", BUF[front], 8);
      else if (result == R_LOSE) text(" YOU LOSE", BUF[front], 8);
      else text("   DRAW", BUF[front], 8);
      do {                                /* keep answering the link while the result shows */
        wait_vbl();
        if (two_p) exchange();
      } while (!pressed(J_START));
      return;
    }
  }
}

void main(void) {
  for (;;) {
    title();
    if (two_p && !lobby()) continue;
    play_game();
  }
}
