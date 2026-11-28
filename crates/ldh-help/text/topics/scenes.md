# Scenes, goto, cut and pause

A game is a set of scenes, one running at a time. start Title names the
first. A scene's body holds, in order: settings, fields, handlers, then its
script; settings are fixed facts, written with no = or :. A game folder is
one program: every .ldh in it, names shared, each file naming its own std
modules (use std.sound); use FILE is no use. To split a long game, put
another .ldh in the folder and its names need no use line: hero.ldh's proc
add(n: u16) { score += n } is callable from game.ldh's scene Play { every
frame { add(1) } }, with score a var there.

  map level1               the map it shows and spawns from
  hud top 1                rows that never scroll (or hud bottom 2)
  hud top 1 overlay 9      and row 9 below it shows the fixed layer too;
                           text ... at (c, 9) draws there, center(t, 9) does
                           not: center always draws on the background
  messages rows 4 at row 14   the box say and dialog write in
  raster road              a raster band it shows (ldh help raster)
  sprites cycle keep Ship  take turns when sprites overflow a line
  voices pulse1            voices the program plays itself (ldh help sound)

  goto Play                end this scene; Play starts next tick
  goto Play seamless       no blank frames; Play's first tick is budgeted
                           wait until !loading holds until it has streamed in
  cut fade 16 { goto Play }   fade out over 16 ticks; Play fades in
  cut fade 16 { ... }      fade out, run the body, fade in: 32 ticks
  cut { clear(bg) }        blank the screen for one change; 1 tick
  suspend others { ... }   freeze every other script here (a pause)
  scene Boss allow tear { ... }   let big redraws tear (ldh help drawing)

A scene's fields reset at every start, and its pools start empty; a
top-level var keeps its value across scenes. In the scene name a field bare
(won); elsewhere write Play.won, legal only while Play is current. An actor
that can live in another scene may not name it, nor a proc, task or fn it
calls; tests may.

Every scene start is a cut: the first tick runs with the screen off, so its
map and first draws cost nothing. After that a tick may write only about
170 bytes of tiles (ldh help drawing). goto ends the scene's scripts and
actors, but the screen keeps the old picture until you draw over it.

Tilesets total 255 tiles or fewer: all load at power-on. Past that each
scene holds its own, so scenes may total more than 255 (none may need more):
a cut start loads the scene's, and goto seamless streams the new scene's
through the write queue while loading is true (W-SEAMLESS-STREAMS without a
fade). A tileset two scenes show is not streamed; ldh budget lists the tiles.

Traps: the statement after goto never runs (W-UNREACHABLE). A scene with no
map that writes no background in its first tick shows the last scene's
picture. One press cannot both start and pause: the press that ran the
goto never reaches the new scene's handlers.

```ldh
game Scenes { target: dmg, edition: 1 }
var best: u8 = 0
scene Title {
  clear(bg)
  center("SCENES", 6)
  center("BEST {best}", 8)
  wait press start
  cut fade 16 { clear(bg); goto Play }
}

scene Play {
  hud top 1
  taps: u8 = 0
  on press start { suspend others { wait press start } }
  loop {
    text "TAPS {taps:2}" at (0, 0)
    wait press a
    taps += 1
    if taps == 10 { break }
  }
  best = max(best, taps)
  goto Title
}
start Title
```

Codes: W-SCENE-INHERITS-SCREEN, W-SEAMLESS-STREAMS, W-UNREACHABLE, D-SCENE-NOT-CURRENT, D-SCENE-SETTING-IN-ACTOR, D-MAP-OUTSIDE-SCENE, L-VAR-RESET-IN-SCENE
See also: actors, drawing, waiting, traps
