# Handlers, hits and emit

A handler starts code when its trigger fires. Scenes and actors declare
them after their fields and before their script.

  on press a { ... }       A went down this tick (b, start, up, ...)
  on release a { ... }     A came up this tick
  on hit Coin as c { ... } this actor's hitbox overlaps a Coin's; c is it
  on Scored(n) { ... }     someone ran emit Scored(...); n is its value
  every 30 { ... }         every 30 ticks;  every frame { ... }  every tick
  when hp == 0 { ... }     the test turned from false to true
  on hit Spike when !safe { ... }   a when guard: runs only while it holds

Telling another owner: emit Scored(10) runs every on Scored handler of the
scene and its actors at once, inside the emit statement, owners in order.
An event that carries values is declared at the top level like a fn
signature, event Scored(points: u8); each emit passes what it declares, as
a call does (D-EMIT-MISMATCH), and on Scored(n) gives n the declared type.
An event with no values needs no declaration. press, release and hit are
the system's events, so no event of yours takes their names
(D-RESERVED-NAME), though a variable may. An event whose handler emits it
again before a wait, itself or through other events, is refused
(D-EVENT-CYCLE): the nesting would never end.

on hit runs in every tick the two hitboxes overlap, not only the first:
end the touch in the handler (kill c, move away) or guard it with a field.
It runs on both actors, the older first, each with the other bound by as.
Hits are found after every script has run, so positions are this tick's.

Each tick an owner runs its handlers in the order written, then its script.
A handler that is still waiting ignores its trigger; nothing is queued.
Input is not used up: every handler sees the same press.

Traps: on hit with no kill counts a long touch many times. A handler that
waits drops the hits and presses that come meanwhile (ldh lint names a
wait that loses a hit whose hitter is used up: L-HANDLER-WAITS).
On the ROM an on hit costs about 135 bytes of code for every pair of slots
of the two pools, whatever its body: 8 shots against 8 foes is 8,600 bytes
(ldh budget --rom). With big pools, have each foe call one proc that loops
over the shots and tests the overlap by hand.
A when guard is tested each time; a when trigger fires once per rise.

```ldh
game Events { target: dmg, edition: 1 }

sprite dot 8x8 (d)
var score: u16 = 0
event Scored(points: u8)

actor Coin 8x8 sprite dot {}
pool coins: Coin[4]

actor Hero 8x8 sprite dot {
  on hit Coin as c { kill c; emit Scored(10) }
  every frame {
    if held.left { pos.x -= 1 }
    if held.right { pos.x += 1 }
  }
}

scene Play {
  on Scored(points) { score += points; text "{score:5}" at (0, 0) }
  spawn Hero(pos: (8, 64))
  spawn Coin(pos: (64, 64)) in coins
  spawn Coin(pos: (96, 64)) in coins
  wait until coins.count == 0
  goto Play
}

start Play
```

Codes: D-EVENT-CYCLE, D-EMIT-MISMATCH, L-HANDLER-WAITS, L-HIT-EDGE-WANTS-LEVEL, L-KILL-AFTER-AWAIT, L-SPAWN-ORDER-DEPENDENCE
See also: actors, input, waiting, traps
