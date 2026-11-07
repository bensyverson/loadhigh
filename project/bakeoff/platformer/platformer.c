// Game 3 — one-screen platformer, in C (GBDK-2020 style).
#include <stdint.h>
#include <stdbool.h>
#include "gbhl.h"

// INVENTED: fxl — a 16.8 fixed-point position (int32_t); fx (8.8) tops out at 127.996 and the screen is 160 wide.
// INVENTED: Obj and Hit — the runtime's C types behind move() and overlaps():
//   typedef struct { fxl x, y; fx vx, vy; uint8_t bx, by, bw, bh; } Obj;   // hitbox = offset (bx,by) + size (bw,bh)
//   typedef struct { bool hitx, hity, ground; } Hit;
//   Hit move(Obj *o, const Map *m, const uint8_t *solid, const uint8_t *oneway);  // tile lists end in TILE_END
// INVENTED: Legend and load(map, legend); map_char(map, x, y) returns the literal's character at a cell.
// INVENTED: window(row, rows) and WINDOW_OFF; text_win() is text() on the window layer.
// INVENTED: FONT_HEART, FONT_COIN — the built-in font's codes for ♥ and ●.

SPRITE(hero, 16, 16, idle, run1, run2, jump, fall, dead);
SPRITE(walker, 16, 16, walk1, walk2, squashed);
TILES(floor, block, ledge, spike, coin_tile, door, door_open);   // floor = empty space
SFX(stomp); SFX(coin); SFX(open);

// 20x18 cells in screen coordinates. Row 0 hides behind the window HUD and is a solid ceiling.
MAP(level,
  "####################",
  "#..................#",
  "#..o..........o....#",
  "#.=====....=====...#",
  "#..................#",
  "#.................D#",
  "#...o......o......D#",
  "#.....########.#####",
  "#.............w....#",
  "#........o.........#",
  "#===..........====.#",
  "#..................#",
  "#.o.............o..#",
  "#......#####.......#",
  "#.@..........w.....#",
  "#......o...........#",
  "#####^^^^^##########",
  "####################");
static const Legend level_legend[] = {
  {'.', floor}, {'#', block}, {'=', ledge}, {'^', spike}, {'o', coin_tile}, {'D', door}, {'@', floor}, {'w', floor},
};

#define ACCEL         FX(0.125)   // px/f², Left/Right held
#define DECEL         FX(0.25)    // px/f², neither held
#define MAX_VX        FX(1.5)
#define GRAVITY       FX(0.25)
#define TERMINAL      FX(4.0)
#define JUMP_VY       FX(-4.0)
#define CUT_VY        FX(-1.0)    // releasing A while rising faster than this
#define BOUNCE_VY     FX(-3.0)    // stomp bounce and death hop
#define WALK_VX       FX(0.5)
#define COYOTE        6           // A still jumps on the 1st..6th frame that starts airborne
#define BUFFER        4           // an A press 1..4 frames before the first grounded frame still jumps
#define STOMP_REACH   4           // px: feet may be this far below a walker's top
#define COINS         8
#define DEATH_FRAMES  90
#define SQUASH_FRAMES 30
#define OFFSCREEN     144
#define LEVEL_W       20
#define LEVEL_H       18
#define MAX_WALKERS   2

#define PX(v)  ((fxl)(v) << 8)          // whole pixels -> fxl
#define PIX(p) ((int16_t)((p) >> 8))    // fxl -> whole pixels (truncates)

enum { PLAY, GAME_OVER, WIN };
enum { WALKING, SQUASHED, GONE };

typedef struct {
  Obj o;
  fxl home_x, home_y;
  bool alive, flip;
  uint8_t air;      // frames started airborne; 0 = grounded
  uint8_t since_a;  // frames since A was pressed
  uint8_t run_t;    // frames already spent running
} Hero;

typedef struct { Obj o; int8_t dir; uint8_t state, t; } Walker;

static const uint8_t SOLID[]  = { block, TILE_END };
static const uint8_t ONEWAY[] = { ledge, TILE_END };

static Hero player;
static Walker walkers[MAX_WALKERS];
static uint8_t n_walkers, lives, coins, death_t, scene;

static void draw_hud(void) {
  char s[] = { FONT_HEART, '0' + lives, ' ', ' ', FONT_COIN, '0' + coins, '/', '0' + COINS, 0 };
  text_win(s, 0, 0);
}

static void show_end(const char *msg, uint8_t next) {
  window(WINDOW_OFF, 0);
  clear();
  center(msg, 8);
  scene = next;
}

// The first cell of tile t under o's hitbox, if any.
static bool touching(const Obj *o, uint8_t t, uint8_t *cx, uint8_t *cy) {
  int16_t x0 = PIX(o->x) + o->bx, y0 = PIX(o->y) + o->by;
  for (uint8_t y = y0 >> 3; y <= (y0 + o->bh - 1) >> 3; y++)
    for (uint8_t x = x0 >> 3; x <= (x0 + o->bw - 1) >> 3; x++)
      if (tile(&level, x, y) == t) { *cx = x; *cy = y; return true; }
  return false;
}

static void open_door(void) {
  for (uint8_t y = 0; y < LEVEL_H; y++)
    for (uint8_t x = 0; x < LEVEL_W; x++)
      if (tile(&level, x, y) == door) settile(&level, x, y, door_open);
  play(open);
}

static void place_player(void) {
  player.o.x = player.home_x; player.o.y = player.home_y;
  player.o.vx = 0; player.o.vy = 0;
  player.alive = true; player.air = COYOTE + 1; player.since_a = BUFFER + 1; player.run_t = 0;
}

static void new_game(void) {
  lives = 3; coins = 0; n_walkers = 0;
  load(&level, level_legend);
  for (uint8_t y = 0; y < LEVEL_H; y++)
    for (uint8_t x = 0; x < LEVEL_W; x++) {
      char c = map_char(&level, x, y);
      if (c == '@') {
        player.home_x = PX(x * 8); player.home_y = PX(y * 8);
        player.o.bx = 2; player.o.by = 1; player.o.bw = 12; player.o.bh = 15;   // bottom-centered: feet = y + 16
      } else if (c == 'w' && n_walkers < MAX_WALKERS) {
        Walker *w = &walkers[n_walkers++];
        w->o.x = PX(x * 8); w->o.y = PX(y * 8); w->o.vx = 0; w->o.vy = 0;
        w->o.bx = 0; w->o.by = 0; w->o.bw = 16; w->o.bh = 16;
        w->dir = 1; w->state = WALKING; w->t = 0;
      }
    }
  place_player();
  window(0, 1);
  draw_hud();
  scene = PLAY;
}

static void die(void) {
  player.alive = false;
  player.o.vx = 0; player.o.vy = BOUNCE_VY;
  death_t = DEATH_FRAMES;
}

static void player_update(void) {
  Hero *h = &player;
  int8_t dx = (int8_t)held(J_RIGHT) - (int8_t)held(J_LEFT);
  uint8_t cx, cy;

  h->run_t = (h->air == 0 && h->o.vx != 0) ? h->run_t + 1 : 0;   // counts last frame

  if (dx) {
    h->o.vx += ACCEL * dx;
    if (h->o.vx > MAX_VX) h->o.vx = MAX_VX;
    if (h->o.vx < -MAX_VX) h->o.vx = -MAX_VX;
    h->flip = dx < 0;
  } else if (h->o.vx > 0) {
    h->o.vx = h->o.vx > DECEL ? h->o.vx - DECEL : 0;
  } else if (h->o.vx < 0) {
    h->o.vx = h->o.vx < -DECEL ? h->o.vx + DECEL : 0;
  }

  // the jump frame sets vy instead of applying gravity
  if (pressed(J_A)) h->since_a = 0;
  else if (h->since_a <= BUFFER) h->since_a++;
  if (h->since_a <= BUFFER && h->air <= COYOTE) {
    h->o.vy = JUMP_VY; h->since_a = BUFFER + 1; h->air = COYOTE + 1;
  } else {
    h->o.vy += GRAVITY;
    if (h->o.vy > TERMINAL) h->o.vy = TERMINAL;
  }
  if (released(J_A) && h->o.vy < CUT_VY) h->o.vy = CUT_VY;

  Hit r = move(&h->o, &level, SOLID, ONEWAY);
  if (r.ground) h->air = 0;
  else if (h->air <= COYOTE) h->air++;

  if (touching(&h->o, coin_tile, &cx, &cy)) {
    settile(&level, cx, cy, floor);
    play(coin);
    if (++coins == COINS) open_door();
    draw_hud();
  }
  if (touching(&h->o, spike, &cx, &cy)) die();
  else if (touching(&h->o, door_open, &cx, &cy)) show_end("YOU WIN", WIN);
}

// dead: hop, fall through everything until off-screen; the life goes 90 frames later
static void corpse_update(void) {
  player.o.vy += GRAVITY;
  if (player.o.vy > TERMINAL) player.o.vy = TERMINAL;
  if (PIX(player.o.y) < OFFSCREEN) player.o.y += player.o.vy;
  if (--death_t) return;
  lives--;
  draw_hud();
  if (lives == 0) show_end("GAME OVER", GAME_OVER);
  else place_player();
}

static void walker_update(Walker *w) {
  if (w->state == GONE) return;
  if (w->state == SQUASHED) { if (--w->t == 0) w->state = GONE; return; }
  // turn at a ledge: no block or ledge under the pixel just past the leading edge
  int16_t ahead = w->dir > 0 ? PIX(w->o.x) + 16 : PIX(w->o.x) - 1;
  uint8_t under = tile(&level, ahead >> 3, (PIX(w->o.y) >> 3) + 2);
  if (under != block && under != ledge) w->dir = -w->dir;
  w->o.vx = WALK_VX * w->dir;
  if (move(&w->o, &level, SOLID, 0).hitx) w->dir = -w->dir;
  w->t++;
}

static void contacts(void) {
  for (uint8_t i = 0; i < n_walkers && player.alive; i++) {
    Walker *w = &walkers[i];
    if (w->state != WALKING || !overlaps(&player.o, &w->o)) continue;
    if (player.o.vy > 0 && player.o.y + PX(16) <= w->o.y + PX(STOMP_REACH)) {
      w->state = SQUASHED; w->t = SQUASH_FRAMES;
      player.o.vy = BOUNCE_VY;
      play(stomp);
    } else {
      die();
    }
  }
}

static void draw(void) {
  uint8_t f;
  if (!player.alive) f = dead;
  else if (player.air) f = player.o.vy < 0 ? jump : fall;
  else if (player.o.vx == 0) f = idle;
  else f = (player.run_t & 8) ? run2 : run1;
  sprite(hero, f, PIX(player.o.x), PIX(player.o.y), player.flip, 0);

  for (uint8_t i = 0; i < n_walkers; i++) {
    Walker *w = &walkers[i];
    if (w->state == GONE) continue;
    f = w->state == SQUASHED ? squashed : (w->t & 8) ? walk2 : walk1;
    sprite(walker, f, PIX(w->o.x), PIX(w->o.y), w->dir < 0, 0);
  }
}

static void play_frame(void) {
  if (player.alive) player_update(); else corpse_update();
  if (scene != PLAY) return;
  for (uint8_t i = 0; i < n_walkers; i++) walker_update(&walkers[i]);
  contacts();
  draw();
}

void main(void) {
  new_game();
  for (;;) {
    if (scene == PLAY) play_frame();
    else if (pressed(J_START)) new_game();
    wait_vbl();
  }
}
