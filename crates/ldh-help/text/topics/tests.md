# Tests that press buttons and check state

A test block plays inputs into the game and checks what it holds. ldh test
runs every test on the interpreter; ldh test --on rom builds the ROM and
runs the same inputs on it. A .ldh file with only tests and no game header
joins its folder, so a long game's tests can live in their own file.

  test P1 "the ball serves after a second" in Play { ... }
  in Scene starts there, skipping a title's cut fade; else the start scene

  press a                  press for one tick (press a, b for two buttons)
  hold right for 40        hold for 40 ticks
  hold right until Hero.pos.x > 96 within 200   fails after 200 ticks
  release right            let go
  tick 30                  let 30 ticks pass
  expect hp == 3           fails, printing both sides' values
  expect within 10: won    holds within 10 ticks
  set gold = 77            write any var or field before going on; before
                           the first tick, it lands before the scene's tick 0
  seed 7                   the random seed
  sav "slot0.sav"          load a save file, a path from the .ldh's folder, never absolute
  power_cycle              restart; only the save memory survives

Test-only reads: scroll_x_at(line) and scroll_y_at(line) give the scroll a
screen line was drawn with (expect scroll_x_at(120) == ROAD[120]), and
show_at(line) is false on a line a show band blanks; on the ROM they are
read from the frame the tick drew. A read before the first tick is skipped
there. played(s) is true when play s ran in the tick just run. Use them only
in tests.

After a tick: a var, a field and tile_at hold the tick's state, and expect
within n: cond returns in the first tick where cond holds. The screen
trails it: shown(t) is true while text t stands on one screen row, as the
drain has landed it, and the drain moves a bounded amount a tick, so an
allow tear scene shows its last lines a tick or more later, on both
executors, and a cut fade N blanks the screen: poll the screen too.
shown(t) can be true while a say still types a row below t, or before its
▼ lands, so a press then is a rush or is lost: poll shown("▼") before
pressing; a short page also settles with tick 3. After expect within 10:
done, poll the screen too: expect within 10: shown("X").

A test that calls game code (save(0), a proc), writes what the trace does
not carry (a whole array, a reference) runs on the interpreter only; --on
rom reports it skipped, never passed. The rest runs on both, shown, played,
tile_at and the line reads included. expect lag == 0, expect tear == 0 and
screen "file.png" masking sprites (compares map cells with the interpreter's,
not pixels) are measured on the ROM only; the interpreter reports them rom-only.

In a test, read a single kind's fields directly (Ball.pos.x): its key
script made the spawn, so no Ball.alive guard is needed.

Traps: hold and press count logic ticks, as ldh run --keys does. A press
lasts one tick, so two presses need a tick between them to be two edges.
A scene's script starts in its first tick, and a wait press begun in a
tick sees only a later tick's press: start with tick 1 before the first.
A test does not wait: wait, yield, await, cut, race and par belong in
the game's scripts, and tick N lets ticks pass. On the ROM a tick may run
120 frames before it counts as hung, and then the test errors with "tick N took more than 120 frames on the ROM".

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
  expect within 3: gold == 15
}
```

Codes: D-SAV-ABSOLUTE, D-SAV-SPELLING, D-TEST-ONLY, D-TEST-WAITS
See also: input, saving, raster
