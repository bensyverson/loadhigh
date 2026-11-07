#include "gbhl_runtime.h"

SPRITE(paddle, 8, 24, frame0);
SPRITE(ball, 8, 8, frame0);
SFX(blip); SFX(bloop); SFX(point);

#define TOP 8
#define BOTTOM 144

static uint8_t p1, cpu, hits;
static int16_t player_y, ai_y;
static int16_t ball_x, ball_y;
static int8_t vx, vy;

static void title(void) {
    clear();
    center("PONG", 6);
    center("PRESS START", 12);
    while (!pressed(J_START)) wait_vbl();
}

static void serve(int8_t toward) {
    ball_x = 76; ball_y = 72;
    vx = toward; vy = rand(0, 1) * 2 - 1;
    hits = 0;
}

static int16_t clamp_paddle(int16_t y) {
    return clamp(y, TOP, BOTTOM - 24);
}

static void bounce(int16_t px, int16_t py) {
    if (ball_x + 8 <= px || ball_x >= px + 8 || ball_y + 8 <= py || ball_y >= py + 24) return;
    if (sign(vx) != sign(px - ball_x)) return;
    vx = -vx;
    if (++hits % 4 == 0 && abs(vx) < 3) vx += sign(vx);
    play(blip);
}

static void draw(void) {
    char buf[21];
    sprintf(buf, "P1 %u   CPU %u", p1, cpu);
    text(buf, 2, 0);
    sprite(paddle, 0, 8, player_y, false, 0);
    sprite(paddle, 0, 144, ai_y, false, 0);
    sprite(ball, 0, ball_x, ball_y, false, 0);
}

static void play_match(void) {
    uint8_t wait = 60;
    int16_t d;
    clear();
    p1 = cpu = 0;
    player_y = ai_y = 68;
    serve(-1);
    while (p1 < 5 && cpu < 5) {
        player_y = clamp_paddle(player_y + (held(J_DOWN) ? 2 : held(J_UP) ? -2 : 0));
        d = ball_y + 4 - (ai_y + 12);
        if (abs(d) > 4) ai_y = clamp_paddle(ai_y + sign(d));

        if (wait) {
            wait--;
        } else {
            ball_x += vx; ball_y += vy;
            if ((ball_y <= TOP && vy < 0) || (ball_y >= BOTTOM - 8 && vy > 0)) { vy = -vy; play(bloop); }
            bounce(8, player_y);
            bounce(144, ai_y);
            if (ball_x < -8 || ball_x > 160) {
                play(point);
                if (ball_x < 0) { cpu++; serve(-1); } else { p1++; serve(1); }
                wait = 60;
            }
        }
        draw();
        wait_vbl();
    }
}

static void result(void) {
    clear();
    center(p1 == 5 ? "YOU WIN" : "CPU WINS", 8);
    while (!pressed(J_START)) wait_vbl();
}

void main(void) {
    for (;;) {
        title();
        play_match();
        result();
    }
}
