# Actors, pools, spawn and kill

An actor is a moving thing with a sprite. Its body holds fields, then
handlers, then its script, which runs from the tick after it is spawned.

  actor Hero 16x16 hitbox 12x15 sprite hero { ... }
  actor Crate: Pushable 16x16 sprite crate { ... }   conforms to a protocol

Every actor has pos (a v2), frame, flip, pal, visible and anim; self is
the actor itself. A hitbox smaller than the sprite sits bottom-centered
unless you write hitbox 12x15 at (2, 1).

A kind with no pool has one slot: read Hero.hp only after spawn Hero in
the same owner, or inside if Hero.alive { }. For many, declare a pool:
  pool shots: Shot[8]          8 slots
  pool sparks: Spark[8] recycle   a spawn when full replaces the oldest

  spawn Shot(pos: (80, 120)) in shots         does nothing when full
  let s = spawn Shot(...) in shots else { ... }   s is a Shot after this
  if let s = spawn Shot(...) in shots { ... }     s is a Shot inside
  kill                         this actor;  kill s  another
  for s in shots { ... }       live slots;  shots.count, shots.first
  any(shots, it.pos.y < 8)     all(shots, ...) as well
  any(xs, it > 0)              over an array too; it is a copy

A spawn sets its fields at once, but the new actor runs and collides from
the next tick, and a killed slot is free for a spawn from the next tick.

A legend spawn (a @ on the map) is armed when the camera reaches its cell, so
one past the first screen does nothing until then. It belongs to its point:
once a whole four tiles past a scrolled edge the streamer despawns it,
silently, and it returns if the camera brings its cell back. So a player the
camera follows, moved past that edge, is gone for good. Give a player or
anything a script moves a spawn statement or a pool, not a legend.
Actors die with their scene. The screen holds 40 sprite objects, 10 on one
line: an 8x8 or 8x16 sprite is 1 object, a 16x16 sprite 2.

A reference to a kind that is ever killed may not be kept across a wait.
Keep it as Shot? and test it again after the wait, as the example does.

Traps: a pool that is full drops a statement spawn silently. A kind with
no pool spawned twice keeps one actor. Reading Hero.x from another owner
needs the Hero.alive guard.

```ldh
game Actors { target: dmg, edition: 1 }

sprite ship 8x8 (s)
sprite dot 8x8 (d)

actor Shot 8x8 sprite dot {
  every frame {
    pos.y -= 2
    if pos.y < 8 { kill }
  }
}
pool shots: Shot[4]

actor Ship 8x8 sprite ship {
  on press a { spawn Shot(pos: pos) in shots }
  every frame {
    if held.left { pos.x -= 1 }
    if held.right { pos.x += 1 }
  }
}

scene Play {
  spawn Ship(pos: (76, 128))
  loop {
    let last: Shot? = shots.first
    wait 30
    if let s = last { s.visible = !s.visible }
    text "SHOTS {shots.count}" at (0, 0)
  }
}

start Play
```

Codes: D-SINGLE-KIND-UNGUARDED, D-NOT-SINGLE-KIND, D-REF-ACROSS-WAIT, D-OPTIONAL-UNCHECKED, D-SHADOWS-FIELD, D-PROTOCOL-FIELD-MISSING, W-OAM-OVERSUBSCRIBED, L-KILL-AFTER-AWAIT
See also: events, scenes, drawing, traps
