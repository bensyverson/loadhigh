// Starfall — game 5, the vertical shmup, in C (GBDK-2020 style).
// Positions are sprite top-left corners in screen pixels; spawn x in the wave table is the left edge.
#include <stdint.h>
#include <stdbool.h>
#include "gbhl.h"

// INVENTED: asset macros namespace what they declare — SPRITE(boom, ...) gives spr_boom and frame
// constants boom_f1... (type spr_t), SFX(boom) gives sfx_boom, MAP(stars, ...) gives map_stars. The spec names a
// sprite and a sound `boom`, and C has one namespace, so the bare names in the primer would collide.
SPRITE(ship, 16, 16, center, bank);
SPRITE(shot, 8, 8);
SPRITE(ebullet, 8, 8);
SPRITE(dart, 16, 16);
SPRITE(turret, 16, 16);
SPRITE(boss, 32, 32);
SPRITE(boom, 16, 16, f1, f2, f3, f4);
TILES(space, star1, star2);
SFX(shoot);
SFX(boom);
PALETTE(flash);                 // INVENTED: PALETTE() macro, by analogy with SPRITE/TILES/SFX

MAP(stars,
    "...........*.......+",
    "..............+.+...",
    ".+.+................",
    "............*..+....",
    "...*...+............",
    "......+.+...........",
    "..+.........+.......",
    "..............+....*",
    "+...+...............",
    ".....++.............",
    "..........+......*..",
    "......+.............",
    ".........+.+........",
    ".....+..+...........",
    "..........+........*",
    "*.........+.........",
    ".........+..........",
    "..........+....+....",
    ".....+..+...........",
    "*..........+........",
    "............*+......",
    "+*..................",
    ".....*+.............",
    ".......+...*........",
    "........+..*........",
    "...*.......+........",
    ".++.................",
    "..........*........+",
    "....+...*...........",
    ".........*.......+..",
    ".....+....+.........",
    "....*....+..........");
const map_legend_t stars_legend[] = { {'.', space}, {'+', star1}, {'*', star2} };

// fx (8.8 in int16_t) tops out at 127.996 px, short of the 160x144 screen, so positions are 12.4
// fixed point instead. Velocities share the unit so they add directly.
typedef int16_t q4;
#define Q(v)     ((q4)((v) * 16))
#define QI(v)    ((v) >> 4)            // q4 -> whole pixels
#define FX_Q(f)  ((q4)((f) >> 4))      // fx (8.8) -> q4

typedef enum { DART, TURRET, BOSS } kind_t;

typedef struct { bool live; q4 x, y; } shot_t;
typedef struct { bool live; q4 x, y, vx, vy; } bullet_t;
typedef struct { bool live; q4 x, y; uint8_t age; } boom_t;
typedef struct {
  bool live; kind_t kind; q4 x, y; uint8_t hp; uint16_t age;
  q4 x0;                        // dart: sine center
  int8_t dir; uint8_t cd;       // boss: heading, fire countdown
  bool flash;                   // boss: hit this frame
} enemy_t;

static const uint8_t  HP[]   = { 1, 4, 30 };
static const uint16_t PTS[]  = { 100, 300, 5000 };
static const uint8_t  SIZE[] = { 16, 16, 32 };
static const spr_t * const SPR[] = { spr_dart, spr_turret, spr_boss };

// Waves: each starts at the later of its time and "previous wave fully spawned and all gone".
typedef struct { uint8_t at; kind_t kind; uint8_t x; } spawn_t;     // at: frames after wave start
typedef struct { uint16_t t; uint8_t n; const spawn_t *s; } wave_t;
static const spawn_t W1[] = { {0, DART, 24}, {20, DART, 48}, {40, DART, 72}, {60, DART, 96}, {80, DART, 120} };
static const spawn_t W2[] = { {0, TURRET, 40}, {0, TURRET, 120} };
static const spawn_t W3[] = { {0, DART, 80}, {15, DART, 64}, {15, DART, 96}, {30, DART, 48}, {30, DART, 112} };
static const spawn_t W4[] = { {0, BOSS, 64} };
static const wave_t WAVES[] = { {60, 5, W1}, {360, 2, W2}, {600, 5, W3}, {900, 1, W4} };
#define NWAVES 4

#define NSHOT 4
#define NBULLET 12
#define NENEMY 8
#define NBOOM 8
static shot_t   shots[NSHOT];
static bullet_t bullets[NBULLET];
static enemy_t  enemies[NENEMY];
static boom_t   booms[NBOOM];

static struct { q4 x, y; int8_t dx; uint8_t cool, invuln, down; } ship;   // down > 0: exploding
static uint16_t score, clk, wave_at;   // clk: the wave clock, which doesn't run while paused
static uint8_t  lives, sy, wave, spawned;

#define FREE_SLOT(arr, n, k) for (k = 0; k < (n) && arr[k].live; k++)   // leaves k == n when full

static bool hit(q4 ax, q4 ay, uint8_t aw, uint8_t ah, q4 bx, q4 by, uint8_t bw, uint8_t bh) {
  int16_t x1 = QI(ax), y1 = QI(ay), x2 = QI(bx), y2 = QI(by);
  return x1 < x2 + bw && x2 < x1 + aw && y1 < y2 + bh && y2 < y1 + ah;
}

static uint8_t enemy_count(void) {
  uint8_t n = 0;
  for (uint8_t k = 0; k < NENEMY; k++) n += enemies[k].live;
  return n;
}

static void spawn_boom(q4 x, q4 y) {
  uint8_t k;
  FREE_SLOT(booms, NBOOM, k);
  if (k < NBOOM) { booms[k].live = true; booms[k].x = x; booms[k].y = y; booms[k].age = 0; }
  play(sfx_boom);
}

// One bullet from center (cx, cy) toward the ship's center, turned by deg. aim() takes fx points
// and a ±160 px delta overflows fx, so it aims along the half-delta (direction is all it needs).
static void fire(q4 cx, q4 cy, int8_t deg) {
  v2 from = { 0, 0 };
  v2 to = { (fx)((ship.x + Q(8) - cx) << 3), (fx)((ship.y + Q(8) - cy) << 3) };
  v2 v = rotate(aim(from, to, FX(1.5), 16), deg);
  uint8_t k;
  FREE_SLOT(bullets, NBULLET, k);
  if (k == NBULLET) return;
  bullet_t *b = &bullets[k];
  b->live = true;
  b->x = cx - Q(4); b->y = cy - Q(4);
  b->vx = FX_Q(v.x); b->vy = FX_Q(v.y);
}

static void hurt(void) {
  if (ship.down || ship.invuln) return;
  lives--;
  ship.down = 16;
  spawn_boom(ship.x, ship.y);
}

static void reset_stage(void) {
  for (uint8_t k = 0; k < NSHOT; k++) shots[k].live = false;
  for (uint8_t k = 0; k < NBULLET; k++) bullets[k].live = false;
  for (uint8_t k = 0; k < NENEMY; k++) enemies[k].live = false;
  for (uint8_t k = 0; k < NBOOM; k++) booms[k].live = false;
  ship.x = Q(72); ship.y = Q(120); ship.dx = 0; ship.cool = ship.invuln = ship.down = 0;
  score = 0; lives = 3; clk = 0; sy = 0; wave = 0; spawned = 0; wave_at = 0;
  clear();
  load(map_stars);
  window(0, 1);                 // INVENTED: window(row, rows) — a 1-row band, so the HUD sits on top of the scrolling field
  text("SCORE", 0, 0, LAYER_WIN);   // INVENTED: text()'s fourth argument picks the layer (C has no named arguments)
}

// ---------------------------------------------------------------- per-frame pieces

static void steer_and_fire(void) {
  if (ship.invuln) ship.invuln--;
  if (ship.down) {
    if (--ship.down == 0 && lives) { ship.x = Q(72); ship.y = Q(120); ship.invuln = 120; }
    return;
  }
  ship.dx = held(J_RIGHT) - held(J_LEFT);
  ship.x = clamp(ship.x + ship.dx * Q(1.5), 0, Q(144));     // diagonals not normalized
  ship.y = clamp(ship.y + (held(J_DOWN) - held(J_UP)) * Q(1.5), Q(8), Q(128));
  if (!held(J_A)) { ship.cool = 0; return; }
  if (ship.cool == 0) {
    uint8_t k;
    FREE_SLOT(shots, NSHOT, k);
    if (k < NSHOT) {
      shots[k].live = true; shots[k].x = ship.x + Q(4); shots[k].y = ship.y - Q(8);
      play(sfx_shoot);
    }
    ship.cool = 8;
  }
  ship.cool--;
}

static void step_boss(enemy_t *b) {
  if (b->age <= 120) { b->y = Q(-32) + b->age * 112 / 15; return; }   // entry: 56 px (896 q4) over 120 frames; 896/120 = 112/15, kept in 16 bits
  bool phase2 = b->hp <= 15;
  b->x += (phase2 ? Q(1) : Q(0.5)) * b->dir;
  if (b->x <= 0) { b->x = 0; b->dir = 1; }
  else if (b->x >= Q(128)) { b->x = Q(128); b->dir = -1; }
  if (--b->cd) return;
  q4 cx = b->x + Q(16), cy = b->y + Q(16);
  if (phase2) { fire(cx, cy, -20); fire(cx, cy, 0); fire(cx, cy, 20); b->cd = 40; }
  else        { fire(cx, cy, 0); b->cd = 60; }
}

static void move_all(void) {
  for (uint8_t k = 0; k < NSHOT; k++) {
    shot_t *s = &shots[k];
    if (!s->live) continue;
    s->y -= Q(4);
    if (s->y < Q(-8)) s->live = false;
  }
  for (uint8_t k = 0; k < NBULLET; k++) {
    bullet_t *b = &bullets[k];
    if (!b->live) continue;
    b->x += b->vx; b->y += b->vy;
    if (b->x < Q(-8) || b->x > Q(160) || b->y < Q(-8) || b->y > Q(144)) b->live = false;
  }
  for (uint8_t k = 0; k < NENEMY; k++) {
    enemy_t *e = &enemies[k];
    if (!e->live) continue;
    e->age++;
    e->flash = false;
    switch (e->kind) {
      case DART:
        e->x = e->x0 + FX_Q(24 * sin(e->age, 120));
        e->y += Q(1);
        break;
      case TURRET:
        e->y += Q(0.25);
        if (e->age % 45 == 0) fire(e->x + Q(8), e->y + Q(8), 0);
        break;
      case BOSS:
        step_boss(e);
        break;
    }
    if (e->y > Q(144)) e->live = false;
  }
  for (uint8_t k = 0; k < NBOOM; k++)
    if (booms[k].live && ++booms[k].age >= 16) booms[k].live = false;
}

static void collide(void) {
  for (uint8_t k = 0; k < NSHOT; k++) {
    shot_t *s = &shots[k];
    if (!s->live) continue;
    for (uint8_t m = 0; m < NENEMY; m++) {
      enemy_t *e = &enemies[m];
      if (!e->live || !hit(s->x, s->y, 8, 8, e->x, e->y, SIZE[e->kind], SIZE[e->kind])) continue;
      s->live = false;
      e->flash = e->kind == BOSS;
      if (--e->hp == 0) {
        uint8_t mid = e->kind == BOSS ? 8 : 0;    // boom is 16x16; center it on the boss
        e->live = false;
        spawn_boom(e->x + Q(mid), e->y + Q(mid));
        score += PTS[e->kind];
      }
      break;
    }
  }
  q4 hx = ship.x + Q(6), hy = ship.y + Q(6);        // 4x4 hitbox at the ship's center
  for (uint8_t k = 0; k < NBULLET; k++) {
    bullet_t *b = &bullets[k];
    if (b->live && !ship.down && !ship.invuln && hit(hx, hy, 4, 4, b->x, b->y, 8, 8)) { b->live = false; hurt(); }
  }
  for (uint8_t k = 0; k < NENEMY; k++) {
    enemy_t *e = &enemies[k];
    if (e->live && hit(hx, hy, 4, 4, e->x, e->y, SIZE[e->kind], SIZE[e->kind])) hurt();
  }
}

// Returns true once the boss is down and its explosion has finished.
static bool run_waves(void) {
  bool prev_done = wave == 0 || spawned == WAVES[wave - 1].n;
  if (wave < NWAVES && clk >= WAVES[wave].t && prev_done && enemy_count() == 0) {
    wave++; wave_at = clk; spawned = 0;
  }
  if (wave == 0) return false;
  const wave_t *w = &WAVES[wave - 1];
  while (spawned < w->n && w->s[spawned].at <= clk - wave_at) {
    const spawn_t *sp = &w->s[spawned++];
    uint8_t k;
    FREE_SLOT(enemies, NENEMY, k);
    if (k == NENEMY) break;                         // can't happen: no wave exceeds the pool
    enemy_t *e = &enemies[k];
    e->live = true; e->kind = sp->kind; e->hp = HP[sp->kind]; e->age = 0;
    e->x = e->x0 = Q(sp->x); e->y = sp->kind == BOSS ? Q(-32) : Q(-16);
    e->dir = 1; e->cd = 60; e->flash = false;
  }
  if (wave < NWAVES || spawned < w->n || enemy_count()) return false;
  for (uint8_t k = 0; k < NBOOM; k++) if (booms[k].live) return false;
  return true;
}

static void draw(void) {
  char buf[7];
  uint16_t n = score;
  for (int8_t d = 5; d >= 0; d--) { buf[d] = '0' + n % 10; n /= 10; }
  buf[6] = 0;
  text(buf, 6, 0, LAYER_WIN);
  for (uint8_t k = 0; k < 3; k++) text(k < lives ? "♥" : " ", 14 + k, 0, LAYER_WIN);
  scroll(0, sy);

  if (!ship.down && !(ship.invuln & 4))             // blinks every 4 frames while invulnerable
    sprite(spr_ship, ship.dx ? ship_bank : ship_center, QI(ship.x), QI(ship.y), ship.dx < 0, 0);
  for (uint8_t k = 0; k < NSHOT; k++)
    if (shots[k].live) sprite(spr_shot, 0, QI(shots[k].x), QI(shots[k].y), false, 0);
  for (uint8_t k = 0; k < NBULLET; k++)
    if (bullets[k].live) sprite(spr_ebullet, 0, QI(bullets[k].x), QI(bullets[k].y), false, 0);
  for (uint8_t k = 0; k < NENEMY; k++) {
    enemy_t *e = &enemies[k];
    if (e->live) sprite(SPR[e->kind], 0, QI(e->x), QI(e->y), false, e->flash ? pal_flash : 0);
  }
  for (uint8_t k = 0; k < NBOOM; k++)
    if (booms[k].live) sprite(spr_boom, booms[k].age >> 2, QI(booms[k].x), QI(booms[k].y), false, 0);
  flicker();
}

// ---------------------------------------------------------------- screens

static void wait_start(void) {
  do wait_vbl(); while (!pressed(J_START));
}

static void message(const char *s) {
  clear(); window(OFF); scroll(0, 0);
  center(s, 8);
}

static void pause(void) {
  center("PAUSE", ((sy >> 3) + 8) & 31);            // the background row now on screen row 8
  do { draw(); wait_vbl(); } while (!pressed(J_START));
  load(map_stars);                                  // repaint the row PAUSE covered
}

// Plays the stage; returns true on STAGE CLEAR, false on GAME OVER.
static bool stage(void) {
  reset_stage();
  for (;;) {
    if (pressed(J_START)) pause();                  // the clock stands still: nothing below runs
    clk++;
    if ((clk & 1) == 0) sy--;                       // 0.5 px/f downward; sy wraps at 256 = 32 tiles
    steer_and_fire();
    if (!ship.down && !lives) return false;         // explosion over, no lives left
    move_all();
    collide();
    if (run_waves()) return true;
    draw();
    wait_vbl();
  }
}

void main(void) {
  for (;;) {
    clear(); window(OFF); scroll(0, 0);
    center("STARFALL", 6);
    center("PRESS START", 12);
    wait_start();
    for (;;) {
      if (stage()) { message("STAGE CLEAR"); for (uint8_t k = 0; k < 180; k++) wait_vbl(); break; }
      message("GAME OVER");
      wait_start();
    }
  }
}
