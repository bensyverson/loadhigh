# Backlog

Work decided against, parked rather than dropped in silence. Nothing here is scheduled or blocking — active work lives in `job`. Read it before proposing something that sounds novel; it may already have been weighed and parked.

- **One dated H2 per item:** what it is, why it's parked, and *what would un-park it*.
- **Delete an item when it lands, or when it stops being plausible.** A long list is one nobody reads.
- **Something parked that turns out to be needed becomes a task in `job`** — move it, don't work it from here.

Format: one dated H2 per entry, a headline, then what it is, why it's parked, and the trigger that would revive it.

---

## 2026-11-07 — A web-based LoadHigh editor and player

> **Update, 2026-11-16 (rulings ▸ Ninety-seventh round 3):** Ben named the interpreter matching the ROM exactly as the path to running games in the browser without the emulator; the interpreter keeps the core crates' portability for it. Still parked until edition 1 builds.

> **Correction, 2026-11-09:** "Neither RGBDS nor SameBoy runs in the browser" below is wrong. gbcli's web spike (`../gbcli`, branch `spike/web`, `project/2026-11-09-web-spike-findings.md`) ran SameBoy and gbcli's handler in a browser byte-identically to native, and built RGBDS's three tools to wasm; rgbgfx is untried. The larger vision this entry narrowed is now recorded in [2026-11-09-web-environment-vision.md](2026-11-09-web-environment-vision.md), which supersedes the scope here. Still parked: nothing is scheduled before edition 1's interpreter exists.

**What:** a browser app that edits a LoadHigh game and plays it, with the parser, type checker and interpreter compiled to WASM and drawing into a canvas, and that exports the project as files to build with `ldh build` in the terminal. Ben raised a full web IDE on 2026-11-07, then narrowed it: "even a LoadHigh editor & player is probably enough." Neither RGBDS nor SameBoy runs in the browser. The oracle is what makes the player trustworthy: it shows the logic and drawing the ROM will, but not hardware timing (lag frames, cycle budgets), which still comes from `ldh build` and gbcli. **The one real dependency:** the player needs tile data, and art conversion today goes through RGBDS's `rgbgfx` inside gbcli, so the player needs its own small 2-bit image converter (about the PNG codec deferred with `.pix`). The full IDE described below remains a later step. **Why parked:** nothing is implemented yet, and edition 1 must first prove the language end to end. **What keeps the door open now:** LoadHigh's core crates (syntax, types, interpreter, lowering, asm emission) do no I/O, spawn no processes, and assume no threads or wall clock, so they can compile to `wasm32`; the interpreter hands out a 160×144 framebuffer instead of drawing. gbcli's non-portable parts are the RGBDS subprocesses (`gbcli-build`) and the on-disk session bundle (`gbcli-bundle`); SameBoy is vendored C behind the `gbcli-core` trait. **Paths, cheapest first:** a desktop app with a web UI (Tauri) over the native crates; a browser UI talking to gbcli's server; a fully in-browser build with the interpreter in WASM first (instant play without RGBDS or an emulator), then SameBoy and RGBDS compiled to WASM [I: both are portable C/C++; recalled, not checked, that RGBDS has run in a browser before]. **Un-park when:** the conviction review rules go and edition 1's interpreter exists, or Ben asks for a prototype sooner.

## 2026-11-07 — Language editions and `ldh fix --edition` migrations

**What:** a frozen grammar-plus-semantics per edition and a Go-fix-style migration table that rewrites a game to the next edition. **Why parked:** edition 1 is the only edition; `game { edition: 1 }` is still required so the field exists (design ▸ [08-diagnostics.md](design/08-diagnostics.md) ▸ fix). Ruled in [2026-11-07-rulings-design-review.md](2026-11-07-rulings-design-review.md) ▸ 3. **Un-park when:** a change to the language would break a shipped game.

## 2026-11-07 — `ldh undo`

**What:** revert the last `fix`/`fmt` for an identity from the append-only event log's stored diffs. **Why parked:** `git` does this for every agent that uses it, and the log (`.ldh/events.jsonl`) is kept so the verb is additive. Ruled (rulings ▸ 3). **Un-park when:** an agent loop without version control needs it.

## 2026-11-07 — `ldh fuzz`

**What:** random inputs on the interpreter reporting debug checks, lag, unreached scenes and handlers, with a `--keys-file` reproducer per finding. **Why parked:** it needs the interpreter and the test runner first, and edition 1's three games are small enough for written tests. Ruled (rulings ▸ 3). **Un-park when:** the oracle finds a class of bug that scripted tests missed twice.

## 2026-11-07 — `.pix` text art and its PNG codec

**What:** a one-character-per-pixel text format for sprites, tiles and fonts, round-tripping with PNG through `ldh assets export/import`, with a hand-written 2-bit PNG codec (design open question 3), so an agent can draw and diff art as text. **Why parked:** edition 1 authors art as PNG written by hand or by script (design ▸ [09-assets.md](design/09-assets.md)); the codec was ~300 lines and the authoring question (risk R10, spike S10) was unproven. Ruled (rulings ▸ 3, open questions 3 and 13). **Un-park when:** an agent is blocked by having to script a PNG for a sprite, or a human wants art diffs in review; then S10 (three agents draw a 16×16 hero, a 4-tile set and a map; a blind rater compares each frame with a placeholder box and a GB Studio stock sprite; PASS ≥ 50% preferred over the box and the run reads as motion for 2 of 3) runs first.

## 2026-11-07 — `asm … cycles <= N` verification

**What:** `ldh measure --asm` checks each asm item's declared cycle bound with gbcli's profiler and fails the build on a violation. **Why parked:** no edition-1 game has an asm item; the effect parses and is recorded so the check is additive (design ▸ [06-compilation.md](design/06-compilation.md) ▸ asm). Ruled (rulings ▸ 3). **Un-park when:** the first `asm` hatch lands in a kernel after an S7 FAIL.

## 2026-11-07 — Link play (lockstep serial)

**What:** 04 §10's lockstep model made real: the wire protocol (roles decided by a handshake on Start, framing with an ack byte, retry, timeout), stall rules (pause and `cut` must propagate or be forbidden in a linked scene), a two-unit test form `test T6 linked { unit 1 { … } unit 2 { … } }`, D-LINK-TWICE as a conservative static check, and spike S9 (two linked units exchanging one byte per tick for 3,600 ticks with injected delays; PASS: equal state on both sides at every tick, delays appear as lag never as different state). **Why parked:** gbcli cannot run two linked machines today [V `crates/protocol/src/request.rs` ▸ `Op`], so link cannot be oracled; the blocks game's T6 waits with it. Ruled (rulings ▸ 4; review F13). **Un-park when:** a gbcli leaf for two linked machines lands.

## 2026-11-07 — `both` (DMG + GBC) builds and spec A6

**What:** one ROM that selects DMG or GBC code paths at boot, GBC palettes applied, VRAM bank 1 and attribute maps allocated. **Why parked:** edition 1 is DMG only; palettes are declared and validated data so a GBC build is additive; the only reference game that needs it (top-down, A6) is outside the proof slice. Ruled (rulings ▸ 5, open question 6; review F23). **Un-park when:** the top-down game un-parks.

## 2026-11-07 — Style lints (L-SATURATE-SCORE and kin)

**What:** lints that suggest an idiom rather than flag a defect: `+=` on a `u32` named `*score*` without `+|=`, and similar. **Why parked:** edition 1's lint catalog is the defect lints grounded in bake-off mistakes; style lints need the formatter and a corpus to calibrate against. Ruled (rulings ▸ 3). **Un-park when:** S6's inventions show a recurring idiom worth nudging.

## 2026-11-20 — L-MAGIC-NUMBER (a numeric literal written three times in a file)

**What:** the lint `144 appears 3 times in play.ldh (:12, :40, :71)`, remedy `name it once: let SCREEN_H: u8 = 144`: a literal other than 0 and 1 spelled alike three or more times in one file's actor, scene and callable bodies (08, Revision 1150 has the row's history; built and then removed in ldh-lint, leaf `bFbVNK`). **Why parked:** game geometry repeats the same numbers (24, 32, tile and screen sizes, text coordinates), and no rule over the number alone separates them from magic: it flooded music.ldh and the sample games with findings the author could not act on. Ruled out (rulings ▸ Hundred-twenty-second round 8). **Un-park when:** a corpus calibrates a rule that tells a named quantity from a coordinate, such as a literal that sits beside a name for the same quantity elsewhere in the file, or the formatter and a style-lint pass exist to carry it with the other style lints.

## 2026-11-07 — `ldh measure` reconciliation against the static estimate

**What:** one report that shows gbcli's measured cycles beside `ldh budget`'s static estimate per block, with each delta explained. **Why parked:** until spike S5 says the static model is within 25% it is not worth reconciling; `measure` alone (gbcli's profile attributed to source statements) is in edition 1. Ruled (rulings ▸ 3). **Un-park when:** S5 passes.

## 2026-11-07 — `ldh play` for humans

**What:** a window or terminal renderer so a person can play the interpreter's output without building a ROM. **Why parked:** humans play the ROM in SameBoy after `ldh build`; the agent loop is `run --shot` and gbcli. Ruled (rulings ▸ open question 4). **Un-park when:** the web IDE entry above un-parks (the framebuffer the interpreter already hands out is the renderer's input), or a person asks for it twice.

## 2026-11-07 — A tick divisor (`tick every 2 frames`)

**What:** a declared ratio of frames per tick for a game whose logic needs more than one frame. **Why parked:** no reference game needs it; edition 1 is one tick per frame and a game that needs two frames writes `yield` twice. Ruled (rulings ▸ open question 9). **Un-park when:** S7 shows a target game over budget that halving the tick rate would fix.

## 2026-11-07 — A tree-sitter grammar

**What:** a tree-sitter grammar for LoadHigh, for editor highlighting and structural navigation. **Why parked:** the executable grammar is Lark (`scripts/ldh.lark`), chosen because it reads like EBNF, parses ambiguous drafts and reports LALR conflicts; tree-sitter would need a hand-written C scanner for newline termination. Ruled (rulings ▸ Tooling). **Un-park when:** people edit LoadHigh in editors often enough to want highlighting, after edition 1 ships.

> **Correction (2026-11-12):** the Lark grammar was retired (rulings ▸ Fifty-seventh round 1); the normative grammar is now the Rust parser, `crates/ldh-syntax`, which a tree-sitter grammar would have to match instead.

## 2026-11-07 — An LIR-level evaluator for oracle bisection

**What:** a small evaluator over LIR used only to localize a divergence between the typed-AST interpreter and the ROM (which side of the lowering is wrong). **Why parked:** ruled (rulings ▸ 1): the interpreter runs the typed source; an LIR aid comes only if mismatches prove hard to localize. **Un-park when:** S0 or S2 reports a divergence that took more than a session to localize (risk R20).

## 2026-11-07 — 16-bit positions per kind

**What:** a `pos16` option (8.8 screen-space positions) for one-screen kinds whose integer part fits 8 bits, saving a byte per axis and a cycle class per add and compare. **Why parked:** edition 1 keeps `px` (16.8) everywhere for one number model; the shmup's 50-odd collision pairs per tick are the case that would pay. **Un-park when:** S7's per-pair figure at 24 bits shows the shmup scene over budget. **Ruled 2026-11-10 (rulings ▸ Thirty-fourth round 6, question 67 (c)): measure first**, when the backend can run the shmup kernel, and design the opt-in only if the measurement agrees with the estimate (110% of a frame at 24 bits, 05-kernel-shmup.md ▸ Cost, ±40%); noted here 2026-11-22 by leaf `k4N9jX`.

## 2026-11-07 — `menu targets` over actors (a protocol set)

**What:** `menu targets Targetable` building a menu from the live actors conforming to a protocol with `name: text` and `hp: u8`, returning the chosen actor as a `Targetable?`. **Why parked:** revision 1 gave `menu targets` two result types (an index for an array, a `Kind?` for a pool; design check C3); Revision 2 kept one, `Choice { Pick(index: u8), Back }`, over an array of records, which is what the RPG's foes are. A protocol set has no stable index for `Pick`, so the actor form needs its own result shape. No reference game targets actors by menu. **Un-park when:** a game needs to pick a live actor from a menu; then `Pick` gains an actor payload or `menu targets` over a protocol returns `Targetable?` directly.

## 2026-11-07 — Pool-typed parameters and the shmup's pattern tasks

> **Un-parked 2026-11-09** (rulings ▸ Twenty-eighth round 6): pool parameters are accepted, stated in design 03 ▸ Pool parameters, and the pattern tasks are designed in `project/design/05-kernel-shmup.md`. Kept here as history.

What: `std.shmup.spread(from, n, speed)` and `aimed(from, to, speed)`, which need a pool-typed parameter (`into: pool Shot`) so a library task can spawn the author's bullet kind. Why parked: the shmup is not an edition-1 game, no edition-1 kernel needs kind or pool parameters, and the author's own `fire_aimed` is three lines with `aim` (S4 G40; rulings ▸ Sixth round 4). Un-park: the shmup joins an edition, or a second kernel needs to spawn into the author's pool.

## 2026-11-07 — `show map m`: swapping a scene's map at run time

What: a statement that changes the map a scene shows. Why parked: edition 1 declares one static `map` per scene so budgets, spawns and window checks stay static (rulings ▸ Sixth round 1). Un-park: a game needs a mid-scene map swap that a `goto` can't express.

## 2026-11-07 — `@` attributes for declaration modifiers

What: Swift-style attributes for the words that *modify* a declaration, such as `@saved var best: u16` for `saved var`, `@allowTear scene Play` for `scene Play allow tear`, and perhaps a map's `ram`/`double`. Scene declarations (`map well`, `hud bottom 2`) stay keyword phrases, since they declare rather than modify, and Swift's `@` never stands alone. Why parked: the current modifier set is small and closed, and changing surface mid-spike spends S4's overturn budget without evidence. Un-park: S6 shows agents misreading scene declarations as statements, or misplacing modifiers like `saved`.

## 2026-11-07 — Lazy dirty-cell catch-up for `double` maps

What: instead of queuing "twins" (a copy of each redraw into the other buffer, behind the flip), keep one dirty bitmap per physical map (about 23 bytes for a 10 × 18 well), mark both on `set`, and at each `commit` write the hidden map's dirty cells, folding the catch-up into the next redraw. Proposed by the Fable breaker of the double-flip recommendation ([rec](2026-11-07-rec-double-flip.md) ▸ The lazy dirty-cell catch-up). Why parked: the tick-locked drain (04 §7, Revision 3) already fixes the interpreter/ROM disagreement whatever the catch-up; the lazy form needs a RAM copy of a `double` map for any second redraw and replaces twins, which S3 proved by mutation. It would roughly halve redraw traffic in the blocks well (estimate) and cut S3(b) run 3's flip lag from 3 ticks to 2. Un-park: when blocks (or another repeated-redraw game) is un-parked, or when a game's flip lag is visible.

## 2026-11-08 — An NES target, and the rest of the audit's prose moves

What: a second target (ca65 backend, an NES asset converter, Mesen as the oracle's hardware side), plus the portability audit's remaining R0 prose moves outside 04: Game Boy figures and mechanisms (screen size, OAM limits, WRAM, B and E, palette rounding, the window split) restated as "the target's" in 01/03/08/09 and moved into 05/06 ([audit](2026-11-07-portability-audit.md) ▸ For Ben). Why parked: no port is planned (rulings ▸ Eighth round); twelfth round 20 already made the word changes and the 04 rewording that would be costly once code and games exist, and the target seam (06/07/09, `--target`) is in place. The rest changes no word. Un-park: a decision to build a second target, or edition 1's front end shipping and the docs being reorganized anyway.

## 2026-11-08 — Per-frame durations, and phase offsets (superseded by twelfth round 26), for `animtiles`

What: a duration per frame of a background tile animation, `animtiles fire (fire1 8, fire2 4)`, in place of one `every N` for the whole cycle; and, with it or alone, a start offset (`every 12 at 6`) so two declarations need not step on the same tick. Why parked: edition 1's `animtiles` has one rate per declaration (04 §7 ▸ Background tile animation, 2026-11-08), which covers the case Ben named (a fast waterfall beside a slower fire, two declarations at two rates), and a repeated frame name already holds a frame longer (`(fire1, fire1, fire2) every 4` is 8 ticks then 4), at the cost of one ROM copy of the repeated frame's pixels and no write on the repeat; GB Studio has no per-frame timing either (it advances one frame per script call). Durations need a grammar change and make the step schedule irregular. Offsets would lower the worst tick: today every declaration counts from scene start, so all of a scene's declarations step together at a common multiple of their rates and the budget charges them at once, which is where three `cell 16` animations (3 × 69 = 207) exceed B = 170. Un-park: a game wants a hold that repetition makes long-winded (a blink lit 60 ticks and dark 4), S6's INVENTED log shows agents writing durations, or a scene's animations exceed B together (D-ANIMTILES-OVER-BUDGET) when spread out they would fit. Logged under twelfth round 24's instruction to record where the engine constricts a game.

> **Revision 6 (2026-11-08, twelfth round 26): the phase-offset half is superseded.** The compiler now staggers separate declarations itself, with offsets fixed by declaration order under one rule both executors share (04 §7 ▸ Background tile animation ▸ *Rate and offset*), and the budget charges each tick's actual steps, so three `cell 16` animations at rates with a common factor no longer coincide (three every-16s: worst tick 69, not 207). Author-written offsets (`every 12 at 6`) are not planned; what the automatic rule cannot spread (rates with no common factor, more declarations than a factor has classes, an order the greedy rule handles badly) is listed there, and a reorder is the author's lever. The **per-frame-duration half stays parked** as written above, with its un-park conditions; the offsets' un-park condition ("exceed B together when spread out they would fit") is now answered by the stagger.

> **Revision 7 (2026-11-08, thirteenth round 2): offsets are numbered in rate order, not declaration order**, smallest rate first and source order breaking ties, so the source-order case above (every 4, every 4, every 2) now fits and a reorder is no longer a lever. What the rule still cannot spread is rates with no common factor, more declarations than a factor has classes, and a greedy choice that an exact search would beat (every 4, every 4, every 6: 04 §7 ▸ *The stagger, worked*, (c)); for those the author's lever is a rate. Author-written offsets stay unplanned; they would un-park if a game hits that residue and no rate change fits its look.

## 2026-11-08 — A `Blocking` actor that `push` can also move

What: let one kind both block a grid move and be moved by `std.grid`'s `push` (a pushable NPC, or two heroes who block each other), which today's exclusivity rule forbids: `push` walks `Blocking` beside its mover, so the two sets of kinds must be disjoint (05 ▸ std.grid ▸ typing notes; rulings ▸ Twelfth round 13, 24). Lifting it means a finer exclusivity rule (excluding the mover's own slot from a protocol walk) or a `push` that takes the blocking test as a caller-supplied `fn`. Why parked: no edition-1 game has such a kind, and the finer rule is a change to 03's core check. Un-park: a game (or S6's CANNOT log) needs a pushable NPC or mutually blocking movers. Logged under ruling 24's instruction to record each place the engine constricts what a game can do.

## 2026-11-09 — Variable-width fonts

> **Un-parked 2026-11-09** by the go (rulings ▸ Twentieth round 4) and specified the same day as Revision 12 of the design parts (leaf `vSBc4M`; 04 §7 ▸ Fonts in text, 09 ▸ Fonts). The source is now gbcli's `.yaff` font kind, not the PNG grid or `.pixels` blocks named below. Kept here as history.

**What:** fonts declared `fixed` or `variable`, with gbcli's font asset kind (`assets/fonts/`, PNG grid or `.pixels` glyph blocks) as the source. Variable-width text is a waiting statement, drawn at a tick count per letter or at max (a static per-scene share of the write budget, k tiles per tick); the checker refuses a variable font in a HUD, a template hole or `text` where waiting is illegal. Ruled in [2026-11-07-rulings-design-review.md](2026-11-07-rulings-design-review.md) ▸ Seventeenth round; the reasoning, the costs and the open details (whether animations freeze, the message box's tile budget, spelling) are in [2026-11-09-pixel-fonts-response.md](2026-11-09-pixel-fonts-response.md). **Why parked:** edition 1's corpus never needed it, and it amends design parts 03, 04, 05, 08 and 09 after the spikes. Ben placed it after the conviction review. **Un-park when:** the conviction review rules go, or gbcli's font kind lands and LoadHigh adopts its asset format, whichever comes first.

## 2026-11-09 — Does `ldh help` cut invented names? (S12)

What: an S6-style test with two arms, the primer alone and the primer plus `ldh help` (written as a command on its own line), counting invented names at the first `ldh check` (the S4 measure: a name no design part or `std` declares). The proposed bar: the help arm invents at least 50% fewer names, or the gaps it finds go into the primer (07 ▸ Documentation layers). Why parked: Ben declined it as a gate for the help layer (rulings ▸ Twenty-sixth round 1): "Let's save that criterion for future game design tests." Un-park: the next game-design test that gives subjects `ldh help`, which can use this measure and bar.

## 2026-11-09 — Palette animation: `flash` and `animpal` over a layer model

What: the proposal in `project/2026-11-09-palette-animation-proposal.md` (leaf `jWGuTD`): a four-layer palette model (base, `animpal`, `flash`, `fade`, with `fade` restated in it), a non-waiting one-shot `flash (lit 2, none 3, lit 1)` over the background and both sprite palettes (a DMG lightning strike), `animpal bg (…) every N` as a looping scene setting (shimmering water), D-ANIMPAL-TWICE and D-BG-PAL-ANIMATED, and the effective palettes in the oracle's compared state. Until then, `bg.pal = NAME` from a task covers a background-only loop or flash by hand. Why parked: Ben, 2026-11-09 (rulings ▸ Twenty-sixth round 7): "we can backlog it for now, but I don't want to forget about it." No edition-1 spec game needs it. Un-park: a game that wants a flash over sprites or a looping palette, or the next design round after `bg.pal` lands (leaf `MtMvWz`). The proposal's three questions (which option, whether `flash` waits, the compared state) are still open.

## 2026-11-09 — A full-screen canvas

What: a canvas of 20 × 18 tiles, the whole screen. Why parked: that is 360 tiles and the background reaches 256 tile slots at a time, so it needs the tile-data area switched partway down the frame, a raster effect the canvas design does not include (`project/design/05-kernel-draw.md` ▸ The limits, DG-4). What would un-park it: a program that needs more than 256 canvas and background tiles on screen at once, such as a full-screen wireframe view.

## 2026-11-10 — Hexadecimal in a text template (`{n:x}`, `{n:02x}`)

Open question 76 asked for hex formats in templates because the first music example was a hex tracker. Ben ruled the tracker out (rulings ▸ Thirty-fourth round 10) and no other designed program shows a byte in hex, so the question was withdrawn. A 16-row table of digit texts works today. **Un-park when** a program in the design has to show hex: a level editor, a memory viewer, a debug overlay.

## 2026-11-10 — The hex tracker's song model: phrases, song rows, per-step commands, grooves

The first version of `05-kernel-sequencer.md` (commit `09ab673`, when it was `05-kernel-tracker.md`) had a song of rows naming a 16-step phrase for each track, a 15-instrument list, per-step commands (arp, slide, vib, chop, vol, hop, groove) and editor helpers that drew steps in hex. Revision 2 replaced it with patterns of scale-degree notes for the band-of-creatures app. Phrases reused across rows were the compact way to write a long song. **Un-park when** the music app gains a song view that chains patterns and its eight patterns prove too few, or a second program wants a tracker.

> **2026-11-14 (leaf `V0CEwC`):** chaining phrases into a song no longer needs the kernel. Since 05-kernel-sequencer.md Revision 39 the program chooses which part plays at each bar, and 05 ▸ Two programs, the waltz, plays three bars in an eight-bar order. What stays parked is the music app's song view and the hex tracker's per-step commands.

## 2026-11-10 — Color for the music app's creatures

The roster is Ben's daughter's stuffed animals (rulings ▸ Thirty-sixth round 33), and several are known by their color: a hot pink otter, a light-pink bunny, a yellow sun, a pink alien. The app is designed in the DMG's four shades, which cannot show that. Ben held it (round 34). **Un-park when** `ldh` supports the Game Boy Color target; then the creatures get palettes, and S12's sprite arithmetic changes with them (a GBC sprite has eight palettes of three colors).

## 2026-11-10 — One `animtiles` frame as the source of several declarations

What: letting a frame after the base be a pixel source for more than one `animtiles` declaration, so two torches can flicker out of phase from one strip of art. Why parked: today a frame may be named by one declaration only (D-ANIMTILES-FRAME-PLACED), so a second phase means drawing the frames again under other names, which works; no game has needed it (`project/design/05-kernel-rogue.md` ▸ Tile animation, limit 1; filed 2026-11-22 by leaf `ETnBkt`). What would un-park it: a game that wants one piece of art animated at two phases or rates.

## 2026-11-10 — Skipping unchanged tiles in a `cell 16` animation step

What: an `animtiles` step on a `cell 16` kind that writes only the tiles that differ from the frame before, cutting a torch's step from 69 to about 37 charged bytes. Why parked: it changes write charges, which are semantics (04 §7), so it is an edition-level change, and no scene's animations crowd B yet (`project/design/05-kernel-rogue.md` ▸ Tile animation, limit 2; filed 2026-11-22 by leaf `ETnBkt`). What would un-park it: a scene whose animations crowd the write budget B.

## 2026-11-10 — `cut wipe NAME N { … }`, sugar over a `show` band

What: a statement that runs a named wipe pattern over N ticks around a body, as `cut fade N` does a fade, written over the `show` raster target. Why parked: a wipe is three things the author already writes (a veil `var`, a `show` band, a loop that moves the veil), and Thirty-fourth round 2 ruled the target, not the sugar (`project/design/05-kernel-rogue.md` ▸ The raster target `show`, question 79 (b); filed 2026-11-22 by leaf `ETnBkt`). What would un-park it: authors get the three-part pattern wrong in the examples test.

## 2026-11-10 — An iris wipe

What: a wipe whose edge is a circle closing on a point. Why parked: it hides the left and right of a line and shows the middle, two changes inside one line, and LoadHigh has no mid-line raster writes (01 ▸ What is deliberately absent); it could be drawn with tiles through the write queue, or on a canvas, and neither is designed (`project/design/05-kernel-rogue.md` ▸ What a line-by-line wipe cannot do; filed 2026-11-22 by leaf `ETnBkt`). What would un-park it: a game that wants one; the canvas, ruled in since (rulings ▸ Thirty-fourth round 7), is the likely means.

## 2026-11-10 — Big sprites on `cell 8` maps and on streamed maps

What: `std.bigsprite` for maps of 8-pixel cells and for maps the camera streams. Why parked: the module assumes `cell 16`, as `std.grid` does, and a map that is not streamed, since the streamer redraws a column from the map and would cut the picture (`project/design/05-kernel-rogue.md` ▸ Gaps, RG-6; filed 2026-11-22 by leaf `ETnBkt`). What would un-park it: a platformer or a scroller that wants a boss drawn on the background.

## 2026-11-11 — A flag-set type, as Swift's OptionSet

**Named bits on an integer, checked by type.** Something like `flags Status: u8 { poisoned, asleep, burning, flying }`, with a set written `[.poisoned, .flying]`, `s.has(.asleep)`, `s.insert(.burning)`, union and intersection, and `s as u8` for the raw bits. The backing type may be any integer (Ben: "the nice thing is it can be any int"), and the checker refuses more members than it has bits. The language already has two built-in relatives: the button sets `held`, `pressed` and `released`, and `TileProps`.

**Why it would matter here:** a `bool` takes a byte (03 ▸ the scalar table), an actor's fields are multiplied by its pool's size, and save RAM is small; the SM83 tests, sets and clears one bit of a byte in one instruction, so a flag costs about what a `bool` does to read. Today a program that wants compact flags writes integer constants and masks by hand with `&`, `|`, `^`, `~` and the shifts, which the checker types as plain integers.

**Why it's parked (Ben, 2026-11-11):** edition 1 has no program that needs it, and it is additive, so no program written now would break when it lands. The cheaper half, the compiler packing `bool` fields into bits with no new syntax, is noted on Stage 4's leaf `5lqJZQ` for its detail pass; that saves the RAM but gives no set operations.

**What would un-park it:** a corpus program that hand-rolls bit constants, a pool whose `bool` fields cost RAM that matters, or a need to pass or store a set of flags as one value.

## 2026-11-11 — Actor scheduling tiers, a clock, and music under lag

**Ben's idea:** let an actor declare how it must run: `actor realtime` or `sync` (must run every tick), `actor lazy`, `bg` or `drop` (may skip), or tiers with a default (`high` must run, `med` may exceed the budget, `low` may be dropped at run time). His reason: "For some routines, you really need it every frame. For others (like music) you'd rather it skip than take longer than 1 frame."

**The integrator's reading (2026-11-11), not a ruling.** A drop decided at run time from load cannot be the same in the interpreter and the ROM, so the oracle could no longer compare them tick for tick, and an actor's script would move at a speed that depends on load. The deterministic form of "low" is a declared rate with a compile-time stagger: the actor's script and handlers run every Nth tick, offset so that such actors do not all land on one tick, which is what `animtiles` already does for its steps (04 ▸ Rate and offset). It is sugar over `every N`, the budget report can count it, and both sides compute it alike. "Must run even when the tick is late" means running at interrupt time, which is preemption: it fits only code that owns its state (the sound driver, raster effects, the input latch), so it belongs to the runtime and its kernels, not to an actor tier. A clock (elapsed frames) would be an input latched once per tick and recorded in the trace, like the buttons, so logic stays in ticks and a replay sees the same values.

**Why it's parked:** nothing is measured yet; the backend, `ldh budget` and `ldh measure` are not built, and Stage 4's first gate (the two edition-1 scenes at 60% of a frame or less) says whether there is a problem to solve. Every form above is additive.

**What would un-park it:** a scene that misses that gate for work that could run less often; a game that needs elapsed real time (a play clock, an RTC cartridge); or the sound kernel's build, which must first answer one question whatever else happens: does a lagging tick slow the music? Check that when the sound work is detailed.

## 2026-11-11 — Bit rotation built-ins (`rotl`, `rotr`)

**What:** a built-in pair that rotates an integer's bits, so the bits a shift pushes off one end come back on the other (`rotl(row, 1)`). It is the shift worth animating: a tile row or a mask that scrolls in place (conveyor belts, marching ants, a barber pole), and bit-pattern generators. The SM83 has rotate instructions, so a built-in could cost about what a shift does.

**Why it's parked:** Ben asked on 2026-11-11 whether "wrappable shifts" are needed, after ruling that a shift count at or past the width gives 0 and is never masked. Both wrapping forms are already writable. A masked count is `x << (n % 8)`. A rotation is `(x << n) | (x >> (8 - n))` for a `u8`, which is right at `n = 0` because of the strict rule (`x >> 8` is 0). No corpus program or example rotates bits, so nothing shows the built-in is wanted. It is additive.

**Ben's direction (2026-11-11):** "maybe we try to be smart with the compiler when we do that pass, so that we attempt to turn manual rotations into rotl/r". So the first form to try is no new language: when the backend's instruction selection is built, recognize the two-shift idiom (`(x << n) | (x >> (W - n))` and its mirror, for a constant or variable `n`, `W` the operand's width) and emit the SM83's rotate. The interpreter needs nothing, since the idiom already computes the right value. The built-ins stay parked behind that.

**What would un-park it:** the backend's instruction selection being detailed (plan the idiom recognition with it); for the built-ins, an example program that rotates bits in a per-frame loop (animated tiles written from code are the likely one), or `ldh budget` showing the two-shift idiom costing enough to matter where the backend does not already compile it to a rotate.

## 2026-11-13 — Design the bodies of std.topdown, std.battle, std.blocks and std.ui

**What it is:** 05 gives these four std modules signatures or one-line sketches but no bodies, so ldh-std cannot embed them and the corpus programs that use them (blocks.ldh, round3-blocks.ldh, topdown.ldh) cannot yield a typed AST; their members check as opaque today.

**Why it's parked:** rulings ▸ Seventy-second round: designing four kernels is design work that would hold the core-language cut-over's corpus criterion (leaf `Gq9lnJ`) for no gain to the cut-over itself, so their programs were taken out of that criterion.

**What would un-park it:** a game or kernel that needs one of these modules, the backend needing std bodies to compile the corpus, or the end of the interpreter port and cut-over (`kVipam`), when the corpus criterion should be restored in full.

> **2026-11-22 (the kernel audit, leaf `PvAxmT`; [project/2026-11-22-kernel-audit-unbuilt.md](2026-11-22-kernel-audit-unbuilt.md)):** std.battle is retired, not parked (B1 (b)): the RPG's own code is the reference, and a second turn-based game wanting the same pieces would un-park it. The topdown and blocks sketches were cut down to what no other part gives (T1 (b), K1 (b)), so whoever designs them starts from 05's amended sketches.

## 2026-11-14 — Stereo in the music app

Ben asked whether the music app separates its voices in stereo; it does not: `std.sound` has `sound.pan` (hard left, right, both or off per voice; the DMG's speaker is mono, so only headphones hear it), and neither `std.sequencer` nor the app calls it. Three options were put to him: a fixed layout (harmony left, drums right), a per-creature place on the Flair screen, or one "stereo: off / wide" switch on the Options screen (the integrator's recommendation, off by default). Ben: "Let's skip it for now." **Un-park when** the app is playable on hardware with headphones and the mix sounds crowded, or a child asks where each creature is.

## 2026-11-14 — Port the effects, flow, exclusivity and CFG passes onto the typed AST

**What it is:** [the dataflow proposal](2026-11-13-dataflow-proposal.md): one flow graph built from the typed AST, a lattice per analysis and a summary per callable, replacing the CST passes the checker still runs for effects, flow, exclusivity and the CFG, one analysis per leaf with the old pass deleted in the same leaf. Ben agreed with its conclusions on 2026-11-13.

**Why it's parked:** Ben, 2026-11-14: once the walk's typing was deleted (leaf `n3OK3g`, 71b66752), the checker takes findings only, and the port is parked unless the measurement makes a strong case. The measurement after the deletion: ldh-check's src fell from 63,797 to 56,955 lines (handoff 39), the elaborator is the only typing, and the remaining CST passes report through it with no known defect class that a port alone would fix. That is not a strong case for a rewrite during stages 3 and 4.

**What would un-park it:** a run of defects whose cause is the CST passes' own view diverging from the typed AST's (the class review rv89 found once), the backend needing per-callable effect summaries the passes cannot give (question 272 (2) is the first candidate), or the checker's size or speed becoming a problem the port would solve.

## 2026-11-14 — Count a length-1 wave note after a stop as ending at once

**What it is:** after any stop the wave voice's length bit is on, so a wave note of length 1 struck then ends within 1/256 s (S16: 3.64 ms), but the sound step's idle account (05-kernel-sequencer ▸ The sound step, Revision 47) counts length 1 as 256 and holds the voice active about 60 ticks. In that second a hat change takes the DAC switch (a click) and a strike is marked damaged and gets a heal it does not need (review rv93 L2; pinned by `crates/ldh-target/tests/it/rv93_probes.rs` ▸ `rv93_a_length_1_note_after_a_stop_is_counted_61_ticks`).

**Why it's parked:** it errs late, never early, so it never heals over a playing voice; SameBoy gives such a note 1/256 s or 255/256 s by the divider's phase, so counting it short needs the phase or a measurement on a cart; and no program strikes the wave with length 1 (the music app's wave length is 40).

**What would un-park it:** a program that strikes short wave notes after rests and clicks on a hat change, or a cart measurement of the length-1 case.

## 2026-11-16 — Template holes read as of their storing, and `&` places read as of the call's start (review rv138 F1, F3)

**What:** two escapes of D-VAR-NOT-STARTED and D-SCENE-NOT-CURRENT found by review rv138 of 7da6d0b9. (F1) A stored template's holes are read where it is shown, but the checker dates the var they name as of the template's storing (start_walk.rs reads every `Body::Stored` as dated; start_walk/wrote.rs and scene_current_steps.rs ▸ `wrote` read a write's arguments as of the call): `var H: text = ""`, `var G: text = "<{H}>"`, `var A: u8 = put(&H, "<{later}>")`, `var B: text = sh(G)`, `var later: u8 = 3` is accepted and power-on stops. (F3) `wrote` reads a place passed by `&` as of the call's start, though the `fn` copies it after its other arguments run (`var A: u8 = sw(&G, put(&H, "<{later}>"), &H)`). Fixes: read holes undated (sound, more conservative refusals); date `&` places at the call's end. Probes: crates/ldh-check/tests/it/rv138_probes.rs and crates/ldh-interp/tests/it/rv138_probes.rs, ignored "backlog: rv138 F1/F3". **Why parked:** rulings ▸ Ninety-seventh round 2: no real program passes a place by `&` in a top-level initializer (rv138 checked fixtures/parse/s4, fixtures/programs, std, examples and ldh-help), and the interpreter's power-on stop names the read. **Un-park when:** a real program meets either shape.

## 2026-11-16 — A proc's or task's left-out text default naming another scene's field (leaf `PwShkY`)

**What:** question 726 (a)'s rule reads a left-out text default's holes for a `fn` only (template_walk.rs ▸ text_default), so a `proc`'s or `task`'s left-out text default whose hole names another scene's field passes D-SCENE-NOT-CURRENT, and the interpreter stops at tick 0 (`SceneNotCurrent`); passing the same template as an argument is refused. Fix: extend `text_default` to procs and tasks. Probes: crates/ldh-interp/tests/it/kpool_probes.rs, ignored "backlog: kpool". **Why parked:** rulings ▸ Ninety-seventh round 2: no real program has such a default, and the interpreter's stop names it. **Un-park when:** a real program meets it.

## 2026-11-19 — A general register allocator for the backend

What: allocate values in loops (std.platformer's three map scans first) to SM83 registers instead of static WRAM frames and HRAM temporaries. Why parked: rulings ▸ Hundred-sixth round 1 set the scroller's stage 4 gate at 100%, which the runtime levers meet without it; the levers finding (project/2026-11-19-r7-scroller-levers.md) estimates about 1,100 M a tick on the scroller (98.5% to about 90%), and 06 ▸ Alternatives considered keeps the per-op pattern table for edition 1. Un-park: a reference game over the frame that the pattern table and the peephole cannot bring under, or a stage after edition 1 aimed at cycle cost.

## 2026-11-19 — A std.platformer that reads the map less

What: std.platformer's step makes 17 `props_at` reads a tick on the scroller (2,329 M, project/2026-11-19-r7-scroller-levers.md); a row cache or fewer probes per axis would cut most of that. Why parked: rulings ▸ Hundred-sixth round 1 (the 100% gate is met without it), and it changes a std kernel's code, which wants the kernel audit `q3mNuZ`. Un-park: that audit, or a game over the frame because of its map reads.

## 2026-11-19 — A `match` jump table

What: lower a dense, guard-free `match` on a one-byte value with constant arms (T4's `Switch`, project/design/patterns.md) through a new LIR terminator, in place of Errata 105's compare chain. The chain measured 896 M to 937 M a tick across a six-arm `match`'s arms (9 M a failed test); T4 costs about 22 M whichever arm, so it saves at most about 26 M a `match` of six arms, 0.15% of the frame. Why parked: no `match` in the corpus or the music app runs on a hot path, and a new terminator reaches ldh-ir, every ldh-opt pass and ldh-gb for that saving. Un-park: a `match` with four or more dense arms in a reference game's per-tick profile, or a gate missed by less than the table would save.

## 2026-11-19 — The backend's single-program refusals

What: the refusal survey's edge rows that one program each meets (`python3 -I scripts/build_survey.py`, project/2026-11-19-breadth-pass-plan.md): an animation cycle past 255 ticks (`anim_t` is one byte), more than N trails of kinds and scenes, a legend spawn argument the lowering cannot place, more legend spawns than a `recycle` pool holds, `settile` and `clear_edits` on maps with no `edits` log or beside a `ram` map, a camera or spawn points over a `ram` map larger than the hardware's tile map, an `&camera` argument, an `every` past 65,535 frames, a scene record that would cross a page. Why parked: each is met only by an interpreter probe written to exercise it, and none by a reference game, help example or design block; the breadth leaves take every row a real program meets. What would un-park it: an example game (`TLRpK3`) or a user program meeting one, or a survey after the breadth pass showing one grew past a handful of programs. A named glyph (`\g{…}`) waits for stage 5's fonts, not this entry.

## 2026-11-19 — A shift row taking its count in a register (leaf `pxkDP6`)

What: an ldh-gb row for a shift by a computed count, the count held to the width in `B` and a `dec b` / `jr nz` loop, in place of project/design/patterns.md Errata 131's loop of LIR blocks (about 27 M a bit for a one-byte value, against about 9 M; counted from the emitted rows, not measured). Why parked: the composed loop needs no new LIR op, so ldh-opt's passes see only ops they already know, and no measured program spends a share of its tick on such shifts (std.sound's `pan` runs on a call, not every tick). What would un-park it: a program whose `ldh measure` worst tick shows computed shifts as a lever, or a gate it misses by about that much.

## 2026-11-19 — `for x in array` and `for (i, x) in array` on the ROM (leaf `pxkDP6`)

What: lower `ForSource::Elements` over a named array (a `var`, a constant table, a parameter) as Errata 132's range loop over its indexes, the item read at the index (Errata 46, or 133 through a parameter); about 40 lines in crates/ldh-lower/src/ranges.rs. Why parked: out of leaf `pxkDP6`'s scope, and one program of `python3 -I scripts/build_survey.py`'s meets the `for` refusal first (2026-11-19). What would un-park it: a corpus program or a std kernel that walks an array with it on the ROM.

## 2026-11-19 — A seamless start's draw of an `edits` map, and a seamless change beside a `cut` or an `await fade`, on the ROM

What: leaf `HHg8Nu` built `goto X seamless [fade N]` on the ROM (project/design/patterns.md Errata 136 to 140) and refuses by name a target scene's `edits` map (the draw would need the log's patches in each queued row), and a seamless goto in a program with a `cut` (04 §7: a cut waits for the change, which neither executor builds; the interpreter stops a cut's body during a change) or an `await fade` (one palette shadow steps both). Why parked: the music app, the one program that asks for `seamless`, uses none of them (fixtures/band/music.ldh). What would un-park it: a program that needs one; the `cut` case needs the interpreter's wait first.

## 2026-11-19 — Start defaults that do not fold, on the ROM

What: a place with no initializer starts at its type's defaults (03 Revisions 203, 204; patterns.md Errata 128); the lowering folds them into the start image, and refuses a default that does not fold, such as `record C { b: u8 = lvl }` reading an earlier `var` ("a default it cannot fold to a number"). Running such a default at power-on, spawn or scene start, in declaration order, would build it. Why parked: before leaf `uodumq` the ROM started every such leaf at zero, a silent divergence; the refusal is the conservative reading, and only one interpreter probe (start_defaults.rs ▸ a default naming a constant or an earlier var) meets it. Un-park: a corpus or reference program whose record or payload default reads a `var` or calls a `fn`.

## 2026-11-20 — Pin the DMG grays instead of gbcli's project-wide lightness stretch

Review rv175 F4: gbcli maps a project's colors to the four DMG shades by stretching lightness across all its art, so a sheet in #808080 and black, as a game's only art, is refused as opaque white, and adding white art elsewhere changes a sprite's shades. Pinning the manifest's `palettes.dmg` to the four grays (nearest gray per color) was proposed and declined by Ben (2026-11-20): "I think it's a pathological edge case … I think that's better than rounding to nearest shade, since people might use a green palette." The stretch maps art drawn in any four-tone palette onto the shades; the OpaqueWhite refusal names the rule (draw65). This has come up several times in gbcli too. Un-park if real art (not a probe) meets it, or if a palette-independent mapping that keeps custom palettes is found.

## 2026-11-20 — A fixed-layer `text` at a run-time position in a window of several segments

What: leaf `Ka1lLz` lowered a `text` or `center` at a column or row computed at run time (patterns.md Errata 282), on the background and on a fixed layer whose window shows one run of screen rows (a top HUD, a bottom HUD). A window of several segments (`hud top 1 overlay 9`, a top HUD beside a `messages` box) or code that runs in scenes whose windows differ is refused by name ("a fixed-layer `text` at a run-time position in a window of several segments", "… in code that runs in scenes whose windows differ"): 7 programs, none real (ldh-interp's fixed_rows, hud_overlay and rv109 tests). Why parked: a row's window row there is a count of the shown rows above it, so textplace.asm would need the scene's row mask and a popcount, or a per-scene table indexed by the scene byte, for no program that builds. What would un-park it: a real game that draws a computed row under an overlay or a box, or the music app reaching one.

## 2026-11-20 — A `map` setting that names its map any way but by name or a top-level array's element

What: a scene's `map` takes any expression of type map (the elaborator checks only the type: scene_settings.rs). The spawn index (ldh-ir spawns.rs ▸ `legend_spawns`) reads a map named directly, a top-level `let` handle of one (`let L = two`, `map L`; chains included) and an element of a top-level `let` array whose items are maps or such handles; every other form holds none of its legend's kinds there (false W-KIND-NEVER-SPAWNED, missed D-SCENE-NOT-CURRENT, W-OAM-OVERSUBSCRIBED and W-PARTS-SHARED): an `if` of maps, a `var` or field or parameter holding a map, a call of a `fn` returning one, `Other.map`. The interpreter runs them all. The lowering builds only a map named directly or a top-level array's element, and refuses the rest by name ("a scene's `map` of a computed map other than a top-level array's element", ldh-lower scene_maps.rs ▸ shown), a `let` handle included, so no wrong ROM comes of the checker's misses. Why parked: no program writes one (review rv179 F3 found it by probe); rulings ▸ Ninety-seventh round: the checker refuses what is common or cheap to prove. What would un-park it: a program that picks its map through a `var` or an `if`; the index would then count every map the value can be (the lowering's `shown` needs its own answer first).

## 2026-11-20 — A spawn argument's record default that kills the spawner

Review rv189 F3: `spawn K(q: Q())` where `Q`'s field default calls a proc that kills the spawning actor (through a `var` holding it). The checker accepts it; the interpreter stops with "a call in an expression that stops its trail" (a spawn's arguments run as the spawner); `ldh build` already refuses it by name. A field default doing the same kill runs (question 366). Parked by the Ninety-seventh round's rule (a rare escape waits for a real program); Ben, asked, saw no harm while both executors refuse it. Red probes: ldh-check and ldh-interp `rv189_probes ▸ a_spawns_argument_whose_default_kills_the_spawner_*`. Un-park when a real program meets it: then either refuse it in the checker or run it in the interpreter as question 366 does.

## 2026-11-20 — A protocol spawn from a default is judged as spawning every conformer

Review rv193 F1: `proc mk(p: pool Has) { spawn Has(k: 1) in p }` called from actor A's field default as `mk(bs)`, with `bs: pool Bk`, is D-DEFAULT-SPAWNS-OWN-KIND, though the spawn only ever makes a Bk: the effect pass maps a protocol spawn to every conforming kind (starts.rs ▸ spawnable, commit 82b6897a), since which pool a parameter receives is not known statically, as the rule already counts a pool parameter. Parked: conservative by design, and no real program meets it. Probe: ldh-check `rv193_probes ▸ a_protocol_spawn_into_another_kinds_concrete_pool_from_a_default` (ignored). Un-park when a real program is refused by it: then follow the pool arguments at each call site.

## 2026-11-20 — One rule for a proc at a scene's start: allowed unless it needs a trail

Review rv194 Q1: four values run at a scene's start, outside every trail, and are treated two ways. A proc as a scene's `map LEVELS[i]` index or a map legend spawn's argument is D-PROC-IN-EXPRESSION even as the whole value (Revision 1007, commit feaf276e, power-on's reasoning from question 413 (b)). A proc as the whole of a scene field's default, or of an actor field default that a legend spawn leaves out, stands (question 413 (b), whose reason, "a spawn runs at its statement inside a trail", covers neither). Refusing all four would break natural programs: `hp: u8 = rand(1, 4)` on a map-placed enemy, a random seed in a scene field, and (refused today) `map LEVELS[rand(0, 2)]`. Proposed (main thread, accepted by Ben 2026-11-20 as the direction when un-parked): one rule for all four, a proc may run there if it needs no trail (no `goto`, `spawn`, `emit` or wait), checked as D-DEFAULT-NEEDS-TRAIL already does, lifting Revision 1007's blanket refusal of the index and the legend argument. Check first that 04 pins the order of a scene start's field defaults, map index and legend spawns identically in both executors, since a proc there may write state another reads. Probes pinning today's behavior: ldh-check `rv194_probes ▸ a_scene_field_default_calling_a_proc_and_an_index_reading_it_stay_clean` and `a_legend_spawn_leaving_out_a_proc_field_default_stays_clean`. Parked: no gate program needs it (Ben's direction, file edge cases until a real program meets one). Un-park when a game wants a random level pick or another proc at a scene's start.

## 2026-11-20 — A block-copy loop for a walk's snapshot

What: a walk over an array that copies it (06 ▸ A walk over an array, Revision 1011; leaf `q5NRsa`) copies a leaf at a time, a load and a store per byte: 6 bytes of code and 8 M-cycles per byte, so a `u8[256]` copy is 1,536 bytes of code at each walk that takes it (`ldh budget --json`, `ldh measure`, on the `u8[64]` scene in leaf `q5NRsa`'s note: 384 bytes, 512 M-cycles). A LIR op copying `n` bytes from an address to an address, emitted as an `ld a, [hl+]` / `ld [de], a` loop, would cost about 15 bytes of code at any size and about 10 M-cycles a byte. Parked: only walks the rewrite cannot prove unwritten copy, and a frame or `var` source through a pointer or an owner's slot needs the loop's addressing for each operand class. Un-park when a game's ROM budget or a walk's cost shows the copy, or when another feature (a whole-array assignment) wants the same op.

## 2026-11-20 — Say which array walks copy, and why

A walk over an array copies it at its entry (8 M-cycles and 6 bytes of code per byte; 06 Revision 1011, leaf `q5NRsa`) unless the rewrite shows nothing can write it (crates/ldh-lower/src/for_arrays.rs ▸ `read`, `plain`). Several walks that write nothing still copy, and nothing tells the author: a script's local array (always copies); a body that calls any proc reaching an `emit`, a `spawn` or a `restore`, even one that never touches the array; a walked parameter or reference field beside a write to any other array of its type (possible alias); an element at a computed index; a body the wait analysis cannot prove never waits. What: a note from `ldh build` or a lint naming the walk, the bytes copied and the reason ("copies 64 bytes: the body calls spawn_wave, which spawns"), with the remedy (make it a top-level or `let` array, move the call out of the walk); possibly also follow emits' handlers and spawned defaults into what they write instead of treating them as unknown. Parked: a nice-to-have (Ben, 2026-11-20); the copy is always correct, and precise tracking is where rv192's three HIGHs came from. Un-park when `ldh measure` shows a real program's walk copy costing frame time it needs, or with the diagnostics audit (`i8n1rZ`) if it gains a cost-lint category.

## 2026-11-20 — One shared spawn body for a pool's slots

Every slot of a pool group is unrolled in ROM0: about 41 bytes in `Spawn_G`, 15 in the scene's lifecycle, 12 in its walk and 12 in phase 6, about 80 bytes a slot, so a one-scene program with a sprite-drawn `Dot` pool builds up to 169 slots and is refused from 170 with D-ROM-OVERFLOW naming the spawn (leaf `LkHFdo`, pinned by crates/ldh/tests/it/rom0_overflow.rs). Rolling `Spawn_G`'s per-slot body into one body that takes HL as the slot would cut spawn to about 12 bytes a slot. Parked: no game needs that many slots, the refusal is by name, and the roll changes a spawn's cycle cost (needs an R7 check). Spawn code can't leave ROM0 in a banked game without a trampoline. Un-park when a real program's pools crowd ROM0.

## 2026-11-20 — ldh budget's static cycle bound (`--cycles`)

07 ▸ Verbs promises `ldh budget --cycles`: a worst-case cycle bound per tick computed from the code without running it, labeled an upper bound, against 100% of the frame with a 60% line (rulings ▸ Twelfth round 25). Spike S5 prototyped one in Python; nothing in Rust does. Parked by Ben (rulings ▸ Hundred-twenty-second round 2): `ldh measure` gives the real figure and gates R7, and a static bound is a cycle model over the compiled code with loop bounds, a real project. `--oam`, `--vram` and `--writes` are cheaper and could be built alone. Un-park when agents writing games need to know a scene fits before they have tests that reach its worst path, or when `measure` misses an overrun a static bound would have caught.

## 2026-11-21 — Braid-style rewind from a write-undo log

**What:** rewind a running game by up to N seconds. The lowerer emits, beside each store to program state, an append of (offset, old byte) to a history ring; rewinding applies the entries in reverse, 1 to 4 ticks a frame, so it runs backward at any speed for a cost proportional to the writes made, not the state's size. A manifest setting (`rewind: 10s`) turns it on, so a game that does not ask pays nothing; an `immune` marker on a kind or pool leaves it out of the log (Braid's selective immunity), which is a layout filter because kinds are separate static records. History lives in cart SRAM on the MBC5 layout or in GBC's spare WRAM banks; the 32 KB no-mapper layout has neither. The host half comes first and costs the ROM nothing: interpreter and gbcli snapshot/restore feeding the web environment's timeline scrubber ([web-environment vision](2026-11-09-web-environment-vision.md) ▸ What it asks of present work, constraint 4).

**Why parked:** edition 1 first, and the ROM half is unmeasured. It looks tractable because state is closed and small: no heap and no pointers, frames static, a trail's record `{timer, resume}` (06 ▸ Trails and Frames), the layout map names every byte, and the oracle already compares that state at every tick; spike S5 put a scene's WRAM at 616 bytes (platformer) and 554 (Sokoban). Open: (1) the log's real size, which `ldh trace`'s per-tick `wrote` field measures on the interpreter today (distinct state bytes changed per tick on the platformer), before any ROM work; my guess of 30 to 100 bytes a tick is [I]; (2) whether the sequencer's state is inside the compared state, which music rewind needs; (3) a `goto` overwrites the scene union, so the log needs a keyframe there or rewind stays inside one scene; (4) background tiles go through the write queue, so a restore needs a resync like a `cut`'s. A snapshot copy at about 4.5 M-cycles a byte is 15% of a frame at 600 bytes and a diff about 30% [I]; both lose to the log on cost and on history length.

**Un-park when:** edition 1 has shipped, or the web environment's scrubber needs interpreter snapshots (the host half then becomes a `job` task on its own). The oracle test is ready-made: run N ticks, rewind k, compare the state with the trace at tick N−k.

## 2026-11-21 — `std.stream`: an open world with no transitions

**What:** grow the scroller's camera streaming into the catalog's `stream` kernel ([kernel catalog](2026-11-09-kernel-catalog.md)): a world of chunks in bank groups scrolled on both axes, per-region tile sets arriving through `seamless` tile streaming (spike S14: 226 tiles in 32 frames behind a fade, the song undisturbed), an entity table in `var` arrays so a creature's state outlives its chunk (an actor never outlives its scene, 04 §2, so persistence is `var`), and `procgen` for seeded worlds that `ldh test` can pin. Positions are 16.8, enough for an 8,192-tile world. Two small hooks outside the kernel: a static worst-case-writes-per-tick proof for the camera's speed in `ldh budget --writes` (today the tear is only a run-time debug check in the interpreter), and a chunk and bank-group asset format.

**Why parked:** edition 1 first, and the rulings say a kernel grows from repeated need (rulings ▸ Ninety-first round 2): the scroller is the only user. Unconfirmed: the docs show streaming built in the interpreter (06 Revision 563); I did not check that the ROM backend streams both axes. The hard limits are the hardware's, not the language's: 40 sprites and 10 a line, so off-screen creatures would be simulated coarsely and promoted to real slots near the camera.

**Un-park when:** a second game wants a world bigger than one scroller level, or after edition 1 ships; first check that the scroller's ROM streams both axes, then write the example game the kernel is extracted from.

## 2026-11-21 — A computed one-byte index is the only index the backend takes on a 1-D array

**What:** `ldh build` refuses `arr[i]` at a computed index wider than a byte — "the backend does not lower an index wider than a byte yet" (crates/ldh-lower/src/arrays.rs ▸ `index_operand`) — although a chain into a 2-D array takes a `u16` (`indexed.rs ▸ chain_indexes` allows `Scalar::U16`), and 06 Revision 1135 says a table past 256 rows takes a `u16` index. The S19 bake met it twice: the 2,700-byte packed buffer could be written only through a `u8` cursor (which wraps over its first 256 bytes), and the 1,276-entry quarter-square table had to be declared `u16[5][256]` and read `QUAD[q >> 8][q & 255]` (both are in `spikes/s19/bake.ldh`, its finding [2026-11-21-spike-s19-compiled-loop.md](../../fm89/project/2026-11-21-spike-s19-compiled-loop.md)). The 2-D form works and costs a row and column computation a read; the `u8` cursor does not: it is 512 samples into a note before it wraps over the same 256 bytes.

**Why parked:** the spike measures cycles, and its workarounds build. S18's hand-written loop writes 2,700 bytes with a 16-bit pointer the language has no name for.

**Un-park when:** the bake's buffer (S21) must hold a note — it must, at 2,700 B — or any program indexes a 1-D array past 256 elements at a computed index; then let `index_operand` take a `u16` as `chain_indexes` already does.

## 2026-11-21 — A power-of-two multiply and a byte shift are not folded

**What:** two arithmetic folds the S19 bake's hot loop pays for. `idx2 = (…) * 2` lowers to `call MulU16`, a 16-bit shift-and-add, at **1,150 T a call** (measured: one voice, Ctrl 1, 16,954 T a sample with `* 2`, 15,794 T with `<< 1`, `spikes/s19/measure.sh`). And `x >> 8` on a 16-bit value emits eight `sra`/`rr` pairs (~128 T) where the high byte would do; the bake does it three or four times a voice a sample, several hundred T [I: counted from the emitted rows, `emit_asm`]. S18's asm reads the phase's high byte and doubles with `add hl, hl`. A literal power-of-two multiplier/divisor should lower as a shift, and `>> 8`/`>> 16` on an integer as a byte read — both are semantics-preserving for the low bits.

**Why parked:** neither has shown in a measured hot path before the bake, and the bake's answer is to write the loop in `asm` (its finding), so this is not on the critical path.

**Un-park when:** a hot loop stays in compiled LoadHigh and multiplies or divides by a power of two, or any program's `ldh measure` shows a byte shift or a power-of-two multiply as a lever; the bake at Ctrl 8, one voice, pays 144 T a sample for the `* 2` alone.

## 2026-11-21 — The editor poses hats with shifts the build cannot store

**What:** the art editor's `NAME-shifts.json` moves a hat or a trick by whole pixels in each pose, in its preview and its tile cost. The assembled family sheets carry no shifts (09 ▸ Sprite parts: a part draws over every frame at the same place, and a part's sheet has one frame per look, not per pose), so the music app draws every pose at zero offset. On the current pulse art the build's store is 373 units (about 15.3 KB, fitting its bank) and `creature_art.py check` (which applies the shifts; the editor and the script are in the stuffieshuffle repo since 2026-11-30) is 377; the 4 units are the shifts, and the editor's per-creature count sums units the family store dedups. Both fit today, so nothing is blocked; but what Ben poses in the editor is not what the game shows.

**Why parked:** the shifts are preview-only by the sheet format, and the app's art otherwise fits. Baking them needs a per-pose part frame (or a store that carries an offset per pose), which is a format and backend change, not an art pass.

**Un-park when:** Ben wants the shifted look in the game, or an art pass makes the editor's figure the number a ROM budget is set from, or another creature gets shifts that change what the app should draw.

## 2026-11-22 — Dither or gain-range the baked chord's release

The chord's release (4,800 samples, 0.59 s) is quantized to 4 bits with plain rounding. The three notes beat, so the release dips to near silence at about 0.15 s, swells back to ±2 levels, and fades out by 0.44 s; at 4 bits that is a flat gap and then isolated ±1 blips, heard as a "hitch" at the end of every held note (Ben, from `held-3-wave.wav`). The stream is faithful to the sample (`python3 -B -I spikes/s21/held.py`; the model's tail levels show the same gap). Ben accepted it on 2026-11-22. Parked because it only matters for a quiet pad's last 0.4 s and any fix changes the bake's byte-identity with the PC model. What would un-park it: a pad that has to sound clean alone at a bar line. Options: a blue-noise dither in the bake and the model (Ben's lean), gain-ranging (the tail stored at 4x with NR32 at 25%), or a shorter release finished with an NR32 fade.

## 2026-11-22 — `music fade`: a soft stop for a song

What: a `music fade` (perhaps `music fade N`, in ticks) that ramps the song's voices down and then stops it, the soft counterpart of the hard `music stop` (04 §7a Revision 1369). Ben asked for a way to tell a soft stop from a hard cut; the one cheap soft stop, muting the driver and letting the last notes ring, is wrong on the `dmg` target, since a note with a flat envelope never decays and would hum until something else writes the voice. Parked because a fade needs a per-voice volume the driver does not keep (rewriting each song voice's envelope, or the shared master volume, which `std.sound` and effects also use, W-SONG-SETS-MIX) and no game asks for it yet. Un-park when a game wants its music to fade out at a scene change or an ending, and settle there whether the fade takes the master volume or each voice's envelope.

## 2026-11-22 — A shared task body across trails, and sharing the excepted tasks

What: task sharing (project/2026-11-22-task-sharing.md, leaf `Ns9g9S`) shares a task's body per (task, awaiting trail). Two extensions are parked: (1) one body for a task awaited past the threshold from several trails, which needs the trail's record, the frame and the race records addressed through a pointer at run time, a new addressing mode in every op of the body; (2) sharing a task whose body holds a `goto`, a `kill` that can name its own actor, an `emit`, a `spawn`, a `suspend` or a `cut`, each of which lowers by the races around its site, so a shared body needs a site-dependent exit for it. Why parked: no example needs either; all of the RPG's `msg` sites are on Battle.main's one trail and it holds none of the six. Un-park when a task awaited from several trails, or holding one of the six, crosses `SHARE_OPS` in a real game and its bank is short.

## 2026-11-22 — D-VAR-NOT-STARTED's walk past four late vars a body

What: start_order.rs's `Latest` (leaf `McuF5a`, 73bcafa8) keeps the 4 latest-declared vars each body reaches, so a chain of record defaults whose bodies each read 5 or more vars declared last still walks n²/2 bodies for 5n reports: review rv254 F1 measured 113 ms at depth 200 and 3.00 s at 1,600 (26.5x for 8x depth; 4 late vars: 8.1x). Red probe, ignored: crates/ldh-check/tests/it/rv254_starts.rs ▸ rv254_timing_five_late_vars_chain_is_linear. A fix keeps a per-body set of the unreported late vars (or raises `LATEST`), traded against each body's summary size. Why parked: the shape is a refused program with at least 5n errors printed, and no real program has a deep chain of record defaults reading late vars. Un-park when a real program meets it, or the checker's time on a refused program matters for an agent's loop.

## 2026-11-22 — A legend spawn into a pool too small for its cells

What: a map legend's `spawn Dot in spots` with `pool spots: Dot[2]` and three `Dot` cells checks clean, and the third cell spawns nothing at the scene's start (or, with several maps into one pool, the later map's cells), the silent loss D-LEGEND-SPAWN-SINGLE refuses when there is no pool at all. Found by review rv261 (F2, leaf `qHL1t3`) while probing that code's suggestion, which leaf `Cz4A02` keeps from proposing such a pool; a hand-written one is still unchecked. Why parked: no example's legend spawns into a pool smaller than its cells (rulings ▸ Ninety-seventh round: an escape path goes here unless a real program meets it). Un-park when a game meets it, and settle there whether the check counts every map spawning into the pool or each map alone, since only one map's legend runs at a time.

## 2026-11-23 — An explicit `shared` declaration for a canvas no scene names

What: option C of 04 Revision 1661. A scene names a canvas only by writing its name (Ben ruled option A on 2026-11-23), so a canvas drawn only through a handle (std.draw's tasks given `pad` by a scene that never spells it) has no tile slots, no trickle and no marks in that scene, and a `blit` of a held canvas is D-BLIT-CANVAS-HANDLE. The alternative is `canvas pad 128x96 shared`, a declaration that makes every scene in the program name it, counted, trickled and blittable through a handle. Parked because no program trips on the unshown canvas yet and option A costs a program nothing it writes today. Un-park when a real program draws through a handle in a scene that must show the result, or a game wants one canvas on every scene's screen; the rule would give `shared` canvases the program-state placement Revision 1660 already gives a handle-flowed one.

## 2026-11-23 — The trace shows a canvas's trickle only by its count

What: `ldh trace` and `ldh test --on both` compare a canvas's `sum` (the buffer) and `dirty` (a count), so two executors that land the same number of tiles each tick in different orders agree, and neither the trickle's cursor nor which tiles are still dirty is compared (06 Revision 1711, leaf `n9vu2D`). Why it's parked: the count caught every divergence so far (rv264 F4's cursor bug moved it), and a field on every canvas's record costs every tick of every canvas program. What would un-park it: a divergence only the order explains; then record the cursor or a checksum of the dirty bits (`ldh_ir::canvas::sum` over them) as one more flattened field, `canvases.<name>.cursor`, read by the oracle from the ROM and kept by the interpreter.

## 2026-11-23 — A ram map larger than 64x52 cells needs a WRAM layout change

At least 64x52 cells (3,328 bytes of shadow) builds; the bound depends on the program's other WRAM state (rv267 F3: 128x27 also builds, 64x53 is refused): wMapShadow_0 sits at $C300 and must end by $D000, and a longer one moved past $D000 overruns the 1,152 bytes of queue and text buffer placed after it (maps92, leaf MbIu2X). Parked because 64x52 is a generous generated world and no game needs more. What would un-park it: a game that wants a larger floor; then split the shadow by rows across the two WRAM banks, place the queue before the union, or shrink the queue. Also parked: a `ram` map larger than the screen with legend spawns is Unsupported on both executors (not ruled).

## 2026-11-23 — A map handle is refused for a ram map nothing mentions

rv267 F2: `var cur: ts.Map = r` with `settile(cur, ...)` is refused when another `ram` map of the same tileset exists that no scene shows or names, because the lowering's `no_shadow_reach` (run_scenes.rs) reasons by tileset type, not by what can flow into the handle. A clean refusal, and fewer refusals than before b969864f. Parked: no real program has an unused same-tileset `ram` map. What would un-park it: one does; then track what can flow into the handle. Red probe, ignored: rv267_unmentioned_unshown_ram_map_does_not_refuse_a_handle (ldh-oracle rv267_probes.rs).

## 2026-11-24 — D-FONT-MISSING-GLYPH does not judge the built-in font

What: a literal in the built-in game font (ldh-std's `font`, 09 Revision 1750) that uses a character it lacks (anything past ASCII 32 to 126, ▼ and ▶: `é`, `♥`, kana) draws blank on both executors, and `ldh check` says nothing; only `ldh run --shot` warns. D-FONT-MISSING-GLYPH (crates/ldh-check/src/font_glyphs.rs) judges declared fonts against their converted art, and its message and remedy name a `.yaff` file and `gbcli font import`. Judging the built-in font needs `Drawn` to carry a font that is none, a wording for it in 08's row and the catalog (both are byte-tied), and `ldh_std::font::has` as the lookup. Why it is parked: it is a checker rule with a new message, wider than the leaf that shipped the font, and nothing real meets it yet (the shipped games that draw non-ASCII declare a font). Un-park when a game with no `font:` draws an accented letter and the author sees blank cells.

## 2026-11-24 — The built-in font's other symbols and names are not drawn

What: 09 ▸ The built-in font lists `♥ ● ← ↑ → ↓`, the typographic punctuation, the no-break spaces and the button glyphs (`btn_a` …), each with a name for `\g{name}`. Revision 1750 ships ASCII and ▼ ▶ only. Why it is parked: Ben's ruling of 2026-11-24 named printable ASCII; the two marks were added because `say` and `menu` draw them, and without them a game with no font has an invisible cursor. Un-park when a game with no `font:` asks for a heart or an arrow; each is a picture in crates/ldh-std/font/builtin.txt plus a name table (the file's header names a character, not a glyph name).

## 2026-11-24 — An `animtiles` step over the write budget or the queue is caught at run time, not by `ldh check`

What: D-ANIMTILES-OVER-BUDGET (08; catalog row, no code page, never emitted: 04 Revision 1771 lists it not built) would refuse a scene whose animation writes more than the queue takes on one tick. Review rv271 F4 found two run-time faults a declaration can reach. Both are defined, both executors agree, and `ldh test --on both` shows them. Numbers (ldh-target dmg.rs, queue.asm; B = 170, E = 5, a group's header charge 8, ring 1024 bytes, header 4, wrap 2, entry record 8 + data; reproduce by `ldh test g.ldh --on both` on a game with one `animtiles` of N bases `(aI, bI)` every 1 and a `cell C` map showing each base once): (1) a step whose entries charge more than B tears, and the interpreter's debug check says "the tick's background writes did not all fit the write budget, so the screen tore outside `allow tear`" at the first step tick (tick 1): 3 changed `cell 16` bases are 3 × (64 + 5) + 8 = 215 and tear, 2 are 146 and pass; 8 changed `cell 8` bases are 8 × 21 + 8 = 176 and tear, 7 are 155 and pass (checked with `ldh test --on interp`). (2) A step whose own records pass the 1024-byte ring, with nothing published to drain, stops at QFull: 15 changed `cell 16` bases (72 ring bytes each, 15 × 72 + 6 = 1086; 14 fit at 1014), 43 `cell 8` bases (24 each); the interpreter's debug check says "a background write of 72 queue bytes finds no room in the write queue, which holds only this tick's writes", and the ROM stops, so `ldh test --on both` reports "tick 1 took more than 120 frames on the ROM" (question 549's defined stop, not a ROM hang). A scene's reset tick (tick 0) is unbudgeted behind the implicit cut, with the LCD off no VBlank comes, so QBlock lands the queue (FlushPending) and the reset never trips either; only a `goto X seamless` reset is charged (04 ▸ Background tile animation). Why it is parked: a sound rule is the design's own, the worst animation tick (the heaviest set of declarations that pairwise share ticks, by CRT) over B, plus the seamless reset; it needs the scene's map's tileset and cell (as ldh-lower scene_maps does), the target's B and E, the count of bases whose frame changes at each step (ldh-ir animtiles `Runner::step` writes only those), an 08 wording for a single declaration (the catalog's template is the several-declaration form: "their rates share no factor"), a code page (exempt from `examples_check` as D-TILES-STRIP-SIZE is, since its example needs art) and a decision on whether `allow tear` in the same tick exempts it. A cheap subset, one declaration whose changed bases' charge exceeds B, is sound and covers (2); it was not built. No program has met either. What would un-park it: a real game's animation exceeds B or a ring, or the checker's D-WRITES-EXCEED-BUDGET sum learns the animation's worst tick.

## 2026-11-24 — The paint toy's group-C ideas: stamp tint, text onto a canvas, `clamp()`

What: three ideas that came out of building `examples/paint` and are filed as no work: tinting a stamp (a stamp drawn in a chosen shade, not the sprite's own), drawing text onto a canvas (lettering is `std.draw`'s and a canvas's today, but not one call), and a `clamp(v, lo, hi)` built-in (the toy writes the min and max by hand). Why it's parked: Ben's ruling of 2026-11-24 was to park them; the paint toy is complete and its seven tests pass on both executors without them, and a kernel or built-in earns a place when several games ask (memory `kernels-grow-from-repeated-need`). What would un-park it: a second game that needs the same one, or a DX report that names it as the blocker.

## 2026-11-24 — A parted sprite is not stampable

What: `stamp(canvas, sprite, frame, x, y)` bakes one frame of a single-part sprite; a sprite built from parts (a later part drawn over an earlier one, `04 §7`) has no stamp. Why it's parked: Ben's ruling of 2026-11-24 was to wait until a real game asks; no example game stamps a parted sprite, and the bake would have to compose the parts' per-frame offsets (leaf `oKMkVI`'s shifts) to match the ROM. What would un-park it: a game that stamps a parted sprite, or the part-shift syntax landing, which settles how parts compose.

## 2026-11-24 — Matching a frame by member: `match f { hero.a => … }`

What: a sprite's frame value matched against its members is D-TYPE-MISMATCH today, with the remedy `match f as u8` (03 Revision 1900 made the cast; rv279 probed guards, payload forms and unknown members: all stay refused or D-UNKNOWN-NAME). Why it's parked: Ben's ruling of 2026-11-24 was to skip it; the remedy works on both executors and the frame-arm message names it. What would un-park it: a DX report where `as u8` read as a papercut across several games, since member patterns would need the checker to resolve a sprite's members as constants in both checkers.

## 2026-11-27 — A returned record's copy stays when the caller is a hardware-layer routine

What: ldh-opt's results.rs (leaf U5nNAn) writes a routine's result into its one caller's destination, and builds a returned local in its `ret`, but neither rewrite fires when the caller is a routine the hardware layer calls, such as a field-defaults routine (`Callee::Default`): `unnamed` rejects any naming of the place in `graph.hardware`, so the copy after `call f; d = f.ret` stays. Found by review rv94-results (finding 2); measured by `rv94_results_probes.rs ▸ prerelease_rv94r_field_default_through_helper`, which agrees with the interpreter and keeps the copy. Why it is parked: a defaults routine runs once at spawn, so the copy costs a few M once per actor, not per tick, and no program has met it as a cost. What would un-park it: a game whose spawn path (a per-frame spawner of actors with a record-valued field default) shows the copy in `ldh measure`; then let `unnamed` accept a hardware-layer caller whose own routine is the only one naming the destination.

## 2026-11-29 — Copying tile data into video memory at run time (the names' runs)

What: a way to copy tiles from a `tiles` resource into a background tile slot through the write queue at run time — the background twin of the sprite parts stream (04 §7 ▸ Sprite parts, Revisions 1946/1966), with a builtin such as `loadtiles(source, at, n)`, its queue shape and charge, the interpreter, ldh-gb and the oracle. It is what would let the music app's creature names be run-composed at the fonts' pen positions: all fifteen names are 178 tiles at 14 px, where Stage has 45 free beside its 42-tile name table, and only four names are on screen at once. Found building leaf `0XQYsM`: the fonts leaf made the bar titles runs and could not make the names runs, because a run's columns are unique to its word, so sharing needs the pen to land on the same pixel. Ben, 2026-11-29: "If it's really impossible, just let me know and I'll lean into the monospace" — so the app keeps its cell-spaced names for now and the titles carry the look. What would un-park it: names (or another run of small text) becoming the look's priority again, or the music app's screen sign-off (`e4zM73`) naming the names' spacing, in which case the app's four name slots plus the copy are the plan in `job` (the leaf text is on `0XQYsM`'s note about the run store, or reconstruct it from this entry).

## 2026-11-30 — Reusing the object table for an unchanged sprite

What: ldh-gb sprites.asm skips writing an actor's entries when its position (less the camera), frame, flip and place in the table are all last tick's, since wOAM keeps its bytes between ticks. Why parked: after leaf `RI4cLy` it would save about 350 M-cycles of a still 32x32 portrait's 447 and cost 40 to 70 M on every moving actor of every game (a moving one-object sprite 16% to 29% slower), with about 7 bytes of work RAM a drawable slot and invalidation on absence, scene start and camera, and nothing for cycled scenes (estimates by instruction count, [2026-11-30-object-table-cost.md](2026-11-30-object-table-cost.md)). What would un-park it: a game whose frame is lost to large sprites that mostly stand still, the music app's Stage being the candidate; then opt a kind in rather than test every actor.

## 2026-11-30 — Copies left staged or unrolled after leaves `eG1xAn` and `2xlkxd`

What: three copy shapes keep their old cost. (1) A computed-index record passed to a task, or built into a record construction or a spawn's field arguments, is still staged through temporaries (WRAM spill past eight bytes). (2) A loop whose bounds are read at run time, or that copies a constant 2D array's row or a record array element by element, is not a `CopyTable` (patterns.md Errata 466). (3) A whole-value copy of a constant (`buf = TABLE`) is immediate stores, 5 bytes of code and 6 M-cycles a byte; a block copy would be smaller and slower. Why parked: no game has asked. Un-parks it: a game that spills or overflows on (1), pays measurable M-cycles on (2), or overflows a bank on (3).

## 2026-11-30 — A branchless bool from a button, and the stores left in `platformer.control` (leaf `0NnAAF`)

What: ldh-gb makes a `bool` from a button test with two jumps (calls.rs ▸ `set`: 12 M-cycles held, 9 not, 11 bytes), where rotates and `and 1` would take 5 to 8 and about 6 bytes. Beside it, `pad()`'s `dir` still stores `ldh [hT0 + 2]` and `ldh [hT0 + 1]` (a `bool`-to-`i8` cast that forwarding does not read as a copy; the second store stays because a later `ld hl, $C27E` access reads all twelve temporaries in sm83/temps.rs) and stores `$C037` twice. Why parked: after ldh-opt's across.rs the press and release bools are gone, and what is left on coin8's tick 8 is about 3 to 6 M for the branchless form and 10 M for the stores (counted from the instructions in `cargo run -q -p ldh --example emit_asm -- fixtures/programs/plat.ldh`, section `platformer.control`; not measured), under the leaf's 20 M floor. Step 4.3 bounded the temporaries' pointer rule at 12 M on coin8 and 39 M on the music tick (2026-11-27 build; not re-measured). What would un-park it: a game that makes bools from buttons or compares every tick for many actors, or ROM0 running short where button bools are in bank 0.

## 2026-11-30 — Forwarding across blocks in units that wait (leaf `xIvSHR`)

What: ldh-opt's across.rs reads a private copy in place across blocks only in a script or routine with no wait; a script with a `yield` or `wait` anywhere (scene mains, actor mains) is left whole, and state (fields, `var`s) is never forwarded across blocks. Why parked: entering a block from a resume needs every block reference enumerated across units (resumes, `race` joins, fork branches, `finally` and `when` blocks), and no measurement has shown copies on a hot tick of such a script; no temporary lives across a wait, so only the straight stretches between waits would gain. What would un-park it: `ldh measure` showing copies on a tick of a waiting script that across.rs would remove if its unit did not wait.

## 2026-11-30 — Ship `ldh` through Homebrew

> **Un-parked 2026-11-30 (Ben):** set up as written below: `../homebrew-tap/Formula/ldh.rb`, `scripts/release` and `scripts/release.conf`, with the gbcli dependency fetched over HTTPS, so the SSH points below no longer hold. `0.1.0` was released the same day with `scripts/release`.

What: add `ldh` to `../homebrew-tap/` (this entry first said `../homebrew-cask/`, which was wrong) and release it by that repo's procedure, using gbcli (also Rust) as the model. It would replace the checkout install in the README (`cargo install --path crates/ldh`). Why parked: Ben wants edition 1 fully dialed in first. Un-parks when Ben says it is. Open point to settle then: the build fetches gbcli's protocol crate from GitHub over SSH, which a release build cannot assume.

The example games' ROMs (added 2026-11-30) ride on this: each release should attach them. The tap's `scripts/release` takes an `assets=` key and `scripts/build_examples.py` is the command, but the setup waits here, because the tap's script stops without `Formula/ldh.rb` (`no formula at …`, even on `--dry-run`). When this un-parks, add `scripts/release` (gbcli's wrapper as it is) and this `scripts/release.conf`:

```
formula=ldh
name=ldh
version_file=Cargo.toml
version_line=version = "%s"
version_also=Cargo.lock
check=scripts/hooks/pre-commit
bottle=yes
assets=python3 -I scripts/build_examples.py --out "$RELEASE_ASSETS"
```

What the ROM step does and needs at release time:

- It runs in a fresh clone of the tag and builds `ldh` there (`cargo build --release --locked`; 35 s from an empty `target/` on the M5 Pro on 2026-11-30, the time cargo printed), so the ROMs come from the tagged source, never from Homebrew's `ldh` or one on `PATH`. The tag must already hold the script.
- It uses the releasing machine's `cargo` and `gbcli` (with its RGBDS). Nothing checks that gbcli is the version `ldh` was tested with.
- `gbcli-protocol` can come from cargo's cache: a build from a clean copy of the tree worked with `CARGO_NET_OFFLINE=true`. On a machine without that rev cached, cargo must fetch it over SSH, which needs a loaded key.
- An example that does not build stops the release before any ROM is uploaded and before the Homebrew check, with the tag and formula already pushed; a fix to the game or compiler then needs a new version. All 14 built on 2026-11-30 (`python3 -I scripts/build_examples.py`).
- The ROMs upload after the bottle, so a bottle build that fails (say on the SSH fetch inside Homebrew's build) holds them back too.

## 2026-11-30: a ceiling or wall contact in `std.platformer`'s `Hit`

**What:** `Hit` reports `ground` but not that a jump met a ceiling or a walk met a wall; Cat Climb's author saw only `vel.y` become 0.

**Why parked:** one game asking is not enough to grow the std library, and `ldh help std.platformer` now says what a `solid` tile does.

**Un-park when:** a second game needs the contact, or an author again loses time to a silent stop.

## 2026-12-01: a part's shift keyed by a later part, and a per-variant override (leaf `oKMkVI`)

**What:** a `shift` is keyed by a variant of the sprite's **first** part and may leave variants out with `except`; it cannot be keyed by a middle part (a trick that moves with the hat worn) or give one variant of the part its own offset beside the rest (a feather that rises 1 pixel less than the other tricks).

**Why parked:** the art's data (`NAME-shifts.json` of the Stuffie Shuffle creatures) needs neither: its offsets depend on who is worn, the pose and which part, and a trick is either on the head or fixed. A middle-part key would put that part in the mask of every slot the shift touches, which the first part's key does not (04 §7 ▸ Sprite parts ▸ Shifts), so it costs index entries the data does not ask for.

**Un-park when:** art needs an offset that depends on a part other than the first, or a trick whose offset differs from its siblings'. The override is `shift who.froggy (…) only (feather)` beside the general rule; the middle-part key needs the mask rule above first.

## 2026-12-01: pixel text, fonts and `dmg` sheets in the pure art converter (leaf `DTSe8g`)

> **Partly done 2026-12-01 (leaf `808MKM`):** pixel text and `dmg` sheets are read (gbcli-pixeltext, pinned beside gbcli-protocol) and the plan moved to `ldh-plan`, which a wasm host reaches. Only fonts (`.yaff`) remain: `shmup` and `adventure` are refused by name for theirs. The text below is the state before.

**What:** `ldh-art` reads PNGs only. A game with a `.pixels` image, a `.yaff` font or a `dmg` override sheet is refused by file and feature, so the browser player cannot show 8 of the 15 art-bearing examples (haiku-platformer, haiku-rogue, haiku-shmup, paint, racer, rogue, shmup, the band fixture) or any game with a font. The plan code (`ldh-assets` `plan`) also stays in a host crate that touches gbcli, so a wasm host cannot yet build a `Request` from a program.

**Why parked:** the leaf's scope was PNG assets, and a reader for gbcli's pixel text (its `gbcli-pixels` crate, about 800 lines, which also pulls the `png` crate) is a dependency or a port decision, which is Ben's.

**Un-park when:** the browser player leaf starts, or a game people want in the browser uses pixel text or a font. Then: port or depend on the pixel-text reader, add a `.yaff` reader, move `plan` out of `ldh-assets` into a pure crate, and extend `art_differential.rs` (its game sweep already lists the gap by name).
