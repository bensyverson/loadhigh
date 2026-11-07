#include "gbhl_runtime.h"

SPRITE(hero, 16, 16, down, up, side);
SPRITE(crate, 16, 16, plain, placed);
TILES(wall, floor, target);
SFX(push); SFX(bump);

LEGEND(sokoban, '#', wall, ' ', floor, '.', target, '$', SPAWN(crate), '*', SPAWN_ON(crate, target),
       '@', SPAWN(hero), '+', SPAWN_ON(hero, target));
MAP(level1, sokoban, 16, "#####", "#@$.#", "#####");
MAP(level2, sokoban, 16, "######", "#    #", "# #@ #", "# $* #", "# .* #", "#    #", "######");
MAP(level3, sokoban, 16, "#######", "#.  # #", "#.$   #", "#.## $#", "#  $ @#", "#######");
static const map_t *const levels[] = { &level1, &level2, &level3 };

#define MAX_CRATES 8
#define HISTORY 64

typedef struct { int8_t x, y; } cell_t;
typedef struct { uint8_t dir; uint8_t pushed; } step_t;

static const cell_t DIRS[4] = { {0, -1}, {0, 1}, {-1, 0}, {1, 0} };   /* up down left right */
static const uint8_t BUTTONS[4] = { J_UP, J_DOWN, J_LEFT, J_RIGHT };

static cell_t hero_c, crates[MAX_CRATES];
static uint8_t n_crates, facing, level, moves;
static step_t history[HISTORY];
static uint8_t h_head, h_size;             /* ring buffer */

static void on_spawn(uint8_t kind, int8_t x, int8_t y) {
    if (kind == KIND(hero)) { hero_c.x = x; hero_c.y = y; }
    else { crates[n_crates].x = x; crates[n_crates].y = y; n_crates++; }
}

static void start_level(void) {
    n_crates = 0; moves = 0; h_size = 0; facing = 1;
    load(levels[level], on_spawn);
}

static int8_t crate_at(int8_t x, int8_t y) {
    uint8_t i;
    for (i = 0; i < n_crates; i++) if (crates[i].x == x && crates[i].y == y) return i;
    return -1;
}

static uint8_t solved(void) {
    uint8_t i;
    for (i = 0; i < n_crates; i++) if (tile(levels[level], crates[i].x, crates[i].y) != target) return 0;
    return 1;
}

static void step(uint8_t d) {
    int8_t ax = hero_c.x + DIRS[d].x, ay = hero_c.y + DIRS[d].y;
    int8_t c = crate_at(ax, ay);
    facing = d;
    if (tile(levels[level], ax, ay) == wall) { play(bump); return; }
    if (c >= 0) {
        int8_t bx = ax + DIRS[d].x, by = ay + DIRS[d].y;
        if (tile(levels[level], bx, by) == wall || crate_at(bx, by) >= 0) { play(bump); return; }
        crates[c].x = bx; crates[c].y = by;
        play(push);
    }
    hero_c.x = ax; hero_c.y = ay;
    history[h_head].dir = d; history[h_head].pushed = c >= 0;
    h_head = (h_head + 1) % HISTORY;
    if (h_size < HISTORY) h_size++;
    moves++;
}

static void undo(void) {
    step_t s;
    if (!h_size) return;
    h_head = (h_head + HISTORY - 1) % HISTORY; h_size--;
    s = history[h_head];
    if (s.pushed) {
        int8_t c = crate_at(hero_c.x + DIRS[s.dir].x, hero_c.y + DIRS[s.dir].y);
        crates[c] = hero_c;
    }
    hero_c.x -= DIRS[s.dir].x; hero_c.y -= DIRS[s.dir].y;
    facing = s.dir;
    moves--;
}

static void draw(void) {
    uint8_t i;
    char buf[21];
    sprintf(buf, "L%u  MOVES %u", level + 1, moves);
    text(buf, 1, 0);
    for (i = 0; i < n_crates; i++)
        sprite(crate, tile(levels[level], crates[i].x, crates[i].y) == target ? 1 : 0,
               cell_x(crates[i].x), cell_y(crates[i].y), false, 0);
    sprite(hero, facing == 0 ? 1 : facing == 1 ? 0 : 2, cell_x(hero_c.x), cell_y(hero_c.y), facing == 2, 0);
}

void main(void) {
    uint8_t d;
    for (;;) {
        for (level = 0; level < 3; level++) {
            start_level();
            while (!solved()) {
                for (d = 0; d < 4; d++) if (pressed(BUTTONS[d])) { step(d); break; }
                if (d == 4) {
                    if (pressed(J_B)) undo();
                    else if (pressed(J_SELECT)) start_level();
                }
                draw();
                wait_vbl();
            }
            center("CLEAR", 9);
            freeze(90);
        }
        clear();
        center("THE END", 8);
        while (!pressed(J_START)) wait_vbl();
    }
}
