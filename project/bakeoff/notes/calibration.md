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

## Round 2: raster agent (game 9)

- **Every high-level notation says CANNOT for per-line effects**, and all of them call the same small asm routine. C needs it too: per the agent's hand count from Pan Docs (not measured), a GBDK C STAT handler starts too late for the shortest HBlank. Measure this with gbcli before relying on it.
- **Proposed construct:** a declarative `raster <register>:` table of line bands, each a pure expression of the line and the end-of-frame state, shown on the next frame. The compiler owns the interrupt, the tables (precomputed in ROM when inputs have a small domain), double buffering and budget reports. Hand-timed code remains for mid-line writes and read-back effects.
- **Spec problems:**
  - Q3 should say "no scroll write during mode 3", not "outside HBlank".
  - The road's curve anchors at the horizon, not under the car, so it jumps about 90 px at segment boundaries.
  - 0.05 and 0.02 aren't exact in 8.8, and with no rounding rule for literals, Q5's result changes by 14 frames.
  - Division toward zero matters for Q2.
  - `hud(top)` and user raster effects compete for one STAT interrupt.
- **Language design:** literal rounding, division and `sin` tables must be specified exactly, or the reference interpreter and the ROM can't agree. That is a direct requirement of the oracle idea.

## Round 2: scroller agent (game 6)

- **`camera()`/`show()` work for smooth scrolling.** Coin persistence and the camera dead zone were nearly free to write in all four notations.
- **They hide the camera *cut*.** Respawning or loading a level moves the camera a whole screen, about 340 tile writes in one frame. No notation can say "this is a cut, blank the screen and redraw", and none can name, read or prioritize the VRAM budget, so X7 is CANNOT everywhere. The language needs cuts as a first-class transition, and a budget the author can see.
- **The VRAM budget has no number** in common.md. It must be measured with gbcli and stated.
- **Rules' "order is meaning" again caused two silent bugs.** Elm-TS's explicit update order made riding a lift trivial. The agent prefers Elm-TS for this game.
- **Missing from the runtime and spec:**
  - a camera getter
  - whether sprites are drawn in map space or screen space (flooring the difference makes sprites jitter 1 px against the background)
  - activating spawns at the left edge
  - one namespace shared by sprite frame names and fields
  - animtiles' period being ambiguous
  - X2's screenshot diff needing to mask sprites, the HUD and `settile` changes

## Round 2: RPG agent (game 7)

- **The game is sequential and modal**: menu → submenu → back, then act → message → next actor. Only Tick and blocking C write that as plain control flow.
  - Rules needed 18 phase constants, a `took` flag on 25 input rules, and at least five places where rule order changes behavior.
  - Elm-TS can't hold strings, so every message became a tagged record, formatted in a 15-way switch in the view.
- **Every notation hand-rolled the same pieces:** a wrapping cursor, a cursor that skips dead targets, and B popping one menu level. These are candidates for a menu construct and a message-template construct; strain.md sketches both.
- **Every notation invented `table`** or something like it. Data tables need a first-class form.
- **Spec errors (mine):**
  - The example "SLIME A attacks! HERO takes 7 damage." can't happen: a slime does 5–6 to HERO.
  - Messages are longer than 20 columns, so the "message line" must be a word-wrapped box.
  - ATK×2 − DEF can go negative.
- **Tick semantics bite:** "every await waits at least one frame" made held walking 17 frames per cell when the move was a task. Calling a task shouldn't cost a frame by itself.
- **Missing from the runtime:**
  - a "valid save exists?" query
  - drawing background-tile pictures (`blit`)
  - clearing the window
  - whether text persists once written
