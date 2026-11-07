// RPG slice — overworld, menus, battle, data tables, saving. GBDK-2020 style.
#include <gb/gb.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include "gbhl.h"

SPRITE(hero, 16, 16, down1, down2, up1, up2, side1, side2);
SPRITE(slime, 48, 48, idle);
SPRITE(bat, 48, 48, idle);
SPRITE(golem, 48, 48, idle);
TILES(wall, water, floor, grass, inn, save_crystal, town_floor);

// ------------------------------------------------------------------ data

enum { ST_HP, ST_MP, ST_ATK, ST_DEF, ST_SPD, ST_N };
enum { HERO, MAGE, PARTY_N };
typedef struct { const char *name; uint8_t base[ST_N], grow[ST_N]; } member_def_t;
static const member_def_t PARTY[PARTY_N] = {
    //               HP  MP ATK DEF SPD    growth HP MP ATK DEF SPD
    [HERO] = {"HERO", {30,  0,  8,  5,  6}, {6, 0, 2, 2, 1}},
    [MAGE] = {"MAGE", {20, 12,  4,  3,  8}, {3, 3, 1, 1, 2}},
};

enum { SLIME, BAT, GOLEM, ENEMY_N };
// INVENTED: sprite_t — the primer's SPRITE() macro doesn't name the type of what it declares.
typedef struct { const char *name; const sprite_t *art; uint8_t hp, atk, def, spd, xp, g; } enemy_def_t;
static const enemy_def_t ENEMY[ENEMY_N] = {
    //                         HP ATK DEF SPD  XP   G
    [SLIME] = {"SLIME", &slime, 12,  5,  2,  3,  3,  2},
    [BAT]   = {"BAT",   &bat,    9,  6,  1,  9,  4,  3},
    [GOLEM] = {"GOLEM", &golem, 30,  9,  7,  2, 12, 10},
};

// Each enemy's kind: rnd(1, 100) walks the running total.
static const struct { uint8_t kind, pct; } ENCOUNTER[] = {{SLIME, 50}, {BAT, 35}, {GOLEM, 15}};

enum { FIRE, HEAL, SPELL_N };
static const struct { const char *name; uint8_t mp, power, spread; } SPELL[SPELL_N] = {
    [FIRE] = {"FIRE", 4, 10, 4},   // power + rnd(0, spread) to every living enemy, ignores DEF
    [HEAL] = {"HEAL", 3, 20, 0},   // restores power HP to one ally, up to max
};

static const uint8_t XP_NEED[] = {0, 0, 10, 30, 60, 100};  // total XP to reach level n
static const char *const SUFFIX[] = {"", " A", " B", " C"};
static const char *const COMMANDS[] = {"FIGHT", "MAGIC", "ITEM", "RUN"};
enum { FIGHT, MAGIC, ITEM, RUN };

#define MAX_LEVEL 5
#define ENCOUNTER_ODDS 12
#define RUN_ODDS 2
#define POTION_HP 30
#define INN_COST 10
#define HOLD 40
#define CELL 16
#define MAP_PX (40 * CELL)
#define START_X 4
#define START_Y 3
#define NONE 0xFF
#define MSG_ROW 11
#define MSG_ROWS 3

MAP(world,
    "{#*40}",
    "#{,*8}#{.*14}{:*15}#",
    "#,I,,,,S,#{.*14}{:*15}#",
    "#{,*8}#{.*6}{~*6}{.*2}{:*15}#",
    "#{,*8}#{.*5}{~*8}.{:*15}#",
    "#{,*8}{.*6}{~*8}{:*16}#",
    "#{,*8}#{.*5}{~*6}{.*3}{:*15}#",
    "{#*4},,{#*4}{.*29}#",
    "#{.*38}#",
    "#{.*4}{:*10}{.*4}{#*6}{.*4}{:*9}.#",
    "#{.*4}{:*10}{.*4}#{.*4}#{.*4}{:*9}.#",
    "#{.*4}{:*10}{.*4}#.{,*2}.#{.*4}{:*9}.#",
    "#{.*4}{:*10}{.*4}#.SI.#{.*4}{:*9}.#",
    "#{.*4}{:*10}{.*4}#{.*4}#{.*4}{:*9}.#",
    "#{.*4}{:*10}{.*4}{#*2}..{#*2}{.*4}{:*9}.#",
    "#{.*38}#",
    "#{:*12}{.*2}{~*10}{.*2}{:*12}#",
    "#{:*12}{.*2}{~*10}{.*2}{:*12}#",
    "#{:*12}.{~*12}.{:*12}#",
    "#{:*12}.{~*12}.{:*12}#",
    "#{:*12}{.*2}{~*10}{.*2}{:*12}#",
    "#{.*38}#",
    "#{:*6}{#*8}{.*10}{#*8}{:*6}#",
    "#{:*6}#{:*6}#{.*10}#{:*6}#{:*6}#",
    "#{:*6}#{:*6}#{.*10}#{:*6}#{:*6}#",
    "#{:*6}#{:*6}{.*12}{:*6}#{:*6}#",
    "#{:*6}#{:*6}#{.*10}#{:*6}#{:*6}#",
    "#{:*6}{#*3}..{#*3}{.*10}{#*3}..{#*3}{:*6}#",
    "#{.*38}#",
    "#{:*38}#",
    "#{:*38}#",
    "#{:*10}{~*4}{:*10}{~*4}{:*10}#",
    "#{:*10}{~*4}{:*10}{~*4}{:*10}#",
    "#{:*38}#",
    "#{:*38}#",
    "#{.*38}#",
    "#{.*16}{#*6}{.*16}#",
    "#{.*16}#,,,,#{.*16}#",
    "#{.*16}#,SI,{.*17}#",
    "{#*40}");
// INVENTED: map_legend_t and MAP_CELL — the primer names "a legend table" but not its type,
// and gives no C spelling for common.md's `cell 16`.
static const map_legend_t world_legend[] = {
    {'#', wall}, {'~', water}, {'.', floor}, {':', grass},
    {'I', inn}, {'S', save_crystal}, {',', town_floor}, {0, 0}};
MAP_CELL(world, world_legend, 16);

// ------------------------------------------------------------------ state

typedef struct { uint8_t lvl; uint16_t xp; uint8_t hp, mp; } member_t;
SAVED(uint8_t, hx, START_X);
SAVED(uint8_t, hy, START_Y);
SAVED(member_t, party[PARTY_N], {0});   // filled by new_game() or restore()
SAVED(uint16_t, gold, 20);
SAVED(uint8_t, potions, 3);

// Battle. Combatant ids: 0 HERO, 1 MAGE, 2..4 enemy slots 0..2.
static uint8_t nfoes, fk[3], fhp[3];
static char fname[3][9];                 // "SLIME A"
static struct { uint8_t act, spell, tgt; } plan[PARTY_N];
static uint8_t acted[5];
static uint8_t turn = NONE;              // member choosing (● marker)
static uint8_t menu_cmd = NONE, menu_spell = NONE, menu_foe = NONE, menu_ally = NONE;  // cursors, NONE = hidden
static char msg[48];

// ------------------------------------------------------------------ formulas

static uint8_t stat(uint8_t i, uint8_t s) {
    return PARTY[i].base[s] + PARTY[i].grow[s] * (party[i].lvl - 1);
}
static uint8_t atk(uint8_t c) { return c < 2 ? stat(c, ST_ATK) : ENEMY[fk[c - 2]].atk; }
static uint8_t dfn(uint8_t c) { return c < 2 ? stat(c, ST_DEF) : ENEMY[fk[c - 2]].def; }
static uint8_t spd(uint8_t c) { return c < 2 ? stat(c, ST_SPD) : ENEMY[fk[c - 2]].spd; }
static uint8_t alive(uint8_t c) { return c < 2 ? party[c].hp > 0 : (c - 2 < nfoes && fhp[c - 2] > 0); }
static const char *name(uint8_t c) { return c < 2 ? PARTY[c].name : fname[c - 2]; }
static uint8_t party_alive(void) { return alive(HERO) || alive(MAGE); }
static uint8_t foes_alive(void) { return alive(2) || alive(3) || alive(4); }

// SPD order, highest first; ties to the party, then table order — which is id order.
static uint8_t key(uint8_t c) { return spd(c) * 8 + 7 - c; }
static uint8_t next_actor(void) {
    uint8_t best = NONE;
    for (uint8_t c = 0; c < 5; c++)
        if (alive(c) && !acted[c] && (best == NONE || key(c) > key(best))) best = c;
    return best;
}

// First living combatant in base..base+n-1 at or after slot `from`, stepping by `stride` (1 or n-1).
static uint8_t seek(uint8_t base, uint8_t n, uint8_t from, uint8_t stride) {
    uint8_t j = from;
    for (uint8_t k = 0; k < n; k++) {
        if (alive(base + j)) return base + j;
        j = (j + stride) % n;
    }
    return NONE;
}

static uint8_t roll_kind(uint8_t r) {
    uint8_t total = 0;
    for (uint8_t i = 0; i < sizeof ENCOUNTER / sizeof ENCOUNTER[0]; i++) {
        total += ENCOUNTER[i].pct;
        if (r <= total) return ENCOUNTER[i].kind;
    }
    return GOLEM;
}

// "07" — GBDK's sprintf has no field widths.
static char *two(char *p, uint8_t n) { p[0] = '0' + n / 10; p[1] = '0' + n % 10; p[2] = 0; return p; }

// ------------------------------------------------------------------ title

static void new_game(void) {
    hx = START_X; hy = START_Y; gold = 20; potions = 3;
    for (uint8_t i = 0; i < PARTY_N; i++) {
        party[i].lvl = 1; party[i].xp = 0;
        party[i].hp = stat(i, ST_HP); party[i].mp = stat(i, ST_MP);
    }
}

static void title(void) {
    clear();
    uint8_t has_save = restore(0);   // loads the saved vars only when the checksum holds
    uint8_t n = has_save ? 2 : 1, c = 0;
    center("RPG SLICE", 4);
    text("NEW GAME", 6, 10);
    if (has_save) text("CONTINUE", 6, 12);
    for (;;) {
        text(c == 0 ? "▶" : " ", 4, 10);
        text(c == 1 ? "▶" : " ", 4, 12);
        wait_vbl();
        if (pressed(J_UP) || pressed(J_DOWN)) c = (c + 1) % n;
        if (pressed(J_A)) break;
    }
    if (c == 0) new_game();
}

// ------------------------------------------------------------------ battle screen

static void draw_battle(void) {
    char line[24], a[3], b[3], c[3], d[3];
    for (uint8_t f = 0; f < 3; f++) {
        // INVENTED: blit(art, col, row) / erase(col, row, w, h) — 48x48 art as background tiles
        if (alive(2 + f)) blit(ENEMY[fk[f]].art, 1 + 6 * f, 1); else erase(1 + 6 * f, 1, 6, 6);
        text(menu_foe == 2 + f ? "▼" : " ", 3 + 6 * f, 0);
    }
    erase(0, 7, 20, 4);
    if (menu_cmd != NONE) {
        for (uint8_t i = 0; i < 4; i++) text(COMMANDS[i], 1, 7 + i);
        text("▶", 0, 7 + menu_cmd);
    }
    if (menu_spell != NONE) {
        for (uint8_t s = 0; s < SPELL_N; s++) {
            sprintf(line, "%s %uMP", SPELL[s].name, SPELL[s].mp);
            text(line, 10, 7 + s);
        }
        text("▶", 9, 7 + menu_spell);
    }
    text("     HP    MP", 1, 14);
    for (uint8_t i = 0; i < PARTY_N; i++) {
        const char *mark = menu_ally == i ? "▶" : turn == i ? "●" : " ";
        sprintf(line, "%s%s %s/%s %s/%s", mark, PARTY[i].name, two(a, party[i].hp), two(b, stat(i, ST_HP)),
                two(c, party[i].mp), two(d, stat(i, ST_MP)));
        text(line, 0, 15 + i);
    }
}

static void frame(void) { draw_battle(); wait_vbl(); }

static void say(const char *s) {
    textbox(s, MSG_ROW, MSG_ROWS);       // INVENTED: textbox(s, row, rows) — word-wraps, blanks the rest
    for (uint8_t t = 0; t < HOLD; t++) {
        frame();
        if (pressed(J_A)) break;
    }
    textbox("", MSG_ROW, MSG_ROWS);
}

// ------------------------------------------------------------------ battle: choosing

// A cursor over the living combatants base..base+n-1; returns the id, or NONE on B.
static uint8_t pick_target(uint8_t *cursor, uint8_t base, uint8_t n, uint8_t fwd, uint8_t back) {
    *cursor = seek(base, n, 0, 1);
    for (;;) {
        frame();
        if (pressed(J_A)) { uint8_t t = *cursor; *cursor = NONE; return t; }
        if (pressed(J_B)) { *cursor = NONE; return NONE; }
        if (pressed(fwd)) *cursor = seek(base, n, (*cursor - base + 1) % n, 1);
        if (pressed(back)) *cursor = seek(base, n, (*cursor - base + n - 1) % n, n - 1);
    }
}

// One member's choice. Returns 0 when B backs out of the command menu.
static uint8_t choose(uint8_t m, uint8_t start) {
    turn = m;
    menu_cmd = start;
    for (;;) {
        frame();
        if (pressed(J_DOWN)) menu_cmd = (menu_cmd + 1) % 4;
        if (pressed(J_UP)) menu_cmd = (menu_cmd + 3) % 4;
        if (pressed(J_B)) { menu_cmd = NONE; return 0; }
        if (!pressed(J_A)) continue;
        uint8_t t;
        switch (menu_cmd) {
        case FIGHT:
            t = pick_target(&menu_foe, 2, nfoes, J_RIGHT, J_LEFT);
            if (t == NONE) break;
            plan[m].act = FIGHT; plan[m].tgt = t;
            goto chosen;
        case MAGIC:
            if (m != MAGE) break;
            menu_spell = 0;
            for (;;) {
                frame();
                if (pressed(J_UP) || pressed(J_DOWN)) menu_spell ^= 1;
                if (pressed(J_B)) break;
                if (!pressed(J_A)) continue;
                if (party[m].mp < SPELL[menu_spell].mp) { say("Not enough MP."); continue; }
                plan[m].act = MAGIC; plan[m].spell = menu_spell;
                if (menu_spell == FIRE) goto chosen;
                t = pick_target(&menu_ally, 0, PARTY_N, J_DOWN, J_UP);
                if (t != NONE) { plan[m].tgt = t; goto chosen; }
            }
            menu_spell = NONE;
            break;
        case ITEM:
            if (potions == 0) break;
            t = pick_target(&menu_ally, 0, PARTY_N, J_DOWN, J_UP);
            if (t == NONE) break;
            plan[m].act = ITEM; plan[m].tgt = t;
            goto chosen;
        case RUN:
            plan[m].act = RUN;
            goto chosen;
        }
    }
chosen:
    menu_cmd = menu_spell = NONE;
    return 1;
}

static void choose_round(void) {
    uint8_t m = seek(0, PARTY_N, 0, 1), start = 0;
    while (m != NONE) {
        if (choose(m, start)) {
            m = (m == HERO && alive(MAGE)) ? MAGE : NONE;
            start = 0;
        } else if (m == MAGE && alive(HERO)) {
            m = HERO;                         // B on MAGE's menu reopens HERO's
            start = plan[HERO].act;
        }
    }
    turn = NONE;
}

// ------------------------------------------------------------------ battle: acting

static void hurt(uint8_t t, int16_t d) {
    uint8_t *hp = t < 2 ? &party[t].hp : &fhp[t - 2];
    *hp = d >= *hp ? 0 : *hp - d;
}

static void strike(uint8_t a, uint8_t t) {      // FIGHT, for either side
    int16_t d = (int16_t)atk(a) * 2 - dfn(t) + rnd(0, atk(a) / 4);
    if (d < 1) d = 1;
    hurt(t, d);
    sprintf(msg, "%s attacks! %s takes %d damage.", name(a), name(t), d);
    say(msg);
    if (!alive(t)) {
        sprintf(msg, t < 2 ? "%s is down!" : "%s is defeated!", name(t));
        say(msg);
    }
}

static void mend(uint8_t a, uint8_t t, uint8_t amount, const char *verb) {
    uint8_t room = stat(t, ST_HP) - party[t].hp, n = amount < room ? amount : room;
    party[t].hp += n;
    sprintf(msg, "%s %s! %s recovers %u HP.", name(a), verb, name(t), n);
    say(msg);
}

// Returns 1 if the party ran away.
static uint8_t party_turn(uint8_t c) {
    uint8_t t = plan[c].tgt;
    switch (plan[c].act) {
    case FIGHT:
        if (!alive(t)) t = seek(2, nfoes, (t - 2 + 1) % nfoes, 1);   // next living enemy
        strike(c, t);
        break;
    case MAGIC:
        if (plan[c].spell == FIRE) {
            party[c].mp -= SPELL[FIRE].mp;
            sprintf(msg, "%s casts FIRE!", name(c));
            say(msg);
            for (uint8_t f = 0; f < nfoes; f++) {
                if (fhp[f] == 0) continue;
                uint8_t d = SPELL[FIRE].power + rnd(0, SPELL[FIRE].spread);
                hurt(2 + f, d);
                sprintf(msg, "%s takes %u damage.", name(2 + f), d);
                say(msg);
                if (fhp[f] == 0) { sprintf(msg, "%s is defeated!", name(2 + f)); say(msg); }
            }
        } else if (!alive(t)) {
            say("Nothing happens.");
        } else {
            party[c].mp -= SPELL[HEAL].mp;
            mend(c, t, SPELL[HEAL].power, "casts HEAL");
        }
        break;
    case ITEM:
        if (potions == 0) say("No potions left!");
        else if (!alive(t)) say("Nothing happens.");
        else { potions--; mend(c, t, POTION_HP, "uses a POTION"); }
        break;
    case RUN:
        if (rnd(1, RUN_ODDS) == 1) { say("Got away safely!"); return 1; }
        say("Couldn't escape!");
        break;
    }
    return 0;
}

static void foe_turn(uint8_t c) {               // always FIGHT a random living member
    uint8_t n = alive(HERO) + alive(MAGE);
    uint8_t r = rnd(0, n - 1);
    strike(c, r == 1 ? MAGE : seek(0, PARTY_N, 0, 1));   // r is 1 only when both live
}

static void victory(void) {
    uint16_t gx = 0, gg = 0;
    for (uint8_t f = 0; f < nfoes; f++) { gx += ENEMY[fk[f]].xp; gg += ENEMY[fk[f]].g; }
    gold += gg;
    for (uint8_t i = 0; i < PARTY_N; i++) if (party[i].hp) party[i].xp += gx;
    sprintf(msg, "Won! %u XP, %uG.", gx, gg);
    say(msg);
    for (uint8_t i = 0; i < PARTY_N; i++) {
        member_t *p = &party[i];
        while (p->hp && p->lvl < MAX_LEVEL && p->xp >= XP_NEED[p->lvl + 1]) {
            p->lvl++;
            p->hp += PARTY[i].grow[ST_HP];
            p->mp += PARTY[i].grow[ST_MP];
            sprintf(msg, "%s is now level %u!", PARTY[i].name, p->lvl);
            say(msg);
        }
    }
}

typedef enum { WON, FLED, LOST } outcome_t;

static outcome_t battle(void) {
    flash(3, 4);
    clear();
    nfoes = rnd(1, 3);
    for (uint8_t f = 0; f < nfoes; f++) {
        fk[f] = roll_kind(rnd(1, 100));
        fhp[f] = ENEMY[fk[f]].hp;
    }
    for (uint8_t f = 0; f < nfoes; f++) {       // "SLIME A", "SLIME B"; a lone kind has no letter
        uint8_t same = 0, before = 0;
        for (uint8_t g = 0; g < nfoes; g++)
            if (fk[g] == fk[f]) { same++; if (g < f) before++; }
        sprintf(fname[f], "%s%s", ENEMY[fk[f]].name, SUFFIX[same > 1 ? before + 1 : 0]);
    }
    for (;;) {
        choose_round();
        memset(acted, 0, sizeof acted);
        for (uint8_t c = next_actor(); c != NONE; c = next_actor()) {
            acted[c] = 1;
            if (c < 2) { if (party_turn(c)) return FLED; }
            else foe_turn(c);
            if (!foes_alive()) { victory(); return WON; }
            if (!party_alive()) { say("The party fell..."); return LOST; }
        }
    }
}

// ------------------------------------------------------------------ overworld

// INVENTED: dialog(pages, choices) with NULL-terminated string arrays — C has no list literals.
static const char *const INN_Q[] = {"Rest for 10G?", NULL};
static const char *const NO_GOLD[] = {"Not enough gold.", NULL};
static const char *const SAVE_Q[] = {"Save?", NULL};
static const char *const YES_NO[] = {"YES", "NO", NULL};

static void status_menu(void) {
    char a[3], b[3];
    window(9);
    clear_win();                          // INVENTED: clear_win() — clear() for the window layer
    for (uint8_t i = 0; i < PARTY_N; i++) {
        sprintf(msg, "%s L%u", PARTY[i].name, party[i].lvl);
        text_win(msg, 1, 1 + 2 * i);      // INVENTED: text_win — C spelling of text(..., layer=win)
        sprintf(msg, "HP %s/%s", two(a, party[i].hp), two(b, stat(i, ST_HP)));
        text_win(msg, 9, 1 + 2 * i);
        sprintf(msg, "MP %s/%s", two(a, party[i].mp), two(b, stat(i, ST_MP)));
        text_win(msg, 9, 2 + 2 * i);
    }
    sprintf(msg, "GOLD %uG", gold);
    text_win(msg, 1, 6);
    sprintf(msg, "POTIONS %u", potions);
    text_win(msg, 1, 7);
    do wait_vbl(); while (!pressed(J_B) && !pressed(J_START));   // hero not drawn: hidden under the menu
    window(off);
}

static int16_t px, py;
static uint8_t dir = J_DOWN;

static void draw_hero(uint8_t second) {
    int16_t cx = clamp(px + 8 - 80, 0, MAP_PX - 160), cy = clamp(py + 8 - 72, 0, MAP_PX - 144);
    camera(cx, cy);
    uint8_t f = dir == J_DOWN ? 0 : dir == J_UP ? 2 : 4;   // down1, up1, side1
    sprite(hero, f + second, px - cx, py - cy, dir == J_LEFT, 0);
}

// Returns when the party falls (back to the title).
static void overworld(void) {
    show(world);
    px = hx * CELL; py = hy * CELL;
    for (;;) {
        // Input is read straight after the last step's final frame, so a held direction walks
        // exactly 16 frames per cell.
        if (pressed(J_START)) { status_menu(); continue; }
        uint8_t d = held(J_UP) ? J_UP : held(J_DOWN) ? J_DOWN : held(J_LEFT) ? J_LEFT : held(J_RIGHT) ? J_RIGHT : 0;
        if (!d) { draw_hero(0); wait_vbl(); continue; }
        dir = d;
        int8_t dx = d == J_LEFT ? -1 : d == J_RIGHT ? 1 : 0, dy = d == J_UP ? -1 : d == J_DOWN ? 1 : 0;
        uint8_t t = tile(world, hx + dx, hy + dy);
        if (t == wall || t == water) { draw_hero(0); wait_vbl(); continue; }   // turn without moving
        for (uint8_t i = 0; i < CELL; i++) {
            px += dx; py += dy;
            draw_hero(i >= 8);
            wait_vbl();
        }
        hx += dx; hy += dy;
        t = tile(world, hx, hy);
        if (t == grass && rnd(1, ENCOUNTER_ODDS) == 1) {
            if (battle() == LOST) return;
            show(world);
        } else if (t == inn) {
            if (dialog(INN_Q, YES_NO) == 0) {
                if (gold >= INN_COST) {
                    gold -= INN_COST;
                    for (uint8_t i = 0; i < PARTY_N; i++) { party[i].hp = stat(i, ST_HP); party[i].mp = stat(i, ST_MP); }
                } else dialog(NO_GOLD, NULL);
            }
        } else if (t == save_crystal) {
            if (dialog(SAVE_Q, YES_NO) == 0) save(0);
        }
    }
}

void main(void) {
    for (;;) {
        title();
        overworld();
    }
}
