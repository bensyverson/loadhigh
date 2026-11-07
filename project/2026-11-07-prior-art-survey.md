# Prior-art survey for gbhl

**Date:** 2026-11-07

**How this was produced:** A research subagent did this survey on the web in one session. It read the primary docs, source files and papers linked in each section, and saved its scratch copies outside the repo. It wrote no code. Each claim carries one of three tags:

- **[V]** verified: the agent read it in the linked source during this survey. Quoted snippets are copied exactly.
- **[R]** recalled: from the agent's prior knowledge, not checked this session.
- **[I]** inferred: the agent's own judgment or conclusion.

The working hypothesis under test, from the brief, is a four-layer stack:

1. A DESIGN.md intent doc.
2. A declarative, reactive game model: typed fixed-size state, update rules, per-actor reactive scripts, and a view that maps state to sprites and background.
3. An IR that holds resource allocation and budgets.
4. RGBDS assembly, built with gbcli.

The game model would have a reference interpreter, and the ROM must match it frame for frame.

---

## At a glance

| System | Unit of expression | Ceiling | How it handles hard limits | Escape hatch |
|---|---|---|---|---|
| PuzzleScript | Rewrite rule over grid cells | Turn-based grid games only | It has no limits; runs in a browser | None inside the language |
| VGDL *(added)* | Sprite class, pairwise interaction, termination | Arcade games on a grid, built from a fixed ontology | None | Write new ontology classes in Python or Java |
| Ceptre *(added)* | Multiset-rewrite rule, stage | Simulation and narrative prototypes | None | None |
| Esterel | Signal, `await`, parallel `\|\|`, preemption | Unbounded computation inside a reaction | Finite-state by design | Host-language procedures |
| Céu | Trail (`await`, `par/or`, `spawn`, `pool`) | Same as Esterel | Static memory layout and bounded reactions, both enforced by the compiler | Inline C |
| GB Studio | Event (a JSON command) inside a per-trigger script | One scene type per genre; complex simulation | Per-scene limits shown in the editor | GBVM script, plugins, engine eject (GBDK C) |
| GBDK-2020 | C function | Effectively none | Manual, with tooling help (bankpack, png2asset) | Inline asm |
| ZGB | State and Sprite type, each with START/UPDATE/DESTROY | Effectively none (C) | Auto-banking; sprites removed off-screen | C and asm |
| NESFab *(added)* | `mode`, `fn`, and `vars` groups | General purpose | Compiler allocates banks and overlays RAM by group | `asm fn` |
| batari Basic *(added)* | BASIC line plus a prebuilt display kernel | Limited by the kernel | 26 variables (a–z); documented cycle budget per frame | Custom minikernels in asm |
| Wiz / Millfork | Typed high-level asm | General purpose | Bank sizes declared; overflow is an error | Raw instructions |
| PICO-8 | Lua function plus fixed asset banks | Code is capped at 8192 tokens | The caps are the design | None |
| Bitsy | Room, sprite, item, dialog | Walk-and-talk games | Fixed 16×16 rooms, 8×8 tiles, 3 colors | Community hacks |
| ZZT-OOP | Object program with message labels | Grid action and adventure games | Tiny flag set; one object per cell | None |
| Inform 7 | English assertion plus rule in a rulebook | Text only | Not relevant | Inform 6 inclusions |
| Ink / Yarn | Knot or node, choice, divert | Dialogue only | Not relevant | Host-engine functions and commands |
| Elm / FRP | `Model`, `Msg`, `update`, `view` | General purpose; needs a garbage-collected runtime | None | Ports |
| Statecharts / XState | State, event, transition, hierarchy, parallel regions | Control logic only, no data model | None | Actions written in the host language |

---

## 1. Rule-rewriting languages

### PuzzleScript

**(a) Unit.** A rewrite rule: a bracketed left-hand cell pattern `->` a right-hand pattern. Rules sit in rule groups and run in a fixed per-turn order. [V]

**(b) Snippets.** Quoted from [Rules 101](https://www.puzzlescript.net/Documentation/rules101.html) and [Rules](https://www.puzzlescript.net/Documentation/rules.html): [V]

```
[ > Player | Crate ] -> [ > Player | > Crate ]
late [ Crate | Crate | Crate ] -> [ | | ]
late [ LavaGun | ... | Mortal ] -> [ LavaGun | ... | Corpse ]
random [ no Sheep ] -> [ Sheep ] again
```

That first line is all of Sokoban's push rule. A whole file has eight sections: Prelude, Objects, Legend, Sounds, CollisionLayers, Rules, WinConditions and Levels. [V]

**Semantics.** Each turn has four steps [V]:

1. Mark the player as wanting to move.
2. Apply each rule "as often as it can be".
3. Move.
4. Run the `late` rules.

The compiler expands one written rule into rotated variants and packs them into a rule group. Those variants run to a fixpoint before the next group starts. `STARTLOOP`/`ENDLOOP` nests one more level ([Execution Order](https://www.puzzlescript.net/Documentation/executionorder.html)). [V]

**(c) Ceiling.** The docs list what is hard [V]:

- Counting ("if there are two walls next to the player").
- Extended movement: "You can't attach variables to states - all movements are cleared out at the end of turns … Having an platform character that jumps into 4 tiles into the air, I haven't figured out how to do in an elegant way."
- Real-time play, which is discouraged.

There is no escape hatch inside the language. [V]

**(d) Limits.** None. The fixpoint semantics can loop forever; the docs show a teleport rule that "causes an infinite loop". [V]

**(e) Steal and avoid.** [I]

- **Steal:** relative-direction patterns that the compiler expands into rotations (one rule, four orientations). A turn split into explicit phases (input, rules, movement, late rules). `cancel`, `checkpoint` and `again` as commands. Win conditions as declarations. This is the right notation for a puzzle-genre kernel.
- **Avoid:** fixpoint-until-quiescent rule application as a general mechanism. It has no cycle bound, which on a 4 MHz SM83 means lag frames you cannot predict. If gbhl offers rewrite rules, it must bound the number of passes per tick.

### VGDL: Video Game Description Language *(added: the closest existing "multi-genre declarative arcade spec", built to be run by AI agents)*

**(a) Unit.** A sprite class (inherited from an ontology of preprogrammed behaviors), plus a pairwise interaction rule, plus a termination predicate. [V]

**(b) Snippets.** Quoted from [GVGAI `aliens.txt`](https://raw.githubusercontent.com/GAIGResearch/GVGAI/master/examples/gridphysics/aliens.txt): [V]

```
    SpriteSet
        avatar  > FlakAvatar   stype=sam img=oryx/spaceship1
        alien   > Bomber       stype=bomb   prob=0.01  cooldown=3 speed=0.8
    TerminationSet
        MultiSpriteCounter stype1=portal stype2=alien limit=0 win=True
    InteractionSet
        alien  sam   > killSprite scoreChange=2
        avatar bomb  > killSprite scoreChange=-1
```

The whole of Sokoban is about 20 lines ([`sokoban.txt`](https://raw.githubusercontent.com/GAIGResearch/GVGAI/master/examples/gridphysics/sokoban.txt)), including `box avatar  > bounceForward` and `box wall box  > undoAll`. [V]

**(c) Ceiling.** Its expressiveness is exactly its ontology. The [py-vgdl README](https://github.com/schaul/py-vgdl) says the design splits into "1) a very high-level description … which builds on 2) an ontology of preprogrammed concepts … Programmers extend the possibilities of (1) by writing modules in (2)." [V] There is no per-actor sequential script, so cutscenes, dialogue and multi-phase bosses are awkward. [I]

**(d) Limits.** None. [V]

**(e) Steal and avoid.** [I]

- **Steal:** the explicit split between a declarative layer and a programmer-extended ontology. This is the honest answer to "many genres". Also steal the **InteractionSet**: a pairwise (A, B) → effect collision table is the densest notation for most arcade interactions. Its sprite-type hierarchy maps cleanly to collision groups.
- **Steal (AI angle):** VGDL exists so that general game-playing agents can play games from their description (GVGAI). gbhl's interpreter could host the same thing: bots that check a level is completable, which is fuzzing with a goal.
- **Avoid:** a closed ontology with no sequential scripting.

### Ceptre *(added: linear-logic rules with "stages", the formal cousin of PuzzleScript rule groups)*

**(a) Unit.** A rule `A -o B` that consumes resources and produces new ones, grouped into stages that run to quiescence. [V]

**(b) Snippets.** Quoted from [Martens, AIIDE 2015](https://ojs.aaai.org/index.php/AIIDE/article/view/12784): [V]

```
do/compliment
  : $at C L * $at C' L * $likes C C' -o likes C' C.
stage act = { ... }
qui * stage act -o stage react.
```

**(c–d) Ceiling and limits.** It is nondeterministic by design: rule choice is random unless marked `#interactive`. It has no notion of real time or resources. [V]

**(e) Steal and avoid.** [I]

- **Steal:** stages as a way to name game phases, such as player turn and world reaction. The paper also argues for stepping through runs, random simulated playthroughs and checking properties, which is gbhl's interpreter-as-oracle idea in an earlier form.
- **Avoid:** nondeterminism. gbhl needs a bit-exact, deterministic interpreter.

---

## 2. Synchronous reactive languages

### Esterel

**(a) Unit.** Signals plus `await`, parallel `||`, and preemption (`abort`, `loop … each`). [V]

**(b) Snippet.** ABRO, from [Wikipedia](https://en.wikipedia.org/wiki/Esterel): [V]

```
loop
  [ await A || await B ];
  emit O
each R
```

**(c) Ceiling.** The synchronous hypothesis rules out unbounded computation inside a reaction. Wikipedia lists "Finite-state language" and "Execution time predictable" as advantages. [V]

**(d) Limits.** Determinism and finiteness are built into the semantics. [V]

**Compilation.** Early Esterel compilers built one explicit automaton, which can grow exponentially with the amount of parallelism. Later compilers translate to circuits or equations instead. [R]

**(e) Steal and avoid.** [I]

- **Steal:** preemption as syntax (`each R`, `abort … when`). "Do X until hit" is the most common shape of game logic.
- **Avoid:** compiling to one flat product automaton.

### Céu *(the most directly reusable design in this survey)*

**(a) Unit.** A trail: a line of execution that blocks on `await`. Trails compose with `par/or`, `par/and` and `every`. Abstractions are `code`, instantiated with `spawn`, and bounded `pool[n]`s hold dynamic instances. [V]

**(b) Snippets.** From [ceu-lang.org](http://www.ceu-lang.org/): [V]

```
input int KEY;
par/or do
  every 1s do
    _printf("Hello World!\n");
  end
with
  await KEY;
end
```

Double-click detection in Pingus, from [Sant'Anna, SBGames 2018](https://www.ceu-lang.org/chico/ceu_sbgames18_pre.pdf), Listing 4: [V]

```
loop do
    await but.on_click;
    par/or do
        await 1s;
    with
        await but.on_click;
        break;
    end
end
```

The C++ original used `pressed` and `press_time` state variables spread across three methods. [V]

**Compilation.** From the [TECS 2017 paper](https://www.ceu-lang.org/chico/ceu_tecs17_pre.pdf) §3.2–3.3. [V]

- **Memory:** "memory for blocks in sequence are packed into a union, while blocks in parallel are packed into a struct. Céu reserves a single static block of memory … whose size is the maximum the program uses at any given time."
- **Trails:** the compiler "statically infers the maximum number of trails a program can have at the same time". Each trail is a struct `{evt, lbl, seqno|stk}` of "typically only 3 bytes".
- **Labels:** each `await` splits the code and needs a unique continuation label.
- **Loops:** loops "are statically required to contain at least one await statement in each possible path", so every reaction runs in bounded time.

Céu does not build one flat state machine. It compiles to C with a label per continuation and a static trail table. [V]

**Evidence on games.** In the Pingus rewrite, actions with explicit state machines shrank: Bomber went from 50 to 23 lines, and four state variables became zero. For the other 11 actions, "the reduction in locs is negligible". The paper names four recurring game control-flow patterns [V]:

- finite state machines
- continuation passing
- dispatching hierarchies
- lifespan hierarchies

**(c) Ceiling.** Long computations violate the zero-delay hypothesis and "cannot be directly implemented". [V]

**(d) Limits.** It has the best story in this survey: static memory, bounded reactions, no GC and no stacks for trails. [V] (Embedded targets include Arduino. [V])

**(e) Steal and avoid.** [I]

- **Steal:** essentially the whole control model for per-actor scripts.
  - `await`, `par/or` and `every` for scripts.
  - "Loops must await" as a compile error.
  - The seq→union / par→struct layout rule for WRAM.
  - `pool[n]` for actor slots.
  - Lifespan hierarchy: a scene that ends kills its children.
- **Avoid:** Céu's verbose syntax (the paper concedes it), and the shared-memory C integration that defeats an interpreter oracle.

---

## 3. Game Boy tools

### GB Studio

**(a) Unit.** An event, which is a JSON command, in a script attached to a scene, actor or trigger. The hooks are [V]:

- Scene: On Init, On Player Hit.
- Actor: On Init, On Interact, On Hit, On Update (non-player actors only).
- Trigger: On Enter, On Leave.

Source: [Scripting](https://www.gbstudio.dev/docs/scripting/). Scenes have a **Type** ("Top Down 2D or Platformer"…), which "changes how the scene plays", and plugins can add types ([Scenes](https://www.gbstudio.dev/docs/project-editor/scenes/)). [V]

**(b) Density.** The current project format is one `.gbsres` JSON file per resource, laid out as `project/scenes/<scene>/actors/<actor>.gbsres` (seen in the [repo templates](https://github.com/chrismaltby/gb-studio/tree/develop/appData/templates/gbs2/project/scenes)). [V] Excerpt from `sign_post.gbsres`: [V]

```json
"script": [
  { "id": "7ba26d3c-c1ca-46c8-a4ae-ed0a431b1d03",
    "command": "EVENT_TEXT",
    "args": { "text": "Try to get the ice\nblock to the mark." } },
  { "id": "a50d16e9-2660-4fde-94c2-825e6fe799ee",
    "command": "EVENT_ACTOR_SET_POSITION",
    "args": { "actorId": "27de6d44-f7c0-48df-a952-2c87471bbfd4",
              "x": { "type": "number", "value": 24 }, ... } } ],
"startScript": [], "updateScript": [], "hit1Script": [], ...
```

That is about 1.3 KB for two lines of text and one move. Events are JS modules with a `compile(input, helpers)` function that emits GBVM, for example `eventIfVariableValue.js` maps `"=="` to `.EQ` ([source](https://github.com/chrismaltby/gb-studio/blob/develop/src/lib/events/eventIfVariableValue.js)). [V]

**(c) Ceiling and escape hatches.** Genre comes from the scene type's engine code, not from scripts. Scripts drive the engine; they don't define physics. [I] There are three escape hatches, in increasing power [V]:

1. A **GBVM Script** event, with raw VM ops such as `VM_PUSH_CONST 0 ; Y coord` ([GBVM](https://www.gbstudio.dev/docs/scripting/gbvm/)).
2. **Plugins**: assets, script events, and engine plugins that add scene types ([Plugins](https://www.gbstudio.dev/docs/extending-gbstudio/plugins/)).
3. **Engine Eject**, which copies the GBDK C engine into `assets/engine` to edit ([Engine Eject](https://www.gbstudio.dev/docs/extending-gbstudio/engine-eject/)).

GBVM has threads: `VM_BEGINTHREAD BANK, THREADPROC, HTHREAD, NARGS` "Spawns a thread in a separate context", plus join and kill ([GBVM operations](https://www.gbstudio.dev/docs/scripting/gbvm/gbvm-operations/)). [V]

**(d) Limits.** These are first-class and shown live in the editor ([Scene Limits](https://www.gbstudio.dev/docs/project-editor/scenes/limits)). [V]

- "maximum of 20 actors, and 30 triggers", shown as `A: 0/20 S: 0/96 T: 0/30`.
- VRAM is partitioned per scene: 64 sprite tiles, 128 background tiles, 64 UI tiles and 64 shared (monochrome). Color Only doubles each.
- It warns when more than 10 actors fall inside one 20×18-tile screen area.
- A shared "Common Tileset" fixes glitches on instant scene changes.

**(e) Steal and avoid.** [I]

- **Steal:**
  - Scene as the unit of resource allocation, with a fixed VRAM partition and a live budget bar.
  - Genre as a choice of scene type: an engine kernel plus parameters.
  - Per-actor hook names: init, update, interact, hit.
  - A layered escape-hatch ladder.
  - Script events that compile to a small VM. A VM is also a cheap way to make interpreter and ROM agree.
- **Avoid:** GUI-first JSON with UUID cross-references, which is token-expensive and hard to diff. Also avoid the fixed 20/30 caps that ignore actual cost.

### GBDK-2020

**(a) Unit.** A C function, built with SDCC. [V]

**(b–d) Density and limits.** Its own [coding guidelines](https://gbdk.org/docs/api/docs_coding_guidelines.html) push you away from idiomatic C [V]:

- "Use 8-bit values as much as possible."
- "Global and local static variables are generally more efficient than local non-static variables."
- No floating point; use `fixed`.

Banked calls go through a trampoline. Functions are declared `BANKED`. [V]

**(e) Steal and avoid.** [I]

- **Steal:** nothing at the language level.
- **Know:** gbhl's own model should already be global, static, 8-bit and fixed-point, so C adds nothing over generating asm directly. That supports the brief's choice to go to RGBDS.

### ZGB

**(a) Unit.** A **State** and a **Sprite type**, each a C file with `START()` and `UPDATE()` (and `DESTROY()` for sprites), registered in X-macro tables (`_STATE(...)`, `_SPRITE_DMG(...)`). Source: [README](https://github.com/Zal0/ZGB). [V]

**What ZGB abstracts** [V]:

- The main loop.
- Sprite spawning and lifecycle, including auto-removal off-screen via `lim_x`/`lim_y`.
- Metasprites and animations (`const UINT8 anim_walk[] = {4, 0, 1, 2, 1, 0};`).
- Rectangle colliders.
- Background collision by tile-id lists (`UINT8 collision_tiles[] = {1, 2, 3, 4, 8, 10, 0};`), plus `TranslateSprite`, which "returns the collision tile". It also supports one-way platforms.
- Big-map streaming scroll: maps up to 255 tiles wide, with "GetTileReplacement" spawning sprites from map tiles as rows stream in.
- Auto-banking via bankpack.

**(e) Steal and avoid.** [I]

- **Steal:**
  - Spawning actors from map tiles during scroll, so level data is the actor placement.
  - Collision by tile class, with one-way platforms.
  - Off-screen culling as a declared policy.
  - The State/Sprite-type split, which is the minimal version of "scenes + actor kinds".
- **Avoid:** explicit-state-variable C callbacks, exactly the pattern Céu's Pingus study measures as costlier.

---

## 4. High-level compilers for 8-bit consoles *(added: closest structural analogs to layers 3–4)*

### NESFab *(added: the best existing proof that a compiler can own banking and RAM overlays on an 8-bit console)*

**(a) Unit.** `fn`, `mode` and `vars`/`data` **groups**. [V]

**(b) Snippet.** From the [docs](https://pubby.games/nesfab/doc.html) §12: [V]

```
vars /main_menu
    U cursor_y

vars /game
    U player_x
    U player_y
```

`goto mode bar(...) : preserves /groups` jumps to a mode, discards the call stack, and resets every global not in a preserved group. [V]

**(d) Limits.** Groups exist "To enable the compiler to smartly allocate variables by reusing RAM addresses" and "To facilitate mappers with multiple banks". The compiler "smartly allocates code and data into banks". [V] Other restrictions [V]:

- No division at the language level.
- Only globals are addressable.
- `asm fn` must declare the groups it `employs`.

The site claims better 6502 code than GCC or LLVM; that is the author's claim, not independently checked. [V that it is claimed]

**(e) Steal and avoid.** [I]

- **Steal:**
  - **Modes** as the top-level lifetime scope.
  - Named variable groups that the compiler overlays by liveness.
  - `preserves` on mode transition.
  - Requiring escape-hatch asm to declare what it touches (`employs`). That is how an escape hatch stays compatible with automatic allocation, and with an interpreter oracle.
- **Avoid:** a C-like imperative surface as the *authoring* layer. It is a good IR, not a good spec.

### batari Basic (Atari 2600) *(added: a constrained high-level language built around prebuilt display kernels)*

**(a) Unit.** A BASIC statement. The display is a prebuilt **kernel** that runs when you call `drawscreen`. [V]

**(c–d) Ceiling and limits.** From the [command reference](https://www.randomterrain.com/atari-2600-memories-batari-basic-commands.html) [V]:

- "a kernel is pre-written assembly code that draws each game frame … bB programmers don't write the kernel".
- Variants: a standard kernel with 26 options, plus multisprite and DPC+.
- RAM: "26 bytes are available … as variables a-z", with `dim` for aliases.
- Cycle budget: "the standard kernel has 2710 cycles available in overscan and 1675 cycles available in vblank".
- Advanced users can write "custom minikernels in assembly".

**(e) Steal and avoid.** [I]

- **Steal:** a published per-frame cycle budget for user logic. Genre or display capability chosen as a kernel, with the trade-offs documented.
- **Avoid:** fixed anonymous storage (`a-z`).

### Wiz, Millfork and smaller Game Boy languages

- **Wiz** is typed high-level asm. Banks are declared as `bank name @ address : [type; size];`, and "Exceeding this size limitation is considered an error". Functions pin arguments to registers (`func triple(value : u8 in b) : u8 in a`). It has `inline for` unrolling ([README](https://github.com/wiz-lang/wiz)). [V] **Steal:** declared bank capacities and register-pinned signatures as a model for the IR or asm boundary. [I]
- **Millfork** targets the Game Boy "(experimental)" ([README](https://github.com/KarolS/millfork)). [V]
- **Other Game Boy languages:** yagbas (a Rust-hosted Game Boy language, 2024), lazyboy (a Haskell eDSL that emits RGBASM), rust-gb (Rust via LLVM-CBE and SDCC). [V that they exist, from search results; maturity unchecked] None is a game-level DSL. [I]
- **GBTS** (2025) "transforms TypeScript code into GameBoy-optimized C code, using artificial intelligence", with result caching to cut API cost ([article](https://angelo-lima.fr/en/gbts-typescript-gameboy/)). [V] **Avoid:** an LLM *as* the compiler is nondeterministic and has no oracle. gbhl's LLM should *author* the spec, and a deterministic compiler should translate it. [I]
- **"Pinky" language:** not found in this survey. It may not exist, or may be misremembered. **cc65** is a 6502 C compiler and does not apply to the SM83. [I]

---

## 5. PICO-8: constraints as a feature

**(a) Unit.** A Lua function plus fixed asset banks: sprites, map, sfx and music. [V]

**(b) Spec.** From the [manual](https://www.lexaloffle.com/dl/docs/pico-8_manual.html): [V]

```
Code:    P8 Lua (max 8192 tokens of code)
Sprites: Single bank of 128 8x8 sprites (+128 shared)
Map:     128 x 32 Tilemap (+ 128 x 32 shared)
```

"The harsh limitations of PICO-8 are carefully chosen to be fun to work with, encourage small but expressive designs". The token rule: "Each token is a word … or operator. Pairs of brackets, and strings each count as 1 token. commas, periods, LOCALs, semi-colons, ENDs, and comments are not counted." The token count is always shown. [V]

**Cart format.** A `.p8` is plain text with `__lua__`, `__gfx__`, `__gff__`, `__map__`, `__sfx__` and `__music__` sections. [R] The manual confirms `.p8` "can be edited … directly with a separate text editor". [V]

**(c) Ceiling.** It is general purpose. The token cap is the only real limit.

**(e) Steal and avoid.** [I]

- **Steal:**
  - One plain-text, single-file "cart" mixing code and assets: diffable and LLM-friendly.
  - **A budget metric counted in the author's units and always visible.** Tokens are a proxy the author can act on, unlike bytes.
  - Limits as design guidance for the agent.
- **Avoid:** a budget metric unrelated to real hardware cost. gbhl's budgets must be real (tiles, OAM, cycles).

---

## 6. Tiny vocabularies

### Bitsy

**(a) Unit.** A room, tile, sprite, item or dialog, in one text file. [V]

**(b) Snippet.** Excerpt from [`defaultGameData.bitsy`](https://github.com/le-doux/bitsy/blob/main/dev/resources/defaultGameData.bitsy): [V]

```
SPR a
...
NAME cat
DLG 0
POS 0 8,12

DLG 2
A key! {wvy}What does it open?{wvy}
NAME key dialog
```

Rooms are 16×16 grids of tile ids, tiles are 8×8 1-bit bitmaps, and each palette has 3 colors (all [V] from that file).

**(c) Ceiling.** Walk-and-talk only. [R] There is no real-time behavior; enemies need community "hacks". [R]

**(e) Steal and avoid.** [I]

- **Steal:** a line-oriented text format where art is inline ASCII, names replace UUIDs, and dialog lives next to the thing that speaks it.
- **Avoid:** a vocabulary so small that every genre needs a hack.

### ZZT-OOP

**(a) Unit.** One object program per board object. Execution starts at **message labels** (`:TOUCH`, `:SHOT`, `:BOMBED`…), with `#` commands. [V]

**(b) Snippet.** From the [ZZT-OOP reference](https://apocalyptech.com/games/zzt/manual/langref.html): [V]

```
:TOUCH
#SEND CreatureB:AttackPlayer
#WALK CW FLOW 'Turn clockwise from the direction we're walking in.
#SHOOT SEEK 'fires a bullet toward the player
```

The rest of the vocabulary [V]:

- `#ZAP TOUCH` comments out the first `:TOUCH`, so the next one handles later touches: label rewriting as state.
- `#LOCK` blocks incoming messages, because "conflicts occur when two messages are sent to a program in a short amount of time".
- `#BIND` shares one program across many objects "Rather than creating ten objects with the same program (which would be stored in memory ten times)".
- Flags are global and boolean.

**(e) Steal and avoid.** [I]

- **Steal:** messages between actors (`#SEND obj:label`, `ALL`, `OTHERS`). Built-in event labels as hook names. **`#BIND`, which is actor *kinds* sharing code with per-instance state**, the right memory model for the Game Boy.
- **Avoid:** `#ZAP`-style self-modifying control flow and the lack of `#LOCK`-free atomicity. Céu's synchronous semantics fixes both.

### Inform 7

**(a) Unit.** An English **assertion** that builds the world, plus a **rule** filed in a **rulebook** (before, instead, check, carry out, report, every turn…). [V]

**(b) Snippets.** From [§2.1–2.2](https://ganelson.github.io/inform-website/book/WI_2_2.html): [V]

```
The wood-slatted crate is in the Gazebo. The crate is a container.
Instead of taking the crate, say "It's far too heavy to lift."
```

"Inform is built on a mass of several hundred rules … it could even be said that Inform is that mass of rules." [V]

**(c) Ceiling.** Text interactive fiction only. [V]

**(e) Steal and avoid.** [I]

- **Steal:** **default rules plus author overrides, organized as rulebooks with a fixed order** (check → carry out → report). Each genre kernel in gbhl should ship sensible default behavior that the author overrides by exception. That is where token efficiency comes from: the author writes only the differences.
- **Avoid:** natural-language surface syntax. It is ambiguous, and LLMs hallucinate phrasings that look plausible.

### Ink and Yarn: dialogue sublanguages

**(b) Snippet.** Ink, from [WritingWithInk](https://github.com/inkle/ink/blob/master/Documentation/WritingWithInk.md): [V]

```
=== paragraph_1 ===
You stand by the wall of Analand, sword in hand.
* [Open the gate] -> paragraph_2
* [Smash down the gate] -> paragraph_3
```

Yarn uses `title:` / `---` / `===` node blocks ([docs](https://docs.yarnspinner.dev/write-yarn-scripts/scripting-fundamentals/lines-nodes-and-options)). [V] Both call into the host engine through commands or external functions, and Ink compiles to a JSON runtime format. [R]

**(e) Steal and avoid.** [I]

- **Steal:** dialogue as its own sublanguage, embedded in or referenced from actor scripts, with knots, choices and diverts. It compiles to banked, compressed text plus a small choice VM. The RPG and adventure genres need it.

---

## 7. Architectures: Elm, statecharts, ECS

### Elm architecture and FRP

**(a) Unit.** `Model` / `update` / `view` ("Model — the state of your application; View — a way to turn your state into HTML; Update — a way to update your state based on messages") ([guide](https://guide.elm-lang.org/architecture/)). [V]

**(c–d) Ceiling and limits.** It assumes a garbage-collected runtime that rebuilds an immutable model and diffs a virtual view. [R/I]

**(e) Steal and avoid.** [I]

- **Steal:** the model / update / view separation, and `update` as a pure function of (state, input), which is the definition of a testable oracle.
- **Avoid:** "view is a pure function re-run each frame" for the **background**. See the synthesis.

### Statecharts: Harel, SCXML and XState

**(a) Unit.** A state, event and transition, with hierarchy and parallel regions (Harel 1987; SCXML is the W3C XML form). [R]

**(b) Snippet.** From [Stately docs](https://stately.ai/docs/state-machines-and-statecharts): [V]

```js
const dogMachine = createMachine({
  id: 'dog',
  initial: 'asleep',
  states: {
    asleep: { on: { 'wakes up': 'awake' } },
    awake:  { on: { 'falls asleep': 'asleep' } },
  },
});
```

**(c) Ceiling.** Control logic only; data and timing go into "actions" and "context". [R]

**(e) Steal and avoid.** [I]

- **Steal:** statecharts are the *visual and analyzable* form of what Céu writes as sequential code. A Céu-style script compiles to a hierarchical state machine, so gbhl can *render* one as a statechart for review, coverage and reachability, without making authors write the JSON form.
- **Avoid:** statechart JSON as the authoring surface. It is verbose, and the order of a sequence is implicit in transitions.

### ECS on tiny hardware

There is little primary evidence. The search found no documented ECS for the 6502 or SM83, only fixed-capacity GBA designs. [V that the search found nothing]

The common 8-bit practice is fixed actor *slots* in struct-of-arrays tables indexed by slot. It is close to ECS without the dynamic composition. [R] Céu `pool[n]`, ZZT `#BIND`, GB Studio's 20-actor cap and ZGB's sprite manager all converge on the same shape: **a fixed number of slots per actor kind, with code shared per kind**. [I]

**Steal:** archetype-style static tables, one per actor kind, sized at compile time per scene. **Avoid:** runtime component add and remove. [I]

---

## Synthesis

### Design lessons for gbhl

1. **Define time first: a synchronous tick.** Every successful notation here fixes its time model. PuzzleScript has turn phases, Céu and Esterel have reactions, and batari Basic has a frame budget. gbhl should adopt Céu's rule:
   - One logical tick per input sample.
   - Reactions are bounded.
   - Every loop path must `await`, checked at compile time.
   - Any fixpoint or rewrite iteration has a declared bound.

   This makes cycle cost analyzable at all, and it makes "interpreter equals ROM" well defined. [I, from V sources]

2. **Write per-actor behavior as structured reactive scripts, not explicit state variables.** Céu's Pingus data shows the win is concentrated in state-machine-shaped behavior, which is most of game AI, cutscenes and bosses. The script primitives:
   - `await`, `par/or`, `every`, and `watching`/`abort` for preemption.
   - ZZT-style messages between actors.
   - GB Studio-style hook names.

   These compile to static memory with Céu's rule (sequence → union, parallel → struct, `pool[n]` slots). The same scripts render as statecharts for review. [I]

3. **Make scenes or modes the scope of resource allocation.** This is first-class in GB Studio (per-scene VRAM partition and budget bar), NESFab (modes plus groups overlaid by liveness, `preserves`), ZGB (States) and Céu (union by sequence). The game model must expose this lifetime structure, because the resource layer cannot recover it on its own. [I]

4. **Cover many genres with a kernel library plus one scripting language, not one universal notation.** PuzzleScript, Bitsy and VGDL each hit a hard ceiling from having a single notation. GB Studio, batari Basic and VGDL all solve breadth the same way. GB Studio has scene types, batari Basic has kernels, and VGDL has an ontology that programmers extend. Each kernel provides:
   - Physics and movement.
   - Camera and scroll.
   - Collision classes.
   - Default rules (Inform-style rulebooks overridden by exception).
   - Its own budgets.

   Above the kernels, gbhl has one shared reactive script layer. A declarative **interaction table** handles collisions, as in VGDL's `InteractionSet` and PuzzleScript's rules. **Win and lose conditions are declarations** (TerminationSet, WinConditions). [I]

5. **Show budgets in the author's units, always, and give every layer an escape hatch.** Examples of always-visible budgets: PICO-8's token count, GB Studio's `A: 0/20 S: 0/96 T: 0/30`, and Wiz's bank-overflow error. The interpreter should report the same budgets the compiler enforces, so an agent sees "OAM 38/40, line 7 has 11 sprites" before compiling.

   Escape hatches should follow a ladder: GBVM op → script plugin → engine eject. Each hatch must declare what it touches (NESFab's `employs`), or allocation and the oracle both break. [I]

6. **Use a text-first, name-addressed, single-file format.** Bitsy, PICO-8 `.p8` and VGDL are dense and diffable. GB Studio's per-resource JSON with UUID cross-references spends about 1.3 KB on two lines of dialogue. For LLM authoring, the format *is* the token cost. Never use an LLM as the compiler (GBTS); the LLM authors, and a deterministic toolchain translates. [I]

### Ideas the hypothesis is missing

- **Scenes or modes as a first-class scope.** The stack names state, rules, scripts and view, but no lifetime structure. Without it, layer 3 has nothing to overlay by. (Lesson 3.)
- **Genre kernels or an ontology** as an explicit layer between the model and the IR. (Lesson 4.)
- **Interaction tables and declarative win/lose conditions** as their own units, separate from per-actor scripts.
- **Goal-directed bots on the interpreter**, in the style of GVGAI and Ceptre: "every level is completable", "no softlock reachable". These would run alongside random fuzzing, using the declared win condition as the goal.
- **A dialogue sublanguage** (Ink or Yarn style) with banked, compressed text.
- **Fully specified arithmetic and randomness**: integer widths, wraparound, fixed point, the PRNG algorithm and its seed. Without these, "matches frame for frame" can't hold. (GBDK's no-floating-point rule shows the target is integer-only anyway.)
- **A statechart rendering** of scripts, for review and coverage.

### What in the brief is wrong

1. **"The view maps state → sprites/background" as a pure function does not fit the Game Boy background.** Sprites can be redrawn every frame (shadow OAM plus DMA [R]). The background, though, is a persistent tilemap in VRAM, and only a few dozen bytes can be written per VBlank. [R] ZGB streams rows and columns as the camera moves. GB Studio needs a shared tileset to avoid glitches on instant scene changes. [V]

   So the view must have two modes. Sprites can be an immediate-mode function of state. The background must be retained: changes are **deltas** (tile writes) with a budget per VBlank, and the model needs operations like "set tile", "scroll" and "load scene". The Elm-style pure view is right for sprites and wrong for the background.

2. **"The compiled ROM must match the interpreter frame for frame" is the wrong equivalence.** The ROM can lag: a tick that overruns its cycle budget spans two frames. The hardware also drops sprites beyond 10 per line. [V Pan Docs] An interpreter that ignores both will report false mismatches. The interpreter has to model those effects instead, which is a much bigger job.

   The right oracle, by Céu's synchronous hypothesis, is **equality of the logical game state at each tick boundary**, given the same input sequence. Pixel and frame equality would be a separate, weaker check covering the view layer. Lag and sprite dropout should be **budget violations** that the interpreter flags, not things it simulates.

3. **"Céu/Esterel ticks compile to state machines" is only half right.** Esterel's early approach did build a flat automaton, which grows exponentially with parallelism. [R] Céu does **not** build one machine. It compiles to code segments, one per continuation label, plus a static table of trail records (about 3 bytes each) and a static memory block laid out as unions for sequence and structs for parallel blocks. [V TECS 2017] gbhl should copy Céu's scheme, not a product automaton. A statechart can still be produced for *review* (lesson 2).

4. **The layer stack treats resource allocation (layer 3) as separate from the model (layer 2).** The prior art says allocation is *driven by* the model's lifetime structure: NESFab groups and modes, Céu's sequence and parallel blocks, GB Studio's scenes. If the model does not expose that structure, the IR cannot rediscover it.

   Also, cycles cannot be a static budget alone. Céu and Esterel can only *bound* a reaction, not price it. Batari Basic publishes measured budgets. gbhl should both estimate cycles statically and **measure** them with gbcli's cycle profiler.

5. **One language covering every genre is a premise the prior art contradicts** in its strong form. Single-notation systems always hit a ceiling. Multi-genre systems all add a kernel or ontology layer that programmers extend. The goal is reachable, but only with that layer made explicit. (Lesson 4.)

6. **Smaller items in the brief:**
   - GB Studio's format is no longer one project JSON. It is one `.gbsres` file per resource (scene, actor, trigger, palette) next to a `project.gbsproj`. [V repo tree]
   - "Pinky" could not be found and may not exist. [V that search found nothing]
   - "cc65-adjacent DSLs" target the 6502, not the SM83, so they carry ideas but no tooling for gbhl. [I]

### Not verified, to check before relying on

- Esterel's automaton blowup and its move to circuit compilation. [R]
- The PICO-8 `.p8` section names. [R]
- Ink compiling to JSON. [R]
- The limits of Bitsy's real-time behavior. [R]
- Harel and SCXML details. [R]
- Shadow-OAM DMA practice and the exact VBlank VRAM write budget on the Game Boy. [R] Measure these with gbcli rather than trusting the figure.
- NESFab's performance claim (the author's own).
- Maturity of yagbas, lazyboy and rust-gb.
- The 8-bit "fixed slots, struct-of-arrays" practice. [R]
