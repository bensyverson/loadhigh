import { game, u8, i8, v2, assets, rand, overlaps, clamp, sign, abs, play, Io, View } from "gbhl";

const A = assets({ sprites: { paddle: "8x24", ball: "8x8" }, sfx: ["blip", "bloop", "point"] });

type Model = {
  scene: "title" | "play" | "result";
  p1: u8; cpu: u8; hits: u8;
  player: v2; ai: v2; ball: v2; vel: v2;
  serveWait: u8;          // frames left before the ball moves
};

const TOP = 8, BOTTOM = 144;

function serve(m: Model, toward: i8) {
  m.ball = { x: 76, y: 72 };
  m.vel = { x: toward, y: rand(0, 1) * 2 - 1 };
  m.serveWait = 60;
  m.hits = 0;
}

function bounceOff(m: Model, paddle: v2) {
  if (!overlaps({ pos: m.ball, size: [8, 8] }, { pos: paddle, size: [8, 24] })) return;
  if (sign(m.vel.x) !== sign(paddle.x - m.ball.x)) return;
  m.vel.x = -m.vel.x;
  m.hits++;
  if (m.hits % 4 === 0 && abs(m.vel.x) < 3) m.vel.x += sign(m.vel.x);
  play("blip");
}

function point(m: Model, cpuScored: boolean) {
  play("point");
  if (cpuScored) m.cpu++; else m.p1++;
  if (m.p1 === 5 || m.cpu === 5) m.scene = "result";
  else serve(m, cpuScored ? -1 : 1);
}

export default game<Model>({
  target: "dmg",
  init: () => ({
    scene: "title", p1: 0, cpu: 0, hits: 0, serveWait: 0,
    player: { x: 8, y: 68 }, ai: { x: 144, y: 68 }, ball: { x: 76, y: 72 }, vel: { x: 0, y: 0 },
  }),

  update(m, io) {
    switch (m.scene) {
      case "title":
        if (io.pressed.start) {
          m.scene = "play"; m.p1 = 0; m.cpu = 0;
          m.player.y = 68; m.ai.y = 68;
          serve(m, -1);
        }
        return;
      case "result":
        if (io.pressed.start) m.scene = "title";
        return;
      case "play": {
        m.player.y = clamp(m.player.y + 2 * io.dpad.y, TOP, BOTTOM - 24);
        const d = m.ball.y + 4 - (m.ai.y + 12);
        if (abs(d) > 4) m.ai.y = clamp(m.ai.y + sign(d), TOP, BOTTOM - 24);

        if (m.serveWait > 0) { m.serveWait--; return; }
        m.ball.x += m.vel.x; m.ball.y += m.vel.y;
        if ((m.ball.y <= TOP && m.vel.y < 0) || (m.ball.y >= BOTTOM - 8 && m.vel.y > 0)) {
          m.vel.y = -m.vel.y; play("bloop");
        }
        bounceOff(m, m.player);
        bounceOff(m, m.ai);
        if (m.ball.x < -8) point(m, true);
        else if (m.ball.x > 160) point(m, false);
      }
    }
  },

  view(m, v) {
    switch (m.scene) {
      case "title": v.center("PONG", 6); v.center("PRESS START", 12); break;
      case "result": v.center(m.p1 === 5 ? "YOU WIN" : "CPU WINS", 8); break;
      case "play":
        v.text(`P1 ${m.p1}   CPU ${m.cpu}`, 2, 0);
        v.sprite("paddle", 0, m.player.x, m.player.y);
        v.sprite("paddle", 0, m.ai.x, m.ai.y);
        v.sprite("ball", 0, m.ball.x, m.ball.y);
    }
  },
});
