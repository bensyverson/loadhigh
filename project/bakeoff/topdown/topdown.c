// Game 4 — top-down adventure room, in C (GBDK-2020 style).
#include <stdbool.h>
#include <stdint.h>
#include "gbhl.h"

SPRITE(hero, 16, 16, down1, down2, up1, up2, side1, side2);
SPRITE(oldman, 16, 16, down, up, side);
TILES(wall, floor, door_locked, door_open, sign, grass);
SFX(item);
SFX(unlock);
// INVENTED: PALETTE(name) declares a named palette; tile_palette(tile, pal) binds a GBC background
// palette to a tile kind (DMG ignores it and keeps the default grays).
PALETTE(blue);
PALETTE(red);
PALETTE(green);
PALETTE(brown);

MAP(room1,
    "#########DD#########",
    "#..................#",
    "#..,,..............#",
    "#..,,..........,,..#",
    "#..............,,..#",
    "#..................#",
    "#....M.............#",
    "#..................#",
    "#..................#",
    "#..........,,......#",
    "#..........,,......#",
    "#.........@........#",
    "#..................#",
    "#..,,..............#",
    "#..,,..............#",
    "####################");

MAP(room2,
    "####################",
    "#..................#",
    "#..................#",
    "#.........S........#",
    "#..................#",
    "#..,,..........,,..#",
    "#..,,..........,,..#",
    "#..................#",
    "#..................#",
    "#..................#",
    "#..................#",
    "#..................#",
    "#..................#",
    "#........@.........#",
    "#..................#",
    "#########..#########");

// INVENTED: legend_t / LEGEND, map_t, v2 {x, y}, actor_t {x, y, vx, vy, w, h}, hit_t {hitx, hity, ground}, GBC,
// map_spawn(map, ch) -> the pixel position of a spawn character, and these C spellings of the
// runtime's named args: move(o, map, solid, n), fade(FADE_IN|FADE_OUT, frames, WHITE),
// dialog(pages, npages, choices, nchoices). The primer names the functions, not their C types.
static const legend_t LEGEND[] = {
    {'#', wall}, {'.', floor}, {',', grass}, {'D', door_locked}, {'S', sign},
    {'@', floor}, {'M', floor},  // spawn characters: the hero / the Old Man start here
};

typedef enum { UP, DOWN, LEFT, RIGHT } dir_t;
static const int8_t DX[4] = {0, 0, -1, 1};
static const int8_t DY[4] = {-1, 1, 0, 0};
static const uint8_t PAD[4] = {J_UP, J_DOWN, J_LEFT, J_RIGHT};

static const uint8_t HERO_SOLID[] = {wall, door_locked, sign};
static const uint8_t MAN_SOLID[] = {wall, door_locked, door_open, sign};

// Positions are fx (signed 8.8, max 127.996) as the runtime defines them, but x reaches 144:
// see strain.md. A GBDK author would use an unsigned 8.8 here.
static struct { actor_t a; dir_t facing, last; uint8_t walk; } player;
static struct { actor_t a; dir_t dir; uint8_t wait, steps; } man;

static uint8_t room;            // 1 or 2
static const map_t *cur;
static bool has_key, door_opened;

#define SAY(s) do { static const char *const p_[] = {s}; dialog(p_, 1, NULL, 0); } while (0)

static bool touching(fx ax, fx ay, const actor_t *b) {
    return abs(ax - b->x) < FX(16) && abs(ay - b->y) < FX(16);
}

static void set_vel(actor_t *a, dir_t d, fx speed) {
    a->vx = DX[d] * speed;
    a->vy = DY[d] * speed;
}

static void open_door(void) {
    settile(room1, 9, 0, door_open);
    settile(room1, 10, 0, door_open);
}

static void draw(void) {
    bool gbc = target() == GBC;
    // hero frames in declaration order: down1 down2 up1 up2 side1 side2
    uint8_t base = player.facing == DOWN ? 0 : player.facing == UP ? 2 : 4;
    sprite(hero, base + ((player.walk >> 3) & 1), FX_INT(player.a.x), FX_INT(player.a.y),
           player.facing == LEFT, gbc ? blue : 0);
    if (room == 1) {
        // oldman frames: down up side
        uint8_t f = man.dir == DOWN ? 0 : man.dir == UP ? 1 : 2;
        sprite(oldman, f, FX_INT(man.a.x), FX_INT(man.a.y), man.dir == LEFT, gbc ? red : 0);
    }
}

static void place(actor_t *a, v2 p) {
    a->x = p.x;
    a->y = p.y;
    a->vx = a->vy = 0;
}

static void enter_room(uint8_t r, bool fade_in) {
    room = r;
    player.walk = 0;
    if (r == 1) {
        cur = room1;
        load(room1);
        if (door_opened) open_door();
        if (fade_in) {
            place(&player.a, (v2){FX(72), FX(8)});  // just below the door
        } else {
            place(&player.a, map_spawn(room1, '@'));
        }
        player.facing = player.last = DOWN;          // away from the door
        place(&man.a, map_spawn(room1, 'M'));
        man.dir = DOWN;
        man.steps = 0;
        man.wait = rand(90, 120);
    } else {
        cur = room2;
        load(room2);
        place(&player.a, map_spawn(room2, '@'));     // just inside the bottom doorway
        player.facing = player.last = UP;
    }
    draw();
    if (fade_in) fade(FADE_IN, 16, WHITE);
}

static void leave(uint8_t to) {
    fade(FADE_OUT, 16, WHITE);                       // blocks: nothing else runs meanwhile
    enter_room(to, true);
}

static void talk(void) {
    static const char *const OFFER[] = {"It's dangerous to go alone.", "Want my key?"};
    static const char *const YES_NO[] = {"YES", "NO"};
    dir_t f = player.facing;
    if (room == 1 && touching(player.a.x + DX[f] * FX(4), player.a.y + DY[f] * FX(4), &man.a)) {
        if (has_key) {
            SAY("Good luck.");
        } else if (dialog(OFFER, 2, YES_NO, 2) == 0) {  // blocks, so everything stays frozen
            has_key = true;
            play(item);
            SAY("Take this KEY.");
        } else {
            SAY("Suit yourself.");
        }
    } else if (room == 2) {
        uint8_t tx = FX_INT(player.a.x + FX(8) + DX[f] * FX(12)) / 8;
        uint8_t ty = FX_INT(player.a.y + FX(8) + DY[f] * FX(12)) / 8;
        if (tile(room2, tx, ty) == sign) SAY("THE END?");
    }
}

static void walk_player(void) {
    for (uint8_t d = 0; d < 4; d++)
        if (pressed(PAD[d])) player.last = d;
    if (!held(PAD[player.last]))
        for (uint8_t d = 0; d < 4; d++)
            if (held(PAD[d])) { player.last = d; break; }
    if (!held(PAD[player.last])) {
        player.walk = 0;
        return;
    }
    player.facing = player.last;
    set_vel(&player.a, player.facing, FX(1));
    if (room == 1 && touching(player.a.x + player.a.vx, player.a.y + player.a.vy, &man.a))
        player.a.vx = player.a.vy = 0;
    hit_t hit = move(&player.a, cur, HERO_SOLID, sizeof HERO_SOLID);
    player.walk++;

    if (room == 1) {
        if (hit.hity && player.facing == UP && has_key &&
            tile(room1, FX_INT(player.a.x + FX(8)) / 8, 0) == door_locked) {
            open_door();
            door_opened = true;
            play(unlock);
        }
        if (player.a.y < FX(8)) leave(2);            // stepped into the open doorway
    } else if (player.a.y > FX(104)) {
        leave(1);                                    // stepped down into the doorway
    }
}

static void wander(void) {
    if (man.steps == 0) {
        if (man.wait) { man.wait--; return; }
        man.dir = rand(0, 3);
        set_vel(&man.a, man.dir, FX(0.5));
        man.steps = 32;                              // 16 px at 0.5 px/f
        man.wait = rand(90, 120);                    // the next pause
    }
    if (touching(man.a.x + man.a.vx, man.a.y + man.a.vy, &player.a)) { man.steps = 0; return; }
    hit_t hit = move(&man.a, room1, MAN_SOLID, sizeof MAN_SOLID);
    man.steps = (hit.hitx || hit.hity) ? 0 : man.steps - 1;
}

void main(void) {
    player.a.w = player.a.h = 16;
    man.a.w = man.a.h = 16;
    tile_palette(floor, green);
    tile_palette(grass, green);
    tile_palette(wall, brown);
    tile_palette(door_locked, brown);
    tile_palette(door_open, brown);
    tile_palette(sign, brown);
    enter_room(1, false);
    while (1) {
        if (pressed(J_A)) talk();
        walk_player();
        if (room == 1) wander();
        draw();
        wait_vbl();
    }
}
