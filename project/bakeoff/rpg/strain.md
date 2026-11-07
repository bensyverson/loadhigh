# Game 7 (RPG slice): strain report

Files: `rpg.tick` (492 lines), `rpg.rules` (345), `rpg.ts` (530), `rpg.c` (519). Line counts are from `wc -l`. All four share the same 40-row map literal, which uses in-row `{c*n}` repeats, and the same tables, message strings and screen layout. That keeps the comparison about notation.

Checks I ran: the map's 40 rows each expand to 40 cells and use all 7 cell kinds (a Python expander in `$TMPDIR`, not kept). `rpg.ts` type-checks with `tsc --strict` against a stub `gbhl.d.ts`. `rpg.c` passes `cc -std=c99 -Wall -Wextra -fsyntax-only` against a stub `gbhl.h`; its only complaint is GBDK's customary `void main`. Tick and Rules have no checker.

## Decisions every version shares

These are spec gaps. Each one was resolved the same way in all four files.

- Enemy letters are added only when a kind appears more than once: "SLIME A" and "SLIME B", but a single bat is just "BAT".
- XP thresholds are cumulative totals. The party's stats at level L are base + growth × (L − 1). A level-up also adds the growth to current HP and MP. XP keeps accumulating after level 5.
- FIRE rolls `10 + rand(0, 4)` separately for each living enemy, in slot order. Each hit gets its own message, plus a "… is defeated!" message when it kills.
- HEAL and potions shown in messages report the HP actually restored, after the cap at max HP.
- Several things are checked when the action runs, not when it is chosen. A potion or HEAL aimed at an ally who has gone down shows "Nothing happens." and spends nothing. If two members both picked ITEM with one potion left, the second gets "No potions left!".
- RUN is resolved on the runner's turn in SPD order. Success shows "Got away safely!"; that text is mine, because the spec gives none.
- HERO's MAGIC entry is shown, but A does nothing on it. ITEM with 0 potions also ignores A.
- B on MAGE's command menu reopens HERO's menu with the cursor on HERO's earlier choice. B on the first member's command menu does nothing.
- "Not enough MP." uses the normal message hold (40 frames or A), then returns to the MAGIC menu (R7).
- A tie in SPD goes to the lower combatant id: HERO, MAGE, then enemy slots 0–2. That is "party first, then table order". Two enemies with equal SPD are always the same kind, so their order is slot order.
- Battle messages are one string word-wrapped over 3 rows (see `textbox` below). The spec's own example is 37 characters, and the screen is 20 columns wide.
- Every file assumes that text and background writes are *retained*, and that the runtime queues only tiles that changed. That makes "redraw the battle UI every frame" cheap. common.md doesn't say which way it works (see the end of this file).

---

## Tick

**1. INVENTED (9), CANNOT (0)**

- `table` (with `for row in TABLE`)
- const arrays
- fixed-size array vars (`u8[2]`, also `saved`)
- `str` values: a var, a task parameter, a `fn` result
- `clear(layer=win)`
- `break`
- `blit(art, col, row)`
- `erase(col, row, w, h)`
- `textbox(s, row, rows)`

**2. Where it strained**

- **`await task()` always costs a frame.** The primer says every `await` other than an already-true `await until` waits at least one frame. When I put the arrival logic in `task arrive()`, a held direction walked 17 frames per cell instead of 16. The fix was to inline arrival into the Hero script (lines 234–255) and comment why. That hurts reuse: a subroutine that *sometimes* waits can't be factored out without shifting timing. The primer also says `fn` must be pure, so there is no non-waiting procedure with side effects. A frame-free `proc` (or "await of a task that never waits is free") is the missing construct.
- **`fn` purity versus `rand`.** The FIGHT formula is the natural `fn`, but `rand` advances state, so the roll moved inline into `strike` (line 366). I'm assuming `fn` may *read* globals (`alive`, `atk` read `lvl`, `fk`); the primer doesn't say.
- **`break`** (line 324): the spell submenu is a loop that B leaves. Without `break` it needs a flag variable. Every nested menu wants it.
- **Rendering state versus logic flow.** The logic reads beautifully as a script, but the screen has to be a separate `every frame:` handler (line 454) that reads `menu`, `cur`, `scur`, `turn` and `msg`. So menu state is set imperatively in `choose` and `pick_target` just so the renderer can see it. `pick_target` also reuses `cur`, and `choose` has to restore it on the way back.
- **Strings.** Messages are built with `"{name(a)} attacks! …"`, which needs `name()` to return a string and `say(s: str)` to take one. Both are invented.

**3. Where it was strongest**

- **The battle round is a direct transcription of the spec.** `choose_round` → `for` each actor → `await party_turn(c)` / `await foe_turn(c)` → victory or defeat check. The FIRE loop is `for f … await say(…)`: the message hold *is* the loop's pacing. No other version reads like the rules.
- **Menus with B are a `loop:` plus early returns.** `choose(m, start) -> bool` returns false on B, and the caller steps back a member (`choose_round`, about 10 lines).
- **`say`** is `race: await HOLD --- await A`, exactly the spec's sentence. `suspend others:` is exactly "a modal dialog over the overworld".

**4. Confidence a compiler runs it as written: 3/5.** The control flow is unambiguous. What remains is whether `0..n` excludes its end (I assumed it does), the inventions, and retained-versus-immediate text.

---

## Rules

**1. INVENTED (10), CANNOT (0)**

- `table`
- const arrays
- array vars
- `str` vars and `str`-valued `def`
- `def` (pure expression functions, arguments evaluated once)
- integer-range bindings (`i in 0..2`)
- `clear(layer=win)`
- `blit`
- `erase`
- `textbox`

Nothing was strictly impossible, but several things need workarounds that a reader can't see:

- **Iteration with a variable bound** (skipping dead FIRE targets) is written as the same rule twice, lines 315–316: one copy for each slot it might have to skip.
- **Finding the first living enemy** (`seek_foe`, line 181) is a nested ternary that is only correct because there are at most 3 slots.
- **The weighted encounter pick** (`roll`, line 178) can't loop over the ENCOUNTER table. It indexes rows 0 and 1 by hand. The table exists, but the code doesn't scale with it.

**2. Where it strained**

- **One button press is seen by every rule below the one it fired.** When `pressed.A` moves `phase` from P_CMD to P_FOE, the P_FOE `pressed.A` rule further down sees the same press and fires too. The fix was a `took` flag: reset at the top (line 241), tested and set by every input rule (lines 253–275). That is 25 rules carrying `not took … took = true`.
- **Rule order is semantics, in at least five places**, each needing a comment:
  - Message dismissal must come before every rule that raises a message (lines 238–242), or a message raised by an A press clears itself in the same pass.
  - The "Not enough gold." result rule must sit above the INN rules (line 203), or the INN dialog's stale `r` closes the new dialog.
  - Closing the status menu is listed before opening it (line 214).
  - The two `Commit` rules (line 249) work only in their current order.
  - `P_BURN_ON` is listed before `P_BURN` so the next FIRE hit happens on the same frame.
- **`step(h)` can't sit in more than one condition.** Calling it advances the handle, so its result is cached in `r` by a single rule (line 201). That is a sharp edge the primer doesn't mention.
- **Sequencing is phases.** The battle needs 18 phase constants, plus `back` (where to go after a message), `from` (which menu opened the ally cursor) and `who`/`tgt`/`d`/`n`/`fi`/`li` as cross-frame "locals". Raising a message is a four-effect idiom, `msg = …, hold = HOLD, back = X, phase = P_MSG`, written out 17 times. An `emit Say(X)` would be shorter, but the event fires in a second pass, so the rest of the first pass would still see the old phase.
- **Binding semantics are load-bearing and unspecified.** The SPD argmax (line 282, `who == NONE or key(c) > key(who) => who = c`) only works if conditions are re-evaluated for each binding after earlier bindings' writes. If all bindings are matched first and then fired, it picks the *last* living actor instead. The level-up loop (lines 328–330) relies on the same thing.
- **Status text is redrawn every frame** (line 217). If the drawing were done in the rule that opens the menu, the first binding's `mode = STATUS` would make `mode == FREE` false for the second binding.

**3. Where it was strongest**

- **The data and derived stats.** The `def` lines (168–183) are the most compact statement of the formulas in any of the four files.
- **Rules that really are independent:** per-frame drawing, camera, walking. Movement is three rules, and arrival detection is neat: `e.walk == 0, e.cell != (hx, hy)` fires exactly once per step, with no flag.
- **Victory XP and gold** are binding sums (two rules) with no loop.

**4. Confidence a compiler runs it as written: 2/5.** It depends on three behaviors the primer doesn't define:

- whether conditions are re-evaluated per binding after earlier writes;
- whether a rule's effects run left to right with each write visible to the next;
- whether conditions short-circuit (`rand` sits in conditions).

---

## Elm-TS

**1. INVENTED (9), CANNOT (0)**

- `pad2(n)` (the `{n:02}` spelling)
- `Map(…, { cell: 16 })`
- a template literal passed straight to `v.text`/`v.textbox` compiles to runtime interpolation
- a `const` holding a template fragment, inlined into later calls
- `v.textbox`
- `v.blit`
- `new Array<T>(N)` as the fixed-capacity allocation
- `v.map`'s camera argument shape
- `{ layer: "win" }`

**2. Where it strained**

- **"No strings except literals" collides with "build messages from names and numbers".** The model therefore stores messages as data, `Msg = { kind, a, b, n, n2 }` with 15 kinds (lines 107–110). The view formats each kind in a 15-arm switch (`message`, line 433). Names are picked from literals (`nm` plus `sf`) and joined in the template (line 435). That needs two inventions just to say "SLIME A".
- **Every multi-frame thing is a field plus a check at the top of `update`.** That covers `fx`, `dlg`/`dlgKind`, the message queue with `hold`, `after` (where to go when the queue drains), and `phase`. `world()` (lines 243–280) opens with three "if a handle is running, step it and return" blocks before any gameplay.
- **Action resolution is instantaneous, so messages trail the state.** `partyTurn` applies all of FIRE's damage in one update and queues up to 7 messages. The HP box and enemy art change at the *first* message, not at each hit. R1 (identical messages and numbers) still holds, but the on-screen timing differs from the other three versions. The faithful alternative, applying effects as each message is shown, roughly doubles the state machine.
- **The worst-case queue** is 16 messages: FIRE with 3 kills is 7, the victory message is 1, and up to 8 level-ups. It is sized by hand (`QUEUE = 16`). Get that wrong and you have an overflow that no type catches.
- **Booting.** `restore()` writes the live model, so it can't run in `init`. That needs an extra `"boot"` scene (line 516).

**3. Where it was strongest**

- **Data tables and formulas.** `PARTY` as `{ base: Row, grow: Row }` with `type Stat = "hp" | …` makes `stat(m, i, "atk")` a typed one-liner (line 139). It is the best data-table expression of the four.
- **The menu state machine is explicit and auditable.** `choose()` (line 318) is a `switch (m.menu)` where every B transition is visible on one line: foe → act, ally → `m.from`, spell → act.
- **It is the only version that a checker verified.** `tsc --strict` caught a real bug: `tcur` was used for both the title cursor and the target cursor.

**4. Confidence a compiler runs it as written: 4/5.** Ordinary TypeScript semantics carry most of the meaning. The inventions are all "how does this TS construct lower to the runtime", not "what does this mean".

---

## C

**1. INVENTED (8), CANNOT (0)**

- `sprite_t` (the type that SPRITE declares)
- `map_legend_t` plus `MAP_CELL`
- `blit`
- `erase`
- `textbox`
- `dialog()` with NULL-terminated string arrays
- `clear_win()`
- `text_win()`

**2. Where it strained**

- **Text formatting.** GBDK's `sprintf` has no field widths, so `two()` (line 171) hand-pads `{n:02}`. Every message is a `sprintf` into a shared buffer followed by `say(msg)`, two statements each time. One real bug came from this: `draw_battle` first reused `msg` and overwrote the message being held. It now has its own `line` buffer.
- **`SAVED(type, name, init)` is a macro.** An array initializer `{1, 1}` would split into extra macro arguments, so `party[]` is declared `{0}` and always filled by `new_game()` or `restore()`.
- **Choosing with back-out uses `goto chosen`** (lines 271–296), which is idiomatic GBDK but hard to read. The nested MAGIC loop shows "Not enough MP." and `continue`s.
- **Rendering is a `frame()` helper** (redraw everything, then `wait_vbl()`), which every input loop must remember to call.

**3. Where it was strongest**

- **Blocking control flow reads almost like Tick.** `battle()` (about 25 lines) is the whole round loop. `say()` is 5 lines. Timing is exact by construction, because the overworld reads input right after the 16th `wait_vbl()`.
- **Designated-initializer tables** (`[HERO] = {"HERO", {30, 0, 8, 5, 6}, {6, 0, 2, 2, 1}}`) are compact and checked.
- **No semantic ambiguity:** C is C.

**4. Confidence a compiler runs it as written: 4/5.** It is limited only by the guessed runtime spellings, which are marked.

---

## Focus

### Menus with cursors and B-to-go-back

| | how a menu is spelled | B goes back by… | cost |
|---|---|---|---|
| Tick | a `loop:` that `yield`s, reads presses, `return`s the index or NONE | returning NONE; the caller loops | cheapest; nested menus are nested loops (needs `break`) |
| C | the same as Tick, with `frame()` and `goto` | `break` / `return 0` | as cheap, but noisier |
| Elm | `menu` tag plus cursors in the model; `switch` on the tag | assigning the parent tag (`m.from` for the shared ally menu) | explicit; every back-edge is visible; no nesting |
| Rules | `phase` constant plus a rule per (menu, button) | a rule per back-edge | 25 rules, each needing the `took` guard |

All four reinvented the same three things:

1. A cursor that wraps over n items.
2. A cursor over "living members of a range", which skips dead entries.
3. A stack of menus where B pops one level and A either pushes another menu or commits a value.

**What a dedicated construct would need.** A menu is a value-returning, multi-frame call, like `dialog`. A sketch:

```
let act = await menu(["FIGHT", "MAGIC", "ITEM", "RUN"], at=(1, 7), wrap, disabled=[MAGIC if m != MAGE, ITEM if potions == 0])
let t   = await menu(targets=living(enemies), axis=horizontal, cursor="▼")
```

It would return the index, or `back` on B. Its cursor would be part of the runtime-drawn screen, so the notation never has to expose cursor state to a renderer. Two things matter beyond that:

- **Nesting must compose so that `back` pops one level.** In Tick or C that is ordinary control flow once `menu` exists. In Elm or Rules it would have to be a runtime-held *menu stack* (`push(menu)` / `pop()`), because they can't wait.
- **"Disabled" and "skip dead" should be data, not code.** That is the hand-written `seek` in three files, and the ternary chain in Rules.

### Data tables and formulas

- **C and Elm express the tables natively.** C uses designated initializers; Elm uses `as const` objects, typed by `Stat`. Neither needed an invention.
- **Tick and Rules had to invent `table`.** The invented form, a header row followed by named rows, reads well and becomes constants (`HERO = 0`). Both also needed const arrays (`XP_NEED`) and array vars.
- **Formulas**: Rules' `def` lines are the tersest. Tick's `fn` is fine except that `rand` makes FIGHT's formula impure. Elm's arrow functions are best typed.
- **Table iteration** is where they split. Tick, Elm and C loop over ENCOUNTER. Rules can't, so its `roll` hard-codes row indices.

A table construct should give:

- named rows that become an enum;
- typed columns, including asset references (the `art` column);
- iteration, and lookup by name;
- the spec's "growth row" idiom: `stat(row, col, level) = base + grow × (level − 1)` declared once per table, not rewritten per stat.

### Building messages from names and numbers

- **Tick, Rules and C** format a string at the call site. Tick and Rules do it with invented `str` values; C uses `sprintf` and a buffer.
- **Elm-TS** can't hold a string, so it turned every message into a tagged record and moved the formatting into the view. That is 15 kinds for about 15 sentences.

The real need is a **message template with typed holes**, as a constant: `msg ATTACK = "{a:name} attacks! {t:name} takes {n} damage."`. At runtime a message is then just (template id, args), which is exactly Elm's `Msg`, but declared once and type-checked. That fits a Game Boy (no heap strings) and makes R1's "every message identical" testable by comparing (id, args) tuples. Composite names ("SLIME" + " A") should be a name *function* the template can call. Every version needed word wrap for messages longer than 20 columns (`textbox`); the runtime should provide it.

### The battle round: collect choices, then act in SPD order

- **Tick and C**: a loop of blocking choices, then `while ((c = next_actor()) != NONE)`. The "a target that died earlier is replaced" and "dead members skip their turns" rules fall out of choosing the next actor dynamically (an argmax over living, not-yet-acted combatants), which is equivalent to sorting once.
- **Elm**: one actor per `update` when the queue is empty. That is correct, but results are applied before their messages are shown.
- **Rules**: the argmax is a binding rule that leans on unspecified per-binding re-evaluation. Each action is a chain of phases.

Common to all four: SPD order with ties broken by id became `key(c) = spd(c) × 8 + 7 − c`. That works only because ids are already in tie-break order and there are at most 5 combatants. A notation with a `sort by (−spd, side, index)` over a combined set (party ∪ enemies) would say what the spec says. Tick could then write `for c in sorted(combatants, by=(-spd, id)) where alive(c):`.

### Which notation for the next such game

**Tick.** This game is overwhelmingly sequential and modal:

- step, then maybe a dialog;
- menu, then submenu, then back;
- act, then message, then the next actor.

Tick is the only gbhl notation where that flow is written as flow. Its battle loop and `say` read like the spec, and it has no `took` guard, no phase constants and no message queue. Its costs are fixable in the notation, not inherent:

- add `break`;
- make `await` of a task that didn't wait free, or add a non-waiting `proc`;
- add first-class tables and message templates.

Elm-TS is a close second, and the safer choice *today*: it is type-checked, its tables are the best, and its semantics are unambiguous. But on this game it paid in model fields and kept message timing apart from state. Rules is the wrong shape for a menu-driven RPG: its strengths (independent, simultaneous rules) barely appear here, and its weaknesses (ordering, input consumption, no loops) appear on every screen.

---

## Spec and primer problems found along the way

**Spec numbers that don't add up**

- **The example "SLIME A attacks! HERO takes 7 damage." can't happen.** SLIME FIGHT on HERO is 5×2 − 5 + rand(0, 1) = 5–6 at level 1, and lower after that, because HERO's DEF only grows. Against MAGE at level 1 it is 7–8. The other example, "Won! 7 XP, 5G.", is consistent: SLIME + BAT gives 3 + 4 XP and 2 + 3 G.
- **The example message is 37 characters on a 20-column screen.** Some messages are over 20 characters even after the first sentence, such as "SLIME A takes 35 damage." The spec's "a message line" has to be a wrapped box of at least 3 rows.
- **ATK×2 − DEF can be negative.** For example, a level-5 HERO has DEF 13 against a SLIME's 10. `max(1, …)` covers it, but implementations must compute it signed (i16). The spec doesn't warn.

**Spec ambiguities**

The resolutions are listed under "Decisions every version shares" above. The open questions were:

- the single-enemy name;
- whether XP thresholds are cumulative;
- whether a level-up raises current HP and MP;
- whether FIRE rolls once or once per enemy;
- what happens to a heal or potion aimed at an ally who went down meanwhile;
- whether one potion can be double-booked by two members;
- the RUN success text;
- whether HERO sees MAGIC at all;
- whether "Not enough MP." holds like a battle message;
- whether the inn revives downed members (as written, "restores all HP" does).

**"Enemies are `sprite`s drawn as background tiles"** has no runtime call. All four invented `blit`.

**Primer and common.md gaps**

- **Retained or immediate drawing.** Are `text`/`center` writes retained (written once, persist), or immediate (must be issued every frame, like `sprite`)? Elm's `view` implies immediate; "queued background changes" implies retained. This decides VRAM-budget behavior for every UI.
- **Clearing a layer.** `clear()` has no `layer=` form, so the status window can't be cleared before drawing.
- **Saves.** There is no "is there a valid save?" query that doesn't load it. This works only because NEW GAME resets everything after `restore` has loaded.
- **Ranges.** Tick's `for i in 0..n` doesn't say whether it includes `n`.
- **Rules evaluation order.** Rules doesn't define per-binding re-evaluation, left-to-right effect visibility, short-circuit conditions, or when timers tick relative to rules.
- **Tick's "every `await` waits at least one frame"** silently adds a frame to any task call. That was the 17-frame step bug above.
- **Elm `restore()`.** Elm-TS doesn't say which model `restore()` writes, or whether it can run in `init`.
- **C names.** The C primer names neither the type that `SPRITE()` declares nor the legend table's type, and `SAVED`'s `init` can't be a braced list.
