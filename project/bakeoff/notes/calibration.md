# Calibration log

Primer changes forced by writing the calibration games (Pong, Sokoban) on the main thread. Each entry: what was ambiguous or missing, and the fix.

## Tick

- **`every frame` read as blocking.** As first written, `every frame:` "repeats forever", so any `on hit` after it was unreachable. Fixed: `every`, `when`, `on` start handlers and do not block; an actor lives until killed, a scene until `goto`.
- **No way to refer to another actor.** The CPU paddle needs the ball's position. Fixed: a kind name refers to its only live actor (`Ball.pos`).
- **Name clash** between the `cpu` field and a `cpu` global went unnoticed until re-reading; a compiler would catch it, but the primer says nothing about scoping. Not fixed in the primer; noted for the language design.

## Rules

- **Two rules that must fire as one.** My first Pong had the speed-up as a second `hit` rule that detected "just bounced" by the reversed direction. Because `hit` holds on every frame of overlap, that rule would have fired again on the following frames: extra speed-ups. Fixed in the game by folding both into one rule with a conditional expression. This is the paradigm's characteristic failure: no sequencing means "do X, then if Y do Z" becomes either one dense expression or a flag variable.

## JSON

- **Locals.** The CPU paddle needs a temporary (`d`); the primer has no local variables, so `{"set": "d"}` silently means an undeclared global. Not fixed; a real format would need `"let"`.
- **Strings inside expression strings** need escaped quotes (`"\"PONG\""`), and string building (`"P1 " + p1`) is undefined. Every text call pays for this.
- **Referring to another actor** (`ball.pos`) has the same gap as Tick; the primer's `self`/`other` covers only the actor itself and a collision partner.
- **Hit triggers** don't say whether they fire once or on every frame of overlap. Pong survives either way because of its direction check; a game without one wouldn't.

## Elm-TS and C

- Both put the whole game in one explicit state machine (`scene` switch / sequential functions). C's blocking style (`title(); play_match(); result();`) reads as the clearest of all five for screen flow, which is a point *for* sequential scripts, not for C.

## Shared runtime (all notations)

- **Grids were missing.** Writing Sokoban in Tick needed cell coordinates, "which crate is on this cell", a direction type, reloading a level, a bounded undo stack and a freeze. Each notation would have reinvented them, so they went into common.md rather than into Tick, keeping the comparison about notation. Rules has native grid patterns on top of these.

## Sokoban strain (all notations)

- **Rules: undo needs inventions.** A grid rule can push; undoing it needs a reversed pattern (`reversed dir`) and a `dir` bound from data (`history.top`), neither in the primer. Move-versus-bump needs a `moved` flag and relies on rule order. Rules wins the push itself (one line) and loses everything around it.
- **Tick: the most invented syntax.** `on dir pressed as d`, `let (a, b) = x else return`, `Hero.face(d)`, `cell` arithmetic. Readable, but a fresh agent would guess at half of it; the primer must grow or the grammar must be more regular.
- **JSON: four identical `press:` handlers** because triggers can't bind a direction. Expression strings carry the real logic, so JSON is mostly a wrapper around a second, unspecified expression language.
- **Elm-TS: `load` needs callbacks** to put spawned objects into the model, because the model owns all state. Explicit state is precise, but every runtime service that creates objects must be threaded through it.
- **C: shortest path from spec to correct code for undo.** The ring buffer is hand-written, but nothing had to be invented.

## Found by the top-down agent (not yet fixed; primers frozen while agents run)

- **`fx` cannot hold a screen position.** I defined it as signed 8.8 (max 127.996), then said positions are usually `fx`, on a 160-px-wide screen. My error. Positions need a wider type (e.g. 16-bit integer part + 8-bit fraction, or 12.4); this also bears on the real language's number design.
- **Which map is on screen** is undefined, and Elm-TS's `view` has no way to draw one.
- **Multi-frame results**: `await` producing a value, and the handle type, are undefined.
- **Ordering within a frame** (scripts, triggers, rules; `enter` timing; whether `await until` with a true condition costs a frame) is unspecified in every notation. The real language must define its tick semantics first (the survey says the same).
- **No way to assign a GBC palette to a tile kind** in any notation.

## Found by the shmup agent

- **Spec/runtime contradiction:** the shmup HUD sits on the window layer at the top, but `window(row)` shows the window from a row *down*; on hardware the window is anchored bottom-right, so a top HUD needs a raster split (LYC interrupt) or a background row. The spec asked for something the runtime (and naively, the hardware) can't do directly. Every notation invented a band form.
- **Spawn-x inconsistency** in the wave table: wave 1 is symmetric if x is the left edge, wave 3's V if x is the center.
- **Text over a scrolling background** and **number formatting** (`SCORE 001200`) have no runtime support; `digits` was invented four times.
- **Pause** splits the notations: trivial where the author owns the frame loop (Elm-TS, C), an invention where the runtime owns it (Tick, JSON, Rules). The real language needs a first-class way to suspend a scene's time.
