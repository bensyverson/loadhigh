// Scroller: the hero's life loop — control, death, respawn through a cut.

const Hero = actor({ size: [16, 16], hitbox: [12, 15], sprite: "hero" },
  { vel: vel2(0, 0), respawn: startPos },
  function* (self) {
    onHit(Checkpoint, (c) => { self.respawn = c.pos; });
    for (;;) {
      yield* race(
        function* () { for (;;) { control(self); yield* tick(); } },        // plain function: one tick of physics
        function* () {
          yield* waitUntil(() => {
            const t = tilesUnder(self, level);
            return t.has("spike") || t.has("water") || self.hurt;
          });
        });
      self.frame = "dead"; self.vel = vel2(0, -3); self.hurt = false;
      play("die");
      yield* race(
        function* () { for (;;) { self.vel.y = min(self.vel.y + 0.25, 4); self.pos.add(self.vel); yield* tick(); } },
        function* () { yield* wait(90); });
      lives -= 1;
      if (lives === 0) return goto(GameOver);
      yield* cut({ fade: 16 }, function* () {                                 // any number of tile writes; never torn
        self.pos = self.respawn.clone(); self.vel = vel2(0, 0); self.frame = "idle";
        camera.x = clamp(self.pos.x + 8 - 80, 0, level.width * 8 - 160);
      });
    }
  });
