// Game 9 — raster effects: wavy-water title and pseudo-3D road. C (GBDK-2020 style), revision 2.
//
// Shape: the frame loop builds a 144-entry SCX table (one value per screen line) and presents it;
// a STAT interrupt in HBlank plays the table out. A table presented in frame N is shown in frame N+1.
//
// CANNOT: Q3 (in C proper) — a C handler registered with add_LCD() starts only after GBDK's
// dispatcher (pushes af/hl/bc/de, walks the handler list, then the SDCC call: roughly 40-60
// M-cycles by my reading of GBDK's crt0, not measured). HBlank can be as short as 87 dots = 21 M
// (Pan Docs ▸ Rendering: 10 objects on a line), so a C write can land in the next line's mode 3
// and tear it. Escape hatch: the first three instructions live in the STAT vector itself and the
// rest is a __naked asm tail; both are below, with their cycle counts.
//
// Resolved spec gaps (same in all four files): see strain.md ▸ "Resolutions".

#include <gb/gb.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "gbhl.h"        // shared runtime: sprite(), text(), sin(), held(), pressed(), wait_vbl(), fx, pos_t
#include "title_pic.h"   // png2asset output: title_pic_tiles, title_pic_map (32x18), title_pic_TILE_COUNT
#include "race_bg.h"     // rows 0-1 blank (status bar), 2-5 mountains (wrap at 256), 6-17 straight road

SPRITE(car, 32, 16, idle);
SPRITE(rival_far, 8, 8, idle);
SPRITE(rival_mid, 16, 8, idle);
SPRITE(rival_near, 32, 16, idle);

#define LINES      144
#define WATER_TOP  96
#define SKY_TOP    16
#define ROAD_TOP   48
#define LAP        1000              // 300 + 200 + 150 + 250 + 100
#define LAPS       3
#define ACCEL      FX(0.05078125)    // 13/256: FX(0.05) would truncate to 12/256 and change Q5's time
#define COAST      FX(0.01953125)    // 5/256 for 0.02
#define VMAX       FX(4.0)
#define CAR_Y      128
#define CAR_LINE   136               // the line whose road edges decide "off the road"
#define ROAD_HALF  48                // half the road's width at CAR_LINE in race_bg (spec silent)
#define VIEW       300               // rivals farther ahead aren't drawn (spec silent)
#define TIME_MAX   35999u            // 9'59"98: minutes stay one digit (Q1)

typedef struct { uint16_t len; int8_t curve; } seg_t;
static const seg_t TRACK[] = { {300, 0}, {200, -2}, {150, 0}, {250, 3}, {100, 0} };
#define NSEG (sizeof TRACK / sizeof TRACK[0])

typedef struct { pos_t d; fx v; } rival_t;

static uint8_t scx[LINES];
static fx speed;
static pos_t dist, sky, car_x;     // dist: 0 <= dist < LAP; sky kept in 0..256
static uint8_t lap;
static uint16_t lap_frames, total;
static int8_t curve, road_curve;
static rival_t rivals[2];
static char buf[21];

// ---- raster player: owns the STAT vector ----------------------------------------------------
// Budget (Pan Docs ▸ Rendering, ▸ Interrupts): a line is 456 dots = 114 M; HBlank 87..204 dots.
// Dispatch is 5 M plus up to 5 M to finish the instruction in flight. SCX's fine bits are read at
// the start of mode 3 (Pan Docs ▸ Scrolling), so line L+1's value is written in line L's HBlank,
// from hNext, which was staged during line L-1.
static uint8_t page_a[256] __at(0xD000);   // page-aligned: line L's entry is at page*256 + L
static uint8_t page_b[256] __at(0xD100);   // (reserve $D000-$D1FF from the linker's WRAM pool)
volatile __sfr __at(0xF9) hNext;            // HRAM via ldh
volatile __sfr __at(0xFA) hFront;
volatile __sfr __at(0xFB) hBack;
volatile __sfr __at(0xFC) hReady;
static uint8_t raster_on;

void raster_stat_tail(void) __naked {
__asm
    push hl                 ; 4
    ldh a, (_LY_REG)        ; 3   in line L's HBlank: stage L+2
    add a, #2               ; 2
    ld l, a                 ; 1
    ldh a, (_hFront)        ; 3
    ld h, a                 ; 1
    ld a, (hl)              ; 2
    ldh (_hNext), a         ; 3
    pop hl                  ; 3
    pop af                  ; 3   pushed in the vector
    reti                    ; 4   => 52 M per line with dispatch; x144 = 7488 M = 43% of a frame
__endasm;
}

// The STAT vector's 8 bytes (up to the timer vector at $50) hold the write itself, so it lands
// <= 5 + 5 + 4 + 3 + 3 = 20 M = 80 dots after HBlank starts: inside even the 87-dot HBlank.
// A `jp` first (GBDK's ISR_VECTOR) would make it 24 M = 96 dots, past the end of a short HBlank.
// Needs a crt0 that leaves $48 to the program; don't also use add_LCD().
static const uint8_t __at(0x48) stat_vector[] = {
    0xF5,                                   // push af            4
    0xF0, 0xF9,                             // ldh a, (hNext)     3
    0xE0, 0x43,                             // ldh (rSCX), a      3
    0xC3, (uint8_t)(&raster_stat_tail),     // jp raster_stat_tail
          (uint8_t)((uint16_t)(&raster_stat_tail) >> 8),
};

// Runs in VBlank (add_VBL), before line 0: swap pages if a new one is ready, set line 0, stage line 1.
static void raster_vblank(void) {
    if (!raster_on) {
        STAT_REG = STATF_MODE00;            // HBlank source only. On DMG this write can raise a
        IF_REG &= ~LCD_IFLAG;               // spurious STAT IRQ (Pan Docs ▸ STAT): clear it, or it
        IE_REG |= LCD_IFLAG;                // would put line 1's value on line 0
        raster_on = 1;
    }
    if (hReady) { uint8_t f = hFront; hFront = hBack; hBack = f; hReady = 0; }
    {
        const uint8_t *p = (const uint8_t *)((uint16_t)hFront << 8);
        SCX_REG = p[0];
        hNext = p[1];
    }
}

static void raster_present(const uint8_t *t) {   // ~144 x 7 M with GBDK's memcpy
    hReady = 0;                                  // a VBlank mid-copy keeps showing the old page
    memcpy((uint8_t *)((uint16_t)hBack << 8), t, LINES);
    hReady = 1;
}

static void raster_init(void) {
    memset(page_a, 0, sizeof page_a);
    memset(page_b, 0, sizeof page_b);
    hFront = 0xD0; hBack = 0xD1; hReady = 0;
    add_VBL(raster_vblank);
}
// Contract: nothing may hold IME=0 during lines 0-143 (no other interrupt handler, no `di`
// sections in game code); the VBlank handler chain must return before line 0's HBlank (~1200 M).

// ---- the road --------------------------------------------------------------------------------
// The spec's offset(line). C division truncates toward zero, as common.md requires: curve -2 at
// line 120 gives -40 (an arithmetic >> 8 would give -41). |curve| <= 3 keeps 3 * 95² = 27075 in int16.
static int16_t offset(uint8_t line, int8_t c) {
    int16_t d = line - ROAD_TOP;
    return (int16_t)(c * (d * d)) / 256;
}

static int8_t curve_at(pos_t d) {
    uint16_t end = 0;
    uint8_t i;
    for (i = 0; i < NSEG; i++) {
        end += TRACK[i].len;
        if (d < POS(end)) return TRACK[i].curve;
    }
    return 0;
}

static void clock(char *out, const char *label, uint16_t f) {
    sprintf(out, "%s %u'%02u\"%02u", label, f / 3600, f / 60 % 60, f % 60 * 100 / 60);
}

static void load_bkg(const uint8_t *tiles, uint8_t count, const uint8_t *map) {
    DISPLAY_OFF;                            // the first frame after DISPLAY_ON isn't shown on DMG
    set_bkg_data(0, count, tiles);
    set_bkg_tiles(0, 0, 32, 18, map);
    DISPLAY_ON;
}

// ---- title -----------------------------------------------------------------------------------
static void title(void) {
    uint8_t l, t = 0;
    load_bkg(title_pic_tiles, title_pic_TILE_COUNT, title_pic_map);
    for (l = 0; l < WATER_TOP; l++) scx[l] = 0;
    do {
        for (l = WATER_TOP; l < LINES; l++)
            scx[l] = (uint8_t)((2 * sin(l + t, 32)) / 256);   // fx -> px, toward zero; wraps mod 256
        raster_present(scx);
        t++;                                                 // wraps; 32 divides 256
        wait_vbl();
    } while (!pressed(J_START));
}

// ---- race ------------------------------------------------------------------------------------
static void drive(void) {
    int16_t cx;
    // order: curve, throttle, off-road cap, steer + drift, advance
    curve = curve_at(dist);
    if (held(J_UP)) { speed += ACCEL; if (speed > VMAX) speed = VMAX; }
    else            { speed -= COAST; if (speed < 0) speed = 0; }
    cx = POS_INT(car_x) + 16;
    if (abs(cx - (80 - offset(CAR_LINE, curve))) > ROAD_HALF && speed > FX(1.0)) speed = FX(1.0);
    car_x += (held(J_RIGHT) ? POS(1) : 0) - (held(J_LEFT) ? POS(1) : 0);
    car_x -= (int16_t)curve * speed / 8;                     // fx and pos_t share 8 fraction bits
    if (car_x < 0) car_x = 0;
    if (car_x > POS(128)) car_x = POS(128);
    dist += speed;
    if (lap_frames < TIME_MAX) lap_frames++;
    if (total < TIME_MAX) total++;
    if (dist >= POS(LAP)) { dist -= POS(LAP); lap++; lap_frames = 0; }
    sky += (int16_t)curve * speed / 32;                      // 1/4 of the drift
    if (sky < 0) sky += POS(256);
    if (sky >= POS(256)) sky -= POS(256);
}

static void move_and_draw_rivals(void) {
    uint8_t i;
    for (i = 0; i < 2; i++) {
        rival_t *r = &rivals[i];
        pos_t a;
        int16_t ahead, cx;
        uint8_t yb;
        r->d += r->v;
        if (r->d >= POS(LAP)) r->d -= POS(LAP);
        a = r->d - dist;
        if (a < 0) a += POS(LAP);
        ahead = POS_INT(a);
        if (ahead >= VIEW) continue;
        yb = 48 + 1920 / (ahead + 20);                       // bottom edge; 144 at 0 ahead
        cx = 80 - offset(yb - 1, curve);                     // road center on the rival's line
        if (ahead < 20)       sprite(rival_near, 0, POS(cx - 16), POS(yb - 16), false, 0);
        else if (ahead <= 60) sprite(rival_mid, 0, POS(cx - 8), POS(yb - 8), false, 0);
        else                  sprite(rival_far, 0, POS(cx - 4), POS(yb - 8), false, 0);
    }
}

static void build_table(void) {
    uint8_t l, s = (uint8_t)POS_INT(sky);
    for (l = SKY_TOP; l < ROAD_TOP; l++) scx[l] = s;
    if (curve != road_curve) {      // road lines depend only on curve; 96 SDCC multiplies are ~14k M
        for (l = ROAD_TOP; l < LINES; l++) scx[l] = (uint8_t)offset(l, curve);
        road_curve = curve;
    }
}

static void race(void) {
    uint8_t l;
    speed = 0; dist = 0; sky = 0; lap = 0; lap_frames = 0; total = 0;
    car_x = POS(64); road_curve = 99;
    rivals[0].d = POS(30); rivals[0].v = FX(2.5);
    rivals[1].d = POS(70); rivals[1].v = FX(3.0);
    load_bkg(race_bg_tiles, race_bg_TILE_COUNT, race_bg_map);
    for (l = 0; l < SKY_TOP; l++) scx[l] = 0;                // status bar never scrolls (Q1)
    while (lap < LAPS) {
        drive();
        move_and_draw_rivals();
        build_table();
        raster_present(scx);
        sprite(car, 0, car_x, POS(CAR_Y), false, 0);
        clock(buf, "LAP", lap_frames);    text(buf, 0, 0);
        sprintf(buf, "SPEED %03u", (uint16_t)FX_INT(speed * 25));  text(buf, 0, 1);
        wait_vbl();
    }
    text("FINISH      ", 0, 0);           // status bar rows: the road rows below are scrolled per line
    clock(buf, "TIME", total);  text(buf, 0, 1);
    do {
        move_and_draw_rivals();
        sprite(car, 0, car_x, POS(CAR_Y), false, 0);
        wait_vbl();
    } while (!pressed(J_START));
}

void main(void) {
    SPRITES_8x16;
    SHOW_BKG;
    SHOW_SPRITES;
    raster_init();
    DISPLAY_ON;
    for (;;) {
        title();
        race();
    }
}
