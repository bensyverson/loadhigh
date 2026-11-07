/* Game 6 — scrolling platformer (camera, streaming, banking): the C baseline,
   GBDK-2020 style against the shared runtime (revision 2).
   Game 3's physics, walkers, coins, lives and death carry over; see specs.md §3 and §6.

   INVENTED: C signatures for runtime calls whose common.md form uses keyword arguments
   or returns sets: move(o, map, solid, nsolid, oneway, noneway) -> move_result_t;
   tiles_under(o, map) -> a bitmask tested with TBIT(kind); cells_under(o, map, kind, out, max) -> count;
   text(s, col, row, layer); sprite(name, frame, x, y, flip, pal); frame constants named
   <sprite>_<frame> by SPRITE(). The C primer names these functions but not their signatures. */
#include <gb/gb.h>
#include <stdint.h>
#include <stdio.h>
#include "gbhl.h"

SPRITE(hero, 16, 16, idle, run1, run2, jump, fall, dead);
SPRITE(walker, 16, 16, walk1, walk2, squashed);
SPRITE(lift, 24, 8, plain);
TILES(sky, ground, plat, spikes, gold, door, door_open, flag, flag_on);
ANIMTILES(water, 16, water1, water2, water3, water4); /* INVENTED: C spelling of common.md's animtiles */
SFX(coin); SFX(stomp); SFX(open);
/* The tile set is loaded into VRAM once at boot, so which ROM bank it sits in only matters
   then; in the real project it lives in tiles.c behind `#pragma bank 255` like the levels. */

#define CAM_MAX   POS(864)          /* 128 tiles * 8 - 160 */
#define COINS     8
#define DOOR2_X   124               /* level 2's door (top cell) */
#define DOOR2_Y   13
#define MAX_LIFTS   4
#define MAX_SPAWNS  8
#define MAX_WALKERS 6
#define CELL_POS(c) ((pos_t)(c) << 11) /* cell -> pixels -> 16.8 */
#define PX(p)       ((int16_t)((p) >> 8)) /* 16.8 -> whole pixels, rounding down */

/* ------------------------------------------------------------------ levels
   Lower case is where a lift starts, upper case its far end.
   In the real project each level is its own file starting with `#pragma bank 255` (GBDK
   autobanking), referenced here with BANKREF_EXTERN. INVENTED: map_t remembers its ROM bank,
   so show()/load()/tile()/settile() and the streamer switch banks themselves, and MAP() lists
   the cells of the legend's spawn characters in m->spawns[] (as Elm-TS's map.spawns does). */
static const legend_t legend1[] = {
    {'.', sky, 0}, {'#', ground, 0}, {'=', plat, 0}, {'^', spikes, 0}, {'~', water, 0},
    {'o', gold, 0}, {'D', door_open, 0}, {'C', flag, 0},
    {'@', sky, 1}, {'w', sky, 1}, {'a', sky, 1}, {'A', sky, 1}, {'b', sky, 1}, {'B', sky, 1},
};
static const legend_t legend2[] = {
    {'.', sky, 0}, {'#', ground, 0}, {'=', plat, 0}, {'^', spikes, 0}, {'~', water, 0},
    {'o', gold, 0}, {'D', door, 0}, {'C', flag, 0},
    {'@', sky, 1}, {'w', sky, 1}, {'a', sky, 1}, {'A', sky, 1}, {'b', sky, 1}, {'B', sky, 1},
};

BANKREF(level1)
MAP(level1, legend1,
    "#..............................................................................................................................#",
    "#..............................................................................................................................#",
    "#..............................................................................................................................#",
    "#..............................................................................................................................#",
    "#..............................................................................................................................#",
    "#..................................................................................................o...........................#",
    "#...........................................................................................B..................................#",
    "#.................................................................................................##...........................#",
    "#.................................................................................................##...........................#",
    "#.....................................................................o...........................##...........................#",
    "#...........oo....................................................................................##...........................#",
    "#.........======................................####..............................................##..............====.........#",
    "#........................o..............oo......####..........a..............A....................##..........o................#",
    "#.@.................w........................w..####..............................................##.....w............w.....D..#",
    "#.............................^^^...............####................................C.......b.....##........................D..#",
    "##############################################################~~~~~~~~~~~~~~~~~~################################################",
    "################################################################################################################################"
);

BANKREF(level2)
MAP(level2, legend2,
    "#..............................................................................................................................#",
    "#..............................................................................................................................#",
    "#..............................................................................................................................#",
    "#..............................................................................................................................#",
    "#..............................................................................................................................#",
    "#..............................................................................................................................#",
    "#..............................................................................................................................#",
    "#..............................................................................................................................#",
    "#..............................................................................................................................#",
    "#.......................oo..............................................o...............................oo.....................#",
    "#.....................======...........................................###.....................................................#",
    "#.............................................##........................................................##.....................#",
    "#.................o.......................o...##........a...........A.......b.....B.....................##........o............#",
    "#.@............w......................w.......##..........................................w.............##....w.............D..#",
    "#.............................^^^^............##....C.........................................^^........##..................D..#",
    "########~~~~############################################~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~##########################################",
    "################################################################################################################################"
);

static map_t *const levels[2] = { &level1, &level2 };

/* ------------------------------------------------------------------ state */
enum { READY, LIVE, GONE };
enum { S_PLAY, S_DYING, S_GAMEOVER, S_WIN };

typedef struct { v2_t pos; uint8_t state; } spawn_t;
typedef struct { obj_t o; v2_t start, end; vel2_t step; } lift_t;
typedef struct { obj_t o; uint8_t active, flat, anim, home; int8_t dir; } walker_t;
typedef struct {
    obj_t o;
    uint8_t grounded, air, buf, run, flip;
    int8_t riding;                  /* lift index, or -1 */
    v2_t respawn;
} hero_t;

static const uint8_t SOLID[] = { ground };
static const uint8_t ONEWAY[] = { plat };

static map_t *cur;
static uint8_t level, scene, lives, coins, cut, dying;
static uint8_t shown_lives, shown_coins;
static pos_t camx;                  /* map x at the screen's left edge */
static hero_t hero;
static lift_t lifts[MAX_LIFTS];     static uint8_t nlifts;
static spawn_t spawns[MAX_SPAWNS];  static uint8_t nspawns;
static walker_t walkers[MAX_WALKERS];

/* ------------------------------------------------------------------ level setup */
static void start_level(uint8_t n) {
    uint8_t i, j;
    level = n; cur = levels[n];
    load(cur);                      /* back to its literal: coins and door as authored */
    coins = 0; camx = 0; cut = 1; scene = S_PLAY;
    shown_lives = shown_coins = 0xFF;
    nlifts = nspawns = 0;
    for (i = 0; i < MAX_WALKERS; i++) walkers[i].active = 0;

    for (i = 0; i < cur->nspawns; i++) {
        const spawn_rec_t *s = &cur->spawns[i];
        v2_t p; p.x = CELL_POS(s->x); p.y = CELL_POS(s->y);
        if (s->ch == '@') {
            hero.o.pos = p; hero.o.vel.x = hero.o.vel.y = 0;
            hero.o.w = 16; hero.o.h = 16; hero.o.hw = 12; hero.o.hh = 15; hero.o.hx = 2; hero.o.hy = 1;
            hero.grounded = hero.air = hero.buf = hero.run = hero.flip = 0;
            hero.riding = -1; hero.respawn = p;
        } else if (s->ch == 'w' && nspawns < MAX_SPAWNS) {
            spawns[nspawns].pos = p; spawns[nspawns].state = READY; nspawns++;
        } else if ((s->ch == 'a' || s->ch == 'b') && nlifts < MAX_LIFTS) {
            lift_t *l = &lifts[nlifts++];
            l->o.pos = l->start = l->end = p;
            l->o.w = l->o.hw = 24; l->o.h = l->o.hh = 8; l->o.hx = l->o.hy = 0;
            for (j = 0; j < cur->nspawns; j++)
                if (cur->spawns[j].ch == s->ch - ('a' - 'A')) {
                    l->end.x = CELL_POS(cur->spawns[j].x); l->end.y = CELL_POS(cur->spawns[j].y);
                }
            l->step.x = sign(l->end.x - l->start.x) * FX(0.5);
            l->step.y = sign(l->end.y - l->start.y) * FX(0.5);
        }
    }
}

static void new_game(void) { lives = 3; start_level(0); }

/* ------------------------------------------------------------------ lifts */
static void step_lifts(void) {
    uint8_t i;
    for (i = 0; i < nlifts; i++) {
        lift_t *l = &lifts[i];
        l->o.pos.x += l->step.x; l->o.pos.y += l->step.y;
        if (hero.riding == (int8_t)i) {   /* carry the rider through move(), so a lift can't push it into a wall */
            vel2_t v = hero.o.vel;
            hero.o.vel = l->step;
            move(&hero.o, cur, SOLID, 1, 0, 0);
            hero.o.vel = v;
        }
        if ((l->o.pos.x == l->end.x && l->o.pos.y == l->end.y) ||
            (l->o.pos.x == l->start.x && l->o.pos.y == l->start.y)) {
            l->step.x = -l->step.x; l->step.y = -l->step.y;
        }
    }
}

/* ------------------------------------------------------------------ walkers */
static void step_walkers(void) {
    uint8_t i, below;
    pos_t ax;
    for (i = 0; i < MAX_WALKERS; i++) {
        walker_t *w = &walkers[i];
        if (!w->active) continue;
        if (w->flat) {                /* squashed: shown 30 frames, then gone */
            if (w->flat == 1) w->active = 0; else w->flat--;
            continue;
        }
        if (w->o.pos.x + POS(16) < camx - POS(32) || w->o.pos.x > camx + POS(192)) {
            spawns[w->home].state = READY;   /* 4 tiles off either edge: removed, its cell re-arms */
            w->active = 0;
            continue;
        }
        w->o.vel.x = w->dir * FX(0.5); /* move() zeroes vel.x at a wall, so the heading lives in dir */
        ax = w->dir > 0 ? w->o.pos.x + POS(16) : w->o.pos.x - POS(1);
        if (move(&w->o, cur, SOLID, 1, 0, 0).hitx ||
            ((below = tile(cur, PX(ax) >> 3, (PX(w->o.pos.y) + 16) >> 3)) != ground && below != plat))
            w->dir = -w->dir;
        w->anim++;
    }
}

/* ------------------------------------------------------------------ hero */
static void die(void) {
    scene = S_DYING; dying = 90;
    hero.o.vel.x = 0; hero.o.vel.y = FX(-3); hero.riding = -1;
}

static void step_hero(void) {
    uint8_t i, n;
    uint16_t under;
    pos_t feet;
    cell_t cells[6];

    /* velocities first ... */
    if (held(J_LEFT) != held(J_RIGHT)) {
        int8_t dx = held(J_RIGHT) ? 1 : -1;
        hero.o.vel.x = clamp(hero.o.vel.x + dx * FX(0.125), FX(-1.5), FX(1.5));
        hero.flip = dx < 0;
    } else if (hero.o.vel.x > 0) hero.o.vel.x = max(hero.o.vel.x - FX(0.25), 0);
    else if (hero.o.vel.x < 0) hero.o.vel.x = min(hero.o.vel.x + FX(0.25), 0);
    if (pressed(J_A)) hero.buf = 5;
    if (hero.buf && hero.air <= 6) { hero.o.vel.y = FX(-4); hero.buf = 0; hero.air = 7; } /* replaces gravity */
    else hero.o.vel.y = min(hero.o.vel.y + FX(0.25), FX(4));
    if (released(J_A) && hero.o.vel.y < FX(-1)) hero.o.vel.y = FX(-1);
    if (hero.buf) hero.buf--;

    /* ... then position */
    feet = hero.o.pos.y + POS(16);
    hero.grounded = move(&hero.o, cur, SOLID, 1, ONEWAY, 1).ground;
    hero.riding = -1;
    if (hero.o.vel.y >= 0)
        for (i = 0; i < nlifts; i++) {   /* a lift is one-way from above, like '=' */
            const lift_t *l = &lifts[i];
            if (feet <= l->o.pos.y && hero.o.pos.y + POS(16) >= l->o.pos.y &&
                hero.o.pos.x + POS(14) > l->o.pos.x && hero.o.pos.x + POS(2) < l->o.pos.x + POS(24)) {
                hero.o.pos.y = l->o.pos.y - POS(16); hero.o.vel.y = 0;
                hero.grounded = 1; hero.riding = i;
            }
        }
    if (hero.grounded) hero.air = 0; else if (hero.air < 7) hero.air++;
    hero.run = (hero.grounded && hero.o.vel.x) ? hero.run + 1 : 0;

    /* what it touches */
    under = tiles_under(&hero.o, cur);
    if (under & (TBIT(spikes) | TBIT(water))) { die(); return; }
    n = cells_under(&hero.o, cur, gold, cells, 6);
    for (i = 0; i < n; i++) {
        settile(cur, cells[i].x, cells[i].y, sky); /* persists when the column scrolls away and back */
        coins++; play(coin);
        if (level == 1 && coins == COINS) {
            settile(cur, DOOR2_X, DOOR2_Y, door_open); settile(cur, DOOR2_X, DOOR2_Y + 1, door_open);
            play(open);
        }
    }
    n = cells_under(&hero.o, cur, flag, cells, 6);
    for (i = 0; i < n; i++) {
        settile(cur, cells[i].x, cells[i].y, flag_on);
        hero.respawn.x = CELL_POS(cells[i].x); hero.respawn.y = CELL_POS(cells[i].y) - POS(8);
    }
    for (i = 0; i < MAX_WALKERS; i++) {
        walker_t *w = &walkers[i];
        if (!w->active || w->flat || !overlaps(&hero.o, &w->o)) continue;
        if (hero.o.vel.y > 0 && hero.o.pos.y + POS(16) <= w->o.pos.y + POS(4)) {
            w->flat = 30; spawns[w->home].state = GONE;
            hero.o.vel.y = FX(-3); play(stomp);
        } else { die(); return; }
    }
    if (under & TBIT(door_open)) {
        if (level == 0) start_level(1);  /* level 2 needs no coins */
        else scene = S_WIN;
    }
}

static void step_death(void) {
    hero.o.pos.y += hero.o.vel.y;          /* the hop's first frame moves -3, later frames add gravity first */
    hero.o.vel.y = min(hero.o.vel.y + FX(0.25), FX(4));
    if (--dying) return;
    if (--lives == 0) { scene = S_GAMEOVER; return; }
    hero.o.pos = hero.respawn; hero.o.vel.x = hero.o.vel.y = 0;
    hero.air = hero.buf = hero.flip = 0;
    scene = S_PLAY;
    cut = 1;                               /* follow() may jump the camera a whole screen: a cut the runtime must redraw */
}

/* ------------------------------------------------------------------ camera and spawning */
static void follow(void) {                 /* dead zone: the hero's center stays between screen x 64 and 96 */
    pos_t c = hero.o.pos.x + POS(8) - camx;
    if (c > POS(96)) camx = clamp(hero.o.pos.x + POS(8) - POS(96), 0, CAM_MAX);
    else if (c < POS(64)) camx = clamp(hero.o.pos.x + POS(8) - POS(64), 0, CAM_MAX);
    camera(camx, 0);
    /* CANNOT: X7 — the runtime's streamer owns the VRAM budget. The honest escape hatch is GBDK's own:
       drop camera()/show(), keep the last streamed column, and in VBlank write each newly revealed
       column with set_bkg_submap(col & 31, 0, 1, 17, map_tiles, 128) after SWITCH_ROM(BANK(level1)),
       counting those 17 writes against the budget by hand. The checking stays with gbcli either way. */
}

static void step_spawns(void) {            /* a cell within 2 tiles of the screen, but not on it unless the camera cut */
    uint8_t i, k;
    for (i = 0; i < nspawns; i++) {
        pos_t x = spawns[i].pos.x;
        if (spawns[i].state != READY) continue;
        if (!(x > camx - POS(24) && x < camx + POS(176))) continue;
        if (!cut && x > camx - POS(16) && x < camx + POS(160)) continue;
        for (k = 0; k < MAX_WALKERS && walkers[k].active; k++) ;
        if (k == MAX_WALKERS) continue;    /* all walkers busy: try again next frame */
        walkers[k].active = 1; walkers[k].flat = 0; walkers[k].anim = 0; walkers[k].dir = -1; walkers[k].home = i;
        walkers[k].o.pos = spawns[i].pos; walkers[k].o.vel.x = walkers[k].o.vel.y = 0;
        walkers[k].o.w = walkers[k].o.hw = 16; walkers[k].o.h = walkers[k].o.hh = 16;
        walkers[k].o.hx = walkers[k].o.hy = 0;
        spawns[i].state = LIVE;
    }
    cut = 0;
}

/* ------------------------------------------------------------------ drawing */
static void draw_at(uint8_t name, uint8_t frame, v2_t p, uint8_t flip) {
    /* whole pixels on both sides, so sprites stay locked to the background; one row down for the HUD */
    sprite(name, frame, PX(p.x) - PX(camx), PX(p.y) + 8, flip, 0);
}

static void draw(void) {
    uint8_t i, f;
    char buf[12];
    if (lives != shown_lives || coins != shown_coins) {   /* the HUD shares the VRAM budget with streaming */
        shown_lives = lives; shown_coins = coins;
        sprintf(buf, "♥%u  ●%u/8", (unsigned)lives, (unsigned)coins); /* the runtime's text() decodes the font's UTF-8 glyphs */
        text(buf, 0, 0, LAYER_HUD);
    }
    for (i = 0; i < nlifts; i++) draw_at(lift, lift_plain, lifts[i].o.pos, 0);
    for (i = 0; i < MAX_WALKERS; i++) {
        const walker_t *w = &walkers[i];
        if (!w->active) continue;
        f = w->flat ? walker_squashed : ((w->anim >> 3) & 1) ? walker_walk2 : walker_walk1;
        draw_at(walker, f, w->o.pos, w->dir < 0);
    }
    if (scene == S_DYING) f = hero_dead;
    else if (!hero.grounded) f = hero.o.vel.y < 0 ? hero_jump : hero_fall;
    else if (!hero.o.vel.x) f = hero_idle;
    else f = (((hero.run - 1) >> 3) & 1) ? hero_run2 : hero_run1;
    draw_at(hero, f, hero.o.pos, hero.flip);
}

static void end_screen(const char *msg) {
    clear();
    center(msg, 8);
    do wait_vbl(); while (!pressed(J_START));
    new_game();
}

void main(void) {
    hud(HUD_TOP, 1);
    new_game();
    for (;;) {
        step_lifts();                      /* lifts first, carrying a rider ... */
        step_walkers();                    /* ... walkers (a stomp's 30 frames start counting next frame) ... */
        if (scene == S_PLAY) step_hero(); else step_death(); /* ... the hero against both ... */
        if (scene == S_GAMEOVER) end_screen("GAME OVER");
        else if (scene == S_WIN) end_screen("YOU WIN");
        else { follow(); step_spawns(); draw(); } /* ... then camera, spawning, sprites */
        wait_vbl();
    }
}
