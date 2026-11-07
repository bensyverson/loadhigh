// Scroller: the hero's life loop — control, death, respawn through a cut.

type HeroMode =
  | { k: "alive" }
  | { k: "dying"; t: u8 }
  | { k: "cut"; h: Handle<void> };

type Hero = { pos: v2; vel: vel2; frame: HeroFrame; respawn: v2; hurt: boolean; mode: HeroMode };

export function stepHero(m: Model, io: Io) {
  const h = m.hero;
  switch (h.mode.k) {
    case "alive": {
      for (const c of m.checkpoints) if (startedTouching(h, c)) h.respawn = c.pos.clone();
      control(m, h, io);                                       // one tick of physics
      const t = tilesUnder(h, m.level);
      if (t.has("spike") || t.has("water") || h.hurt) {
        h.mode = { k: "dying", t: 0 };
        h.frame = "dead"; h.vel = vel2(0, -3); h.hurt = false;
        play("die");
      }
      return;
    }
    case "dying":
      h.vel.y = min(h.vel.y + 0.25, 4); h.pos.add(h.vel);       // falls through everything
      if (++h.mode.t < 90) return;
      m.lives -= 1;
      if (m.lives === 0) { m.scene = "gameover"; return; }
      h.mode = { k: "cut", h: cut({ fade: 16 }, () => {        // the body runs while the screen is dark
        h.pos = h.respawn.clone(); h.vel = vel2(0, 0); h.frame = "idle";
        m.camera.x = clamp(h.pos.x + 8 - 80, 0, m.level.width * 8 - 160);
      }) };
      return;
    case "cut":
      if (step(h.mode.h) !== "running") h.mode = { k: "alive" };
      return;
  }
}
