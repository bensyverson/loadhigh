# Code that checks and runs, then goes wrong

Each trap below passes ldh check and still misbehaves. One demo program, at
the end, holds all five; the help crate's tests check it.

on hit fires on every tick of a touch
  Symptom  a score or a hurt counts many times for one touch: on hit runs in
           every tick the two hitboxes overlap, not once
  See it   ldh run traps.ldh --scene Play --logic-ticks 60 --state: score
           grows by one a tick while Hero sits on the Coin
  Fix      end the touch in the handler (kill c, or move one actor away), or
           guard it with a field the handler sets: on hit Coin when !hurt
  Docs     ldh help events
  Demo     below: Hero's on hit Coin

A full pool drops a spawn without a word
  Symptom  the third shot never appears: spawn ... in shots, as a statement,
           does nothing when every slot is live
  See it   ldh run traps.ldh --scene Play --keys "A@5 -A@6 A@9 -A@10 A@13"
           --logic-ticks 20 --state: shots.count stays 2
  Fix      kill what leaves the screen, write let s = spawn ... in shots
           else { ... }, or declare the pool recycle
  Docs     ldh help actors
  Demo     below: Play's on press a

A u8 steps over zero
  Symptom  hp -= 2 takes 5 to 3, to 1, then past 0: on the ROM it wraps to
           255, so hp == 0 never holds and there is no game over
  See it   ldh run traps.ldh --scene Play --keys "B@5 -B@6 B@9 -B@10 B@13"
           --logic-ticks 20: the run stops at tick 13 on 1 - 2 in u8
  Fix      saturate (hp -|= 2) or test before you subtract (if hp <= 2)
  Docs     ldh help numbers, ldh help L-COUNTER-WRAP
  Demo     below: Play's on press b

goto keeps the old picture
  Symptom  the new scene shows the old scene's text around its own: a scene
           change does not clear the screen
  See it   ldh run traps.ldh --keys "START@5 -START@6" --logic-ticks 10
           --shot play.png: PRESS START is still on screen
  Fix      start the scene with clear(bg), or give it a map
  Docs     ldh help scenes, ldh help W-SCENE-INHERITS-SCREEN
  Demo     below: Title, then Play

A handler that waits drops its trigger
  Symptom  presses made while a handler waits do nothing: a busy handler
           ignores its trigger, and nothing is queued for later
  See it   press select twice quickly on Title: the second press does nothing
  Fix      keep handlers short: set a field, and let the script do the waiting
  Docs     ldh help waiting
  Demo     below: Title's on press select

```ldh
game Traps { target: dmg, edition: 1 }
sprite dot 8x8 (d)
var score: u8 = 0
var hp: u8 = 5
actor Coin 8x8 sprite dot {}
actor Hero 8x8 sprite dot { on hit Coin { score += 1 } }
actor Shot 8x8 sprite dot { every frame { pos.y -= 1 } }
pool shots: Shot[2]

scene Title {
  on press select { text "SEL" at (1, 1); wait 60; text "   " at (1, 1) }
  center("PRESS START", 8)
  wait press start
  goto Play
}

scene Play {
  on press a { spawn Shot(pos: (80, 120)) in shots }
  on press b { hp -= 2; if hp == 0 { goto Title } }
  text "PLAY" at (8, 0)
  spawn Coin(pos: (40, 40))
  spawn Hero(pos: (40, 40))
  loop { text "{score:3} {hp:3}" at (1, 2); yield }
}

start Title
```

See also: events, actors, numbers, scenes
