# Tests that press buttons and check state

A test block plays inputs into the game and checks what it holds. ldh test
runs every test on the interpreter; ldh test --on rom builds the ROM and
runs the same inputs on it.

  test P1 "the ball serves after a second" in Play { ... }
  without in Scene, the test starts from the game's start scene

  press a                  press for one tick (press a, b for two buttons)
  hold right for 40        hold for 40 ticks
  hold right until Hero.pos.x > 96 within 200   fails after 200 ticks
  release right            let go
  tick 30                  let 30 ticks pass
  expect hp == 3           fails, printing both sides' values
  expect within 10: won    holds within 10 ticks
  set gold = 77            write any var or field before going on
  seed 7                   the random seed
  sav "slot0.sav"          load a battery-save file, beside the .ldh
  power_cycle              restart; only the save memory survives

Test-only reads: scroll_x_at(line) and scroll_y_at(line) give the scroll a
screen line was drawn with, so a raster band is tested by value:
expect scroll_x_at(120) == ROAD[120]. shown(t) is true while text t
stands on one screen row (expect within 30: shown("GAME OVER")), and
played(s) is true when play s ran in the tick just run (press down,
then expect played(bump_sfx)). Use them only in tests.

A test may call game code (save(0), a proc). Such a test runs on the
interpreter only, and --on rom reports it skipped, never passed, as it
does a test that writes what the trace does not carry (a whole array, a
reference) or reads scroll_x_at. The rest runs on both, shown, played
and tile_at included. These are measured on the ROM only, and the
interpreter reports them rom-only: expect lag == 0, expect tear == 0,
and screen "file.png" masking sprites (compares the screen's map cells
with the interpreter's, not pixels).

In a test, read a single kind's fields directly (Ball.pos.x): its key
script made the spawn, so no Ball.alive guard is needed.

Traps: hold and press count logic ticks, as ldh run --keys does. A press
lasts one tick, so two presses need a tick between them to be two edges.
A scene's script starts in its first tick, and a wait press begun in a
tick sees only a later tick's press: start with tick 1 before the first.
A test does not wait: wait, yield, await, cut, race and par belong in
the game's scripts, and tick N lets ticks pass.

```ldh
game Tests { target: dmg, edition: 1 }

var gold: u16 = 20

scene Shop {
  center("A TO BUY", 8)
  loop {
    wait press a
    if gold >= 5 { gold -= 5 }
  }
}

start Shop

test T1 "a press buys one" in Shop {
  tick 1
  press a
  tick 1
  expect gold == 15
}

test T2 "gold never goes below zero" in Shop {
  set gold = 7
  tick 1
  press a
  tick 2
  press a
  expect within 5: gold == 2
}
```

Codes: D-SAV-SPELLING, D-TEST-ONLY, D-TEST-WAITS
See also: input, saving, raster
