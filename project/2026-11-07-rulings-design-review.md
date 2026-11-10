# Rulings on the design review (2026-11-07)

Ben's rulings on the decisions raised by the [design review](2026-11-07-loadhigh-design-review.md) ▸ For Ben to decide, by the design's [open questions](design/11-open-questions.md), and by the five semantics defaults in [04-semantics.md](design/04-semantics.md) ▸ Rulings. They bind the revision (job leaf `U33DLI`). Ruled in conversation on 2026-11-07, after the main thread explained each trade-off; the reasons are recorded with each ruling.

## From the review

1. **The oracle's interpreter runs the typed source, as ruling 3 said** (review F9). It is an interpreter over the typed AST, independent of the Céu lowering, so the ROM against the interpreter is a real differential test of the lowering, the frame layout, the scheduler order and the raster schedule. The design's LIR interpreter is withdrawn. *Why:* it is the most rigorous of the three options and also the smallest, with two executors instead of three. When the two sides disagree, someone must work out which one is wrong; finding those disagreements is what the oracle is for. An LIR-level debugging aid can come later if mismatches prove hard to localize.
2. **Only the hardware layer is written twice** (review F9). DMA, the write-queue drain, the interrupt handlers, the link byte exchange and the SRAM copy are RGBDS asm with a Rust model. Menus, `say`/dialog, fades, flicker and the streamer's logic are written once, in LoadHigh `std`, like the kernels. *Why:* a Rust model exists only because a service is written in asm; a service written in LoadHigh runs on the interpreter as source and compiles for the ROM, so it has one source and the oracle tests it. *Who decided:* Ben asked the main thread to choose; this is the main thread's call. It can be reversed per service: one that a spike shows is too slow moves to asm with a model, like a kernel's `asm` hatch.
3. **Edition 1 is cut to a proof slice** (review F14). Pong, Sokoban and the one-screen platformer (games 1–3) go from source to ROM through the oracle first; the language grows to the other six games by spikes, not by design pages. *Why (Ben):* a fast iteration cycle on the language design. A small subset proves the design sooner, and expanding genre by genre shows what breaks and why, without evolving many kernels at once. Edition 1 evolves two kernels, grid moves and platformer physics; Pong needs none.
   - **Still required:** the other six games must stay expressible on paper (the transcription spike), so a flaw in the core is caught before it is built on. The display and timing mechanisms (review F1, F7, F8) stay in scope: Sokoban's level redraw needs atomic commits, and the platformer's top HUD needs the interrupt plan.
   - **Deferred to [backlog.md](backlog.md), each with an un-park trigger:** language editions and `fix --edition` migrations; `ldh undo`; `fuzz`; `.pix` and its PNG codec; `asm` `cycles <=` verification; link play (rulings 4); `both` builds (ruling 5); style lints such as L-SATURATE-SCORE; `ldh measure` reconciliation until S5; `ldh play` (open question 4); a tick divisor (open question 9); a tree-sitter grammar (below).
4. **Link play is out of edition 1** (review F13). gbcli can't run two linked Game Boys, so it can't be oracled yet. The semantics sketch stays; the un-park trigger is a gbcli leaf for two linked machines. Falling blocks' versus mode (T6) waits for it.
5. **No `both` builds in edition 1; spec A6 is out of edition 1** (review F23, open question 6). DMG first; GBC palettes are declared, validated data. The top-down game, the only one needing GBC, is outside the proof slice.
6. **Logic operators and the conditional expression use the familiar spelling** (review F17). `&&`, `||` and `!` are canonical, and the conditional expression is Rust's `if c { a } else { b }`. `and`/`or`/`not`, `a if c else b` and `c ? a : b` are fixable diagnostics that `ldh fix` rewrites. *Why (Ben):* this spelling is the easiest to guess, per ruling 1.
7. **A callee changes a caller's record through `inout`, with `&` at the call site, as in Swift** (review F2): `proc step(inout body: State, k: Body)`, called as `step(&hero_body, HERO)`. *Why:* LoadHigh never stores references, so Rust's `&mut T` would read as a storable reference; Swift's form says exactly what happens, and Ben, a Swift developer, found it the most natural. The main thread adds Swift's **exclusivity rule** as direction to the designer: passing the same record twice, or passing a global the callee also reaches, is a compile error, which keeps the SM83 code simple and the oracle exact.

## The design's open questions

All accepted as the designer recommended, except where the cut above makes them moot:

1. Braces with newline-terminated statements. The reviewer agreed.
2. Three callables: `fn`, `proc` and `task`. The reviewer agreed.
3. The PNG codec: moot in edition 1, because `.pix` is deferred.
4. No `ldh play` in edition 1. Humans play the ROM in SameBoy.
5. gbcli gains an `assets` protocol op (a gbcli leaf); until then a spike may prototype against `build`'s files.
6. DMG first; see ruling 5 above.
7. MBC5 only.
8. Kernels are written in LoadHigh, with `asm` hatches where a spike says so. The reviewer agreed.
9. No tick divisor in edition 1; backlog.
10. The three spec errata are corrected in [bakeoff/specs.md](bakeoff/specs.md), each as a marked correction: the raster road anchor, the RPG example's damage line and 37-column message, and Q3's wording.
11. The main thread writes the learnability spike's two unseen specs after the primer is frozen.
12. Done: the repo was renamed `loadhigh` on 2026-11-07.
13. `.pix`: moot in edition 1.

**`goto` keeps its name.** Ben asked whether `goto` carries the baggage of "goto considered harmful". It doesn't in the way that matters. That critique is of jumps to arbitrary labels, which tangle control flow. LoadHigh's `goto` can only name a scene. It ends the current scene, running its `finally` blocks, and starts the named scene fresh, a structured state-machine transition. Bake-off agents wrote it unprompted in all nine games, and a target that isn't a scene is a compile error.

## The five semantics defaults

Rulings 1, 2, 3 and 5 of [04-semantics.md](design/04-semantics.md) ▸ Rulings are accepted as recommended: spawn and `goto` take effect next tick; events are synchronous with a compile-time depth bound; integer overflow wraps, with a `+|=` saturating add (Zig's spelling); inexact literals warn and `ldh fix` rewrites them. **Ruling 4** (over-budget background writes lag rather than tear) **waits for the revision**: the review found no hardware mechanism behind it (F1). Ben rules on it once the revision specifies one.

## Tooling and license

- **The normative grammar becomes executable with [Lark](https://github.com/lark-parser/lark)**: one Python script in `scripts/`, with Lark pinned in PEP 723 inline metadata and run through `uv run --no-cache`. Every fenced `ldh` block in the design is parsed mechanically. The design's grammar part embeds or links the Lark file, so there is one grammar and no twin. *Why Lark:* it reads almost exactly like EBNF, it parses an ambiguous draft and also reports LALR conflicts on request, and it iterates fastest. The alternatives: pest is a PEG, which silently resolves ambiguity; lalrpop needs a cargo project and its own lexer; bison is old and needs a separate lexer; tree-sitter needs a hand-written C scanner for newline termination. The production parser stays hand-written Rust, per [06-compilation.md](design/06-compilation.md). **A tree-sitter grammar is backlogged** for editor highlighting.
- **License: MIT**, matching gbcli.

## Second round: the revision's questions (2026-11-07)

Ben ruled on the questions in revision 1's [11-open-questions.md](design/11-open-questions.md), after the main thread explained each.

1. **Semantics ruling 4: errors by default, tearing as an author's opt-in.** A background commit group larger than B, written with neither `cut` nor a `double` map, is an error by default: at compile time when its size is constant, a debug error in the interpreter when it isn't. An author may opt in to tearing for a block or for a whole scene (spelling the designer's; sketched as `allow tear { … }` and `scene Boss allow tear { … }`). Inside it the commit trickles out over several VBlanks in order while logic keeps running at full rate; the trace still counts each `tear`, and the oracle doesn't treat an opted-in tear as a failure. *Why (Ben):* the author should be in control; the author may like the visual effect, or want full speed and not mind a glitch during one transition or fight. Lag without tearing stays what `cut` and `double` give.
2. **Record construction is call-shaped with Swift's labels: `Stats(hp: 12, atk: 3)`**, and likewise `spawn Ball(pos: (76, 68))` and kernel configs. This overrides the revision's `Stats(hp = 12)`. *Why:* `name: value` is how TypeScript, Rust, Swift, C# and JSON pair a name with a value, and how LoadHigh's own manifests already read (`target: dmg`); the rule becomes "`=` only assigns, `:` always labels". The `=` form is a fixable diagnostic. Ben asked why `=` had been recommended over his Swift instinct; on reflection the main thread found no LoadHigh reason for it.
3. **Go's `else` rule is kept:** `} else {`, `} with {` and `} finally {` share a line; D-ELSE-ON-NEW-LINE is fixable.
4. **`goto` blanks the screen by default, with an explicit opt-out for seamless scene changes** (spelling the designer's; sketched as `goto Room2 seamless`). Under the opt-out, the new scene's first frame goes through the normal write budget or draws into a `double` back buffer, and ruling 4 above covers a first frame that doesn't fit. *Why:* Ben asked whether the implicit cut made an invisible room change impossible; as proposed it did. Rooms that scroll into each other still belong in one scene with camera streaming.
5. **B is one measured constant for edition 1**; a per-game override (`game { writes: N }`) is additive and waits for a game that needs it.
6. **Accepted as recommended:** 55 reserved words, the rest contextual; edition 1's one-row top HUD is the window plus a line-8 LYC split; the `std` services (menu, say, fades) are not spike-measured until the RPG un-parks; if S6 runs before `ldh check` exists, an agent on a third model renders its diagnostics by hand.
7. **`interegular` is a dependency of the grammar checker** (revision 1's last open question). It is pinned as `interegular==0.3.3` beside `lark==1.3.1` in `scripts/ldh_grammar_check.py`'s inline metadata, so the strict build also rejects two terminals that can match the same text. It is used only by that script and never shipped.

## Third round: the design check's questions (2026-11-07)

Ben's rulings on the three items the [design check](2026-11-07-loadhigh-design-check.md) raised for him.

1. **Kernels accept the author's actors through field-only protocols, as in Swift** (check C3). A protocol lists required fields (`protocol Pushable { cell: Cell }`); a kind declares conformance right after its name (`actor Crate: Pushable 16x16 sprite crate { … }`); a parameter of protocol type accepts any conforming actor, read-only or `inout`. `Actor` is the root protocol every kind conforms to, with the built-in fields. Protocols carry no methods in edition 1, since methods would need dynamic dispatch. *Why:* Ben asked what Swift teaches here. A list of kinds is a closed union, and a protocol is the open, named version. Because LoadHigh compiles the whole program at once, the compiler knows every conforming kind and can place a protocol's fields at the same offset in each, so access costs what a concrete kind's does, with neither Swift's specialized copies nor its existential boxes [I: a kind conforming to several protocols may not get shared offsets in all of them; the fallback is a per-kind offset table, which S7 measures]. It covers every place the check found: `std.grid`, the top-down `talk`, flicker over pools, `menu targets`, and the sprite-table build. Ben asked whether this is the first type decorator. Declarations already take trailing modifiers for layout and storage facts; conformance is the first relationship between types, and it gives `:` its third Swift meaning ("has type", "is labeled", "conforms to").
2. **The top-HUD split fires at LYC = 8N − 1 and writes during that line's HBlank, hiding the window with WX rather than toggling LCDC** (check C4). It replaces the line-8 trigger in the first round's item 6; the HUD itself is unchanged. S3(d) gains a split-latency FAIL branch.
3. **The window may share a `double` map** (check m9). The design's ban was conservative, not physical: either tilemap can serve the background or the window. The two background buffers keep clear of the window's rows, so `goto X seamless` also works in scenes with a HUD or dialog window.

## Fourth round: Revision 2's questions (2026-11-07)

1. **Actor and protocol-typed parameters are writable without `&`, like Swift class instances** (Revision 2's 11 ▸ 1, option a). This revises the third round's "read-only or `inout`" for protocol-typed parameters. Records keep `inout` + `&`; the effect checker still infers and reports every write. *Why:* `inout` can't be held across a wait, so under the literal ruling a task that animates or talks to an actor over several frames (`grid.slide`, `talk`, `die`) couldn't write it; and part 3 already treated actors as identities. Ben asked whether conforming to `Pushable` is what adds the mutability. It isn't: being an actor (a reference type) does. Conformance only decides which fields a protocol-typed parameter can reach. *Not ruled:* a per-field read-only marker in protocols, like Swift's `{ get }` (e.g. `let cell: Cell`), is a possible refinement.
2. **The write budget is two measured constants, B and E** (Revision 2's 11 ▸ 2): B bytes per frame, and E byte-equivalents charged per queue entry, both measured by S3(a) and never set by authors. This refines the second round's "one measured constant".

## Fifth round: the handoff's open items (2026-11-07)

1. **`actor` keeps its name.** It means the game-engine sense (an object in the world, as in Unreal's Actor), not Swift's concurrency actor. *Why:* the question came only from Ben's own reading of the word; nothing in the design depends on isolation, and S6 still watches for agents who assume Swift's meaning.
2. **A protocol field can be marked read-only with `let`, Swift's `{ get }` in LoadHigh's spelling**: `protocol Talkable { let name: text, mood: Mood }`. A bare field stays writable through a protocol-typed reference, as the fourth round ruled; a `let` field can only be read through one. A conforming kind declares the field as usual. *Why:* Ben liked the refinement for being Swift-like in meaning, and chose `let` over Swift's literal `{ get }` because many languages now use `let` and it reuses a word LoadHigh already reserves, with no braces inside a field list. It also lets the exclusivity check treat those fields as reads.

## Sixth round: S4's design questions (2026-11-07)

From [the S4 transcription](2026-11-07-spike-s4-transcription.md) ▸ Design changes this needs.

1. **A scene declares its map statically, `map well` in the scene's body** (G21), beside `hud` and `messages`. *Why:* budgets, spawns and the window check need each scene's map at compile time, and the scene-start cut draws it; Ben chose to roll forward with it and see whether a game hits its limits, with `show map` in the backlog. The keyword-phrase form (no `:` or `=`) follows LoadHigh's convention, now stated in 01 ▸ Surface decisions.
2. **A scene's field is bare inside the scene and qualified outside it, `Level.won`** (G26). *Why:* Swift's implicit `self`; code outside the scene says whose state it touches.
3. **In a task, `while … max N` counts the iterations since the last wait** (G9). *Why:* the bound exists to bound one tick's work; a whole-loop count can be exhausted by legal input. Ben deferred to the main thread's recommendation.
4. **The shmup's pattern tasks go to the backlog** (G40), with pool-typed parameters.

Applied without a ruling, as plain corrections: `std.bands` for `std.raster` (G52), `hurt(&foes[t].hp, d)` in S4's list (G2), the blocks panel on the background (G14), and E2's exception stated in 02.

## Seventh round: `let` and `var` (2026-11-07)

1. **`let` binds a constant and `var` a mutable local, as in Swift.** At the top level `var` stays program-wide storage; a protocol field marked `let` is read-only; bare fields in actors, scenes and protocols stay mutable, so mutable is the default and `let` is the marker. Assigning a `let` is D-LET-REASSIGNED, fixable to `var`; an unwritten `var` local is the lint L-VAR-NEVER-MUTATED, fixable to `let`. *Why:* the main thread noticed that part 3's `let x = 0; x = 300` made `let` a mutable local while the fifth round made a protocol `let` read-only, one word with two meanings that a Swift-trained agent would trip on; Ben preferred two words over JavaScript's three. The grammar gained a local `var` statement, and nineteen reassigned `let`s in the S4 corpus became `var`.

Noted, not ruled: `const` (top-level compile-time constants, usable in sizes) remains a third word; folding it into a top-level `let` that must be compile-time is possible, and the S4 corpus's usage should decide.

## Eighth round: keep an NES target possible (2026-11-07)

1. **Edition 1 must not close the door on an NES target**, the closest machine and the most likely second target. No port is planned. *Why:* the language's model (waiting scripts, the three callables, scenes, pools, the oracle) is target-neutral, and keeping Game Boy facts out of its words is cheap while the design is paper. Applied through the portability audit (job leaf `eyPDLd`) and an NES 2 KB RAM paper figure asked of S1.

## Ninth round: `let` for constants, and map sets (2026-11-07)

1. **`let` replaces `const` at the top level.** A top-level `let` is a compile-time constant in ROM; `const` stays reserved and is D-CONST-SPELLING, fixable. Two words remain: `let` never changes (ROM constant, local constant, read-only protocol field) and `var` can (program-wide, local). *Why:* no code runs at LoadHigh's top level, so every top-level initializer is compile-time and `const` carried nothing the position doesn't; Swift spells it `let`, and Ben wants one word per meaning.
2. **A scene's map may be chosen from a known set: `map LEVELS[level_no]`**, with `LEVELS` a top-level `let` array of map handles, indexed once at scene start; budgets are over the set's worst case and spawns are the union. *Why:* Sokoban and the scroller choose their level's map at scene start (S4's residual G21), the limit Ben expected the sixth round to meet; this keeps every map a scene can show known at compile time. `show map` (mid-scene swaps) stays in the backlog.

Noted, not ruled: a pool's capacity is a literal in the grammar (`Shot[8]`); whether it may name a top-level `let` is open.

## Tenth round: spike follow-ups (2026-11-07)

Ben accepted the main thread's recommendations.

1. **A pool's capacity may name a top-level `let`** (`pool shots: Shot[MAX_SHOTS]`). *Why:* a top-level `let` is a compile-time constant since the ninth round, and it is what an agent writes.
2. **R15: a 256-scaled `SIN` table, and a bound of 4/256 per aim component for later runs.** S2's FAIL stands as recorded; this is the design change it calls for. "Every spec constant exact" is dropped, since ruling 5 already accepts inexact literals with a warning. *Why:* the 256 table is free and halves the error; the remaining error, 0.014 px a frame, is invisible, so the old bound was stricter than any game needs.
3. **S3(c)(d)'s gaps, as fixes:** the split's registers are restored on every frame, lag frames included; **B = 170**, measured with the STAT work (E = 5); the tear count is kept in constant time from a running count at append; S3(c)'s impossible 10-objects-on-96-lines setup is restated as the two-ROM run it was; `ldh budget` charges 67 M per band line.

## Eleventh round: S1's open items (2026-11-07, fourth session)

Ben accepted the main thread's recommendations.

1. **Owners run in slot order** (S1 D7): the scene, then kinds in declaration order, single and pooled alike (a single actor is a one-slot pool), slots in index order, and a spawn takes the lowest-numbered free slot. Applied to 04 §3 and §6.
   > **Corrected 2026-11-07 (main thread):** the first wording put single actors before every pool. That is not the walk Ben chose ("pool order, then slot number", the one S1 measured, which walks Pong's `Ball` as a one-slot pool after `paddles`); S2's Pong comparison found the disagreement at tick 96. The wording was the main thread's error, not a new ruling. *Why:* it is the walk S1 measured, it needs no order list, and the interpreter reproduces it exactly; "spawn order" diverged from it as soon as the platformer's legend spawned a walker before the hero.
2. **`goto` does not clear the screen** (S1 D8): the old scene's background, window and tiles stay until the new scene draws, and a scene with no `map` that writes no background in its first tick gets W-SCENE-INHERITS-SCREEN. Applied to 04 §3 and 08. *Why:* cheapest, and nothing happens behind the author's back; a fresh screen is the scene's `map` or a `cut`.
3. **R16: the compiler names every section for its source and maps linker messages through that name**, and guards `$0000–$00FF` (S1 5Q9 and its silent null-trail case). Applied to 06. R16 is a FAIL with this fallback adopted.
4. **Process for the two open design decisions** (the scheduler's cost and the `double` flip delay): if the recommendation and its independent breaker agree, the main thread applies the change, marked as approved under this rule pending Ben's read; a disagreement waits for Ben in plain terms.


## Twelfth round: S4(2)'s gaps, the kernels' gaps, and the FAILs (2026-11-08, fifth session)

Ben accepted the main thread's recommendations, including the places where they break from the findings' (marked *against the finding*). Sources: [S4(2)](2026-11-07-spike-s4-typecheck.md) ▸ Design gaps, 05 ▸ std.platformer and std.grid ▸ The bodies, [S7](2026-11-07-spike-s7-kernels.md), [S5](2026-11-07-spike-s5-budgets.md), [S0](2026-11-07-spike-s0-e2e.md), the [portability audit](2026-11-07-portability-audit.md).

**The language (S4(2)'s G-1..G-7).**

1. **G-1:** an actor spawned by a map's legend counts as killable for the across-a-wait rule only when the map is larger than the screen (streamed). *Why:* only streaming despawns; the rule as written blocked Sokoban's own `grid.slide`.
2. **G-2:** `==` and `!=` on records, field by field, when every field is comparable; an actor reference inside compares by identity, never followed. Unions stay with `is`/`match`. *Why:* records hold plain values, so the compare is a fixed-length, early-exit byte compare (a `Cell` is 2 bytes), not a deep walk.
3. **G-3, *against the finding*:** asset handles (`map`, `picture`, and the other kinds) are **run-time values**: a read-only reference to the asset's ROM description, storable in a `let` array, a `var` or a field and passable to a `fn`. Bare `map` inside a scene is the scene's current map; `Level.map` outside. What a scene can *show* is still a known set (ninth round 2 holds: `map NAME` or `map LETARRAY[i]`), so budgets stay worst-case over it. The compiler specializes a handle known at compile time (S7's Lever 1). Supersedes 03 ▸ Asset handles' "compile-time names". *Why:* `LEVELS` already treats maps as values; this also covers the RPG's `blit(foe_kinds[k].art)` with no second mechanism.
4. **G-4:** a tile kind is a comparable value typed by its tileset (never a bare integer, never mixable across tilesets); a tileset and a sprite's frame list are arrays of their names, indexable by an interpreter-checked `u8` (`block.frames[k]`). *Why:* keeps asset typos compile errors while allowing choice by number.
5. **G-5:** a single kind's bare name (`Hero`) is a reference to its one actor, under the same `Hero.alive` guard `Hero.pos` needs. A single kind is a singleton that may be absent.
6. **G-6:** `Dir?` is allowed, the one optional value type; it must be narrowed before arithmetic. *Why:* a `none` member on `Dir` would be a hole the checker cannot see.
7. **G-7, partly *against the finding*:** explicit `as` converts an integer to an enum or table row (interpreter-checked) **and** a `bool` to 0/1 (exact). Never implicit. *Why:* the risk of casts is hiding bugs, and `as` hides nothing; `held.right as i8 - held.left as i8` is the clearest axis.

**The platformer kernel (PG-1..PG-5).**

8. **PG-1:** `props_at(map, cx, cy) -> TileProps` as 05 states it, **plus** `tile_at(map, cx, cy)`, which returns the cell's tile kind (rule 4's type). `exit` joins the standard property names. `std.grid`'s `push` drops its `props` parameter (GG-1).
9. **PG-2:** a hitbox smaller than its sprite sits bottom-centered by default.
10. **PG-3:** shifts keep the left operand's type; a `fn` whose body is one shift is the accepted floor-division spelling (or the lint is silenced at the site), as recommended.
11. **PG-4, *beyond the finding*:** the platformer kernel's maps are `cell 8` in edition 1, with a diagnostic for another cell size. This fixes the **tile** size, not the hero's (as far as the main thread knows, GB Studio also collides on an 8×8 grid with 16×16 actors). The kernel's loop bounds must come from the declared hitbox rather than assume at most 16 px, so a 24- or 32-px character works.
12. **PG-5:** `max N` counts per entry to the loop; a nested loop's bound is the product.

**The grid kernel.**

13. **Beyond the basics. GG-3:** a shoved crate **glides** beside the mover: `push` returns the shoved actor (`Pushable?`) and the slide moves both. **GG-6:** an actor that cannot be pushed **blocks** a move, through a protocol `push` walks apart from the mover's (a `Blocking`, say) so exclusivity holds. GG-1, GG-2, GG-4 (precondition plus the compile-time check), GG-5 and GG-7 as recommended.

**The FAILs.**

14. **S7:** a scene-change tick does not count against the 60% tick budget, and every scene change runs behind a cut or fade with the display off, where a slow tick cannot be seen. The order of work for the budget: (a) optimization passes over LIR, which help every game: inlining small `fn`s, specializing compile-time-known values (Lever 1), narrowing loop tests whose range is provably 8-bit, and register argument passing between calls made together; (b) Lever 2, the kernel restructure; (c) the OAM tail clear; (d) a cheaper text and `settile` path (digits written as tiles, not built as strings); (e) `asm` with a `model` for `step`, only if still over. Streaming is a runtime routine (one 18-tile column per 8 px scrolled, splittable over two frames), with despawn off-camera; **the acceptance test for (a)–(d) is the scroller fitting with streaming.** S7's FAIL stands, with this fallback adopted.
15. **S5:** the static cycle estimate stays, labeled an **upper bound**; exclusivity facts the compiler already has (tile-property exclusivity, once-only scene start, handlers that cannot share a tick) are added as they come; `ldh measure` is the authoritative figure. **Memory placement is S7's rule:** each owner starts on a 16-byte boundary, each ring and `ram` map shadow on a page, and no slot crosses a page; it replaces 06's "pools page-aligned". OAM reports the spawn-derived worst beside the capacity bound. *Why:* the rule is internal to the compiler, so it restricts no author, and it is the cheaper of the readings (616 against 1,128 bytes on the platformer); the model is then exact. S5's FAIL stands, with this fallback adopted.
16. **S0, opposing directions:** phase 1 reads Up+Down (or Left+Right) held together as **neither**, and the ROM enforces it, so the interpreter, emulators and hardware agree; a key script that presses both is an error. The platformer's "both brakes" case goes away. *Why:* a d-pad's rocker prevents it, but worn pads, the Super Game Boy and keyboard emulators can report both (gbcli masks to Up and Right).
17. **Spec A5** is loosened to **32 ± 4 frames**, which covers the 36 measured for a fading cut that loads tiles.

**Smaller rulings.**

18. **Animation:** assigning a *different* `anim` restarts the cycle at its first frame; assigning the same one is a no-op (so the corpus's `if self.anim != run` guard is unnecessary). Actors frozen by `suspend others` stop animating: frozen means fully frozen; no idle animation is implied.
19. **Grammar:** the checker rejects scene-only settings (`map`, `hud`, `messages`) inside an actor. **Principle:** the toolchain never silently ignores input it parsed; every construct has a meaning or a diagnostic.
20. **NES:** the target itself is in the backlog (eighth round holds). Done now, because it is nearly free on paper: R1 (raw registers into `std.hw.gb`, reached by `use`), R2 (`asm` bodies tagged by target), R3 (`raster road scroll.x`: the band's name apart from what it moves), R5 (`bank` takes a named group), R6 (the sprite override takes any target name), R7 (link, when un-parked, is `std.hw.gb.link`), and **R4 *against the audit*: `win` is renamed `fixed`**, since `win` reads as winning beside `wait until won`. 04 is reworded in target-neutral terms (blank frames, the target's limits); the rest of R0's prose moves wait in the backlog. The target seam (06/07/09, `--target`) stays.

21. **The adventure kernel (`std.topdown`, GB Studio's "Adventure" scene type) is not in edition 1**; it is held for the next set of kernel development, with its signatures as 05 states them. *Why:* building it is roughly the platformer's work again (bodies, S7 and S2 runs), and edition 1's three games do not need it.

**Follow-ups to the apply agent's report (same day).**

22. **The expression `max` rule is accepted**: a `while` bound in a `fn` or `proc` may use literals, top-level `let`s, pure `fn`s over them, and parameters every call site binds to such values; the compiler specializes per distinct value, and anything else is D-LOOP-BOUND-NOT-CONSTANT (03 ▸ Callables). *Why:* it is the smallest rule that lets the platformer's loop bounds follow the declared hitbox (ruling 11).
23. **`goto X seamless` is charged to its tick, and the compiler checks it**: the change's own cost (union clear, initialization, `finally`s) is static, so over the budget it is D-SEAMLESS-OVER-BUDGET; fitting alone but not with the issuing block's loose upper bound is W-SEAMLESS-MAY-EXCEED (06 ▸ Budgets, 08). *Why:* ruling 14's display-off exemption cannot cover a change that keeps the display on, and Ben asked that an over-budget seamless change be caught at compile time.
   > **Corrected 2026-11-08 (Ben):** both are **warnings**, never errors, and the threshold is the **full frame**, not the 60% gate: W-SEAMLESS-LAG when the change's own cost alone exceeds the frame ("this change holds the screen for N frames"), W-SEAMLESS-MAY-EXCEED when it fits alone but not with the issuing block's upper bound. The first wording made it an error against 60%, which was the main thread's mistake: running long is slowdown (a held frame, with interpreter and ROM still in step), not a wrong result.
25. **No cycle figure blocks a build.** The 60% figure is a gate on the toolchain itself (R7, checked on the reference games so a slower compiler or kernel is noticed), not on an author's program. For authors, `ldh budget` reports each scene's cycle upper bound against 100% of the frame with a 60% headroom line, `ldh measure` reports actual lag frames, and a measured worst tick over the frame is a warning. `--deny-warnings` makes any of these blocking for a project that wants it. *Why:* an overrun is a brief slowdown, which some games accept; the static bound is 1.6–1.8× high (S5), so an error on it would refuse games that fit.
24. **GG-6's price is accepted for now** (a `Blocking` kind cannot be moved by `push`, and two movers cannot block each other), with a standing instruction: **watch for places where the engine's design constricts what a game can do**, and record each one in the backlog with what would lift it. *Why:* no edition-1 game is affected, but each such price narrows what authors can make; S6's CANNOT count and the conviction review are where they surface.

26. **`animtiles`: grouped bases step together; separate declarations are staggered.** One declaration may animate several tile kinds in lockstep, one frame list per base (`animtiles waterfall (fall_top1, fall_top2) (fall_body1, fall_body2) every 4`); every base in it steps on the same tick. The compiler gives separate declarations fixed offsets in declaration order, so their steps fall on different ticks wherever the rates allow; both executors use the same offsets. The budget is then each tick's actual steps, not every declaration at once. *Why:* the agent that specified `animtiles` found that with every declaration counting from scene start all of them coincide, so three `cell 16` animations exceed B whatever their rates; staggering fixes that, and grouping keeps a picture that spans several tile kinds from tearing. A tile kind always stays in sync with itself, since every cell shows the same tile. Supersedes the backlog's author-written phase offsets.

27. **A legend spawn sets the actor's `pos` to its cell's top-left pixel** (S4's G23, open until now). *Why:* the S6 primer review found the primer's example silently depending on it; top-left is how a cell's position is already written (05 ▸ std.grid's precondition).
28. **`&&` and `||` short-circuit, left to right.** *Why:* the design never said, one S6 error program (07) depends on it, and it is the convention every agent knows from C, Rust and Swift; it also makes `i < n && a[i] != 0` safe.

Still open: the two order questions 04 carries (an `emit` into a later actor's waiting handler, and "generation changed" for a slot killed mid-`for`), to pin when S2 or S0 builds a case. The five decisions the fourth session made while Ben was away were accepted in the thirteenth round.

## Thirteenth round: the fifth session's open items (2026-11-08, sixth session)

Ben ruled at the start of the sixth session, before the S6(3) run.

1. **The fourth session's five decisions are accepted**: the compiled scheduler walk (Eleventh round 3), the `double` drain once per tick (Eleventh round 4), the actor-order wording correction, keeping 04's `rand` (S1's LFSR an erratum), and S3(e)'s count of two white frames for a fading cut. The design's "pending Ben's read" marks become accepted.
2. **`animtiles` offsets are assigned in order of rate, smallest first, source order breaking ties** (amends Twelfth round 26, which took source order). *Why:* first come, first served in source order let an author's ordering decide whether declarations collide (every 4, every 4, every 2 collide; every 2 first fits all three); smallest rate first fixes that case with no search and is still a rule both executors state in one line. An exact optimum stays out (a search).
3. **A bare variant pattern does not match a variant with a payload.** `Heal => …` against `Heal(target: …)` is an error with a `fixable` edit to `Heal(_)`, so there is one spelling and an agent's slip is fixed mechanically. (The frozen S6 catalog predates this; if an S6 subject writes it, the finding records it.)
4. **A legend spawn of a kind with a `cell` field (`Gridded` and its refinements) sets `cell` to the legend cell's grid coordinates**, alongside ruling 27's `pos`, so a grid actor starts aligned.

Not raised, standing as written: a `goto X seamless` reset over B is D-ANIMTILES-OVER-BUDGET (an error, since writes over B break atomicity), and D-ANIMTILES-BASE-TWICE.

## Fourteenth round: the sixth session's open items (2026-11-09, seventh session)

Ben accepted every recommendation the sixth session's handoff (`project/2026-11-08-handoff-2.md`) and the seventh session put to him.

1. **S6's FAIL is answered with its FAIL changes, then a re-run.**
   - **The primer** gains what the inventions point at: `sfx` and `play`; a spawn with arguments; a write through a narrowed handle; a top-level `var`; interpolation in `center`; and "after `spawn K` in the same owner" in place of "after spawn K there".
   - **R6's primer cap rises from 1,500 to 1,650 tokens** (by `python3 -I scripts/tokcount.py`, its regex approximation), about 10%, so the additions fit after the cuts. Restating what the example already shows is cut first.
   - **INVENTED counts distinct assumptions, and a correct guess counts.** Each guess, right or wrong, marks a gap in the primer, which is what the criterion measures. The bar stays at ≤ 3 per game.
   - **Surface changes:** `if let k = spawn K in ks { … }` is legal (S6 gap 5); `hud` and `messages` become reserved words (R24's fallback, "reserve more words"; S6 gap 8); the guard rule for a single kind covers writes as it covers reads (S6 gap 1).
   - **Crossing's spec is fixed** (its row-0 HUD needs 23 columns), and S6(3) re-runs on a re-frozen primer with fresh agents, the same two specs and a third unseen one written by the main thread after the freeze.
2. **Open question 6: B stays 170.** A tick in which both lanes drain is charged a fixed lane switch of 14 bytes, so that tick's budget is 156, the figure S3 measured passing 600/600 (59 M ÷ 4.5 = 13.1, rounded up; the recommendation said "about 13", which would leave 157, unmeasured); F becomes 12. A game without a `double` map, or a tick with one lane, pays nothing.
3. **Open question 4: of two `suspend others` issuers in one tick, the first in walk order wins.** A later issuer that tick is frozen from that statement, and its suspension begins when the first ends.
4. **Open question 5: a slot's death ends its suspensions.**
5. **Qf7 (S0's Up+Down criterion) is reworded**, counted as a FAIL with fallback per part 10: "zero divergences on the unmodified pair over the registered scripts that hold no opposing directions; a script that holds them is refused as D-KEYS-OPPOSING; the neither rule agrees between the interpreter's phase 1 and the ROM mask over all 256 samples, with a mutant caught."
6. **The sixth session's two calls are accepted:** in a pattern a single name resolves to a variant before a binder, as in Rust (03); and the referee rulings of S6's run (relay log).
7. **R20: `ldh oracle` reports a per-tick write log beside `at`.** `at` cannot name the statement of an order divergence between handlers that never wait; S0's per-tick list of which statement wrote each compared field, recovered on the ROM by write watches, can. The trace's `at` stays.
8. **R8 and R22 are accepted in writing.** R8 waits for S8, which needs the front end. R22's "re-read against S0's cost" is dropped, since no finding records that cost.
9. **04's order questions (R13):**
   - **A wait counts from the tick after it is entered, whatever the owner order.** A `wait N` (or `yield`) entered in tick t through an `emit` resumes in tick t + N (t + 1), even when the walk reaches the waiting record later in tick t.
   - **`for k in ks` skips a slot killed earlier in the same tick.** Kills apply in phase 5, so "its generation changed" could never fire mid-loop; the rule is restated as "killed this tick".

## Fifteenth round: open questions 7–9 (2026-11-09, seventh session)

Ben accepted the recommendations in 11-open-questions.md ▸ 7–9. Applying them to 04 and 06 rides with leaf `qLcTZY` (the patterns.md re-freeze), since all three change the compiled walk.

1. **Open question 7: a slot killed this tick stops running for the rest of the tick.** The walk skips a kill-pending slot, as `for` does (Fourteenth round 9), so one "killed this tick" rule covers both, and a killed enemy fires nothing after its death. It costs one bit test per slot visit.
2. **Open question 8: `suspend others` freezes at the statement.** Trails later in this tick's walk are frozen at once, as 04 §7 already says, so the walk tests `wSuspend` per owner rather than once at its top.
3. **Open question 9: a `cut` is a suspend issuer under Fourteenth round 3.** Of a `cut` and a `suspend others` reached in one tick, the first in walk order wins, and the later one begins when the first ends.

## Sixteenth round: how S6 counts INVENTED (2026-11-09, eighth session)

1. **A marked guess at something the primer already shows or states does not count toward INVENTED.** Ben: such marks are noise from a small model doubting what it was told, not gaps in the primer. INVENTED counts distinct assumptions that go beyond the primer, correct guesses included (Fourteenth round 1 still holds for those). Readings of the game spec are not language assumptions and do not count either. Applied to the S6 re-run in [its finding](2026-11-09-spike-s6-rerun.md); guesses beyond the primer are to be answered by surgical primer additions.
2. **The primer's cap rises to 1,700 tokens** (by `python3 -I scripts/tokcount.py`). The surgical additions that answer the re-run's remaining guesses and checker findings came to 1,672 after trimming: a bare `spawn K in ks` does nothing when full; integers convert with `(x as px)` as with `(x as fx)`; `fn`, `proc` and `task` are top-level only; owners hold fields, then handlers, then a script; and `none` is reserved. Ben chose the higher cap over cutting real content. Edition 3 of the primer is frozen with them (spikes/s6/FREEZE.md); no S6 run is owed against it, since S6 passes under item 1.

## Seventeenth round: fonts, fixed and variable (2026-11-09, ninth session)

Ben's rulings while weighing gbcli's pixel fonts design ([response](2026-11-09-pixel-fonts-response.md)). They are parked until after the conviction review (backlog ▸ 2026-11-09 — Variable-width fonts) and not yet applied to any design part.

> **Un-parked by the go (Twentieth round 4) and applied the same day** with the Twenty-first round, as Revision 12 of 02, 04, 05, 07, 08 and 09 and in `scripts/ldh.lark` (leaf `vSBc4M`).

1. **A font is declared fixed or variable.** HUD and real-time displays take fixed fonts only. Variable width is for messages.
2. **Variable-width text is drawn in at a speed, a tick count per letter, or at max**, and max means "as fast as the write budget allows". It pauses nothing: the game keeps running. Ben withdrew the reading where max pauses everything but the music.
3. **Max's figure is a static share per scene**: k tiles per tick, with k = ⌊(B − the scene's worst other writes per tick) ÷ (16 + E)⌋, from the analysis `ldh budget --writes` already does. Ben: it works, and is easier to compute than a third queue lane.

## Eighteenth round: the last two evidence gaps (2026-11-09, ninth session)

1. **R14 is accepted on paper.** Its evidence is S4(1)'s arithmetic over the shmup's declarations (capacity 48 > 40, W-OAM-OVERSUBSCRIBED fires; object tiles 52, of which 2 are padding), with no command, as its pre-registered criterion asked only for a report ([results table](2026-11-08-spike-results.md) ▸ R14).
2. **R20's Rust-model half is accepted as unmeasurable before implementation.** The oracle half passes (S0, S2); "S2's hardware-layer cases agree" waits for a Rust model of the hardware layer, which comes with the implementation.

With these, every risk R1–R24 has figures, a command and a verdict, or a written acceptance, and the results table (leaf `Zv0u4V`) closes.

## Nineteenth round: open questions 10–13 (2026-11-09, ninth session)

Ben ruled question 10 himself ("ideally same frame") and accepted the recommendations for the rest ("I trust your recommendations"). Applying them to 04, 06, patterns.md and S2's interpreter is leaf `24xAuE` (filed with this round; see 11-open-questions.md ▸ 10–13).

1. **Open question 10: a suspension's end takes effect at the statement.** The trails after the issuer in that tick's walk run that tick, so freezing is symmetric, and a parked issuer begins when the first ends, within that tick (Fourteenth round 3).
2. **Open question 11: an `emit` does not enter a frozen owner's handler.** Frozen means fully frozen (Twelfth round 18).
3. **Open question 12: nothing enters a slot killed this tick.** Neither an `emit` nor phase 4's `on hit` enters a kill-pending slot's handlers, and a pair with a slot killed this tick fires neither side's `on hit`: one "killed this tick" rule for every way a slot can run.
4. **Open question 13: a `wait press` entered by an `emit` waits for a press in a later tick**, wherever its record lies in the walk. `wait until c` is unchanged: it is tested at the waiting trail's turn, and a condition already true costs 0 ticks.
5. **`wait N` in a handler that the K8 raise can reach is at most 65,534**, so the raise cannot wrap the timer; a larger constant is a diagnostic.

## Twentieth round: the conviction review (2026-11-09, ninth session)

1. **Go on implementing edition 1.** Ben: "I think conviction is a go." The review is [2026-11-09-conviction-review.md](2026-11-09-conviction-review.md); its two ruled conditions hold (R7 measured as the backend's first milestone; open questions 10–13 ruled before the interpreter implements them, now done in the Nineteenth round). Its three new proposals (spikes as reference oracles, the build order, parked work keeping its recorded triggers) are ruled in items 2–4 below. Ruling 5 of the [LoadHigh decision](2026-11-07-decision-loadhigh.md), which held implementation until this review, is thereby discharged.
2. **The spikes carry forward as test data, and Python retires in favor of Rust.** Ben: "we can retire Python in favor of Rust, and I think it will be a good test of our system." The spikes' outputs become fixtures the Rust crates must reproduce: S2's traces, the S4 corpus, the checker's input and expected-error pairs, and S6's error programs with their diagnostics. S2's hand-built programs are rewritten as `.ldh` source. `patterns.md` and `ldh.lark` stay specifications, not code to call. Each Python spike retires once Rust reproduces its data. Nothing builds on spike code (the spikes plan's throwaway rule holds), and the ROM comparison through gbcli carries the trust.
3. **Build order follows the thinnest evidence:** the front end and `check` first (R8 measured as soon as it runs), then the interpreter and the oracle harness against S2's traces (R2, R20), then the backend's compiled walk with `measure` and R7's milestone (R1, R5, R7).
4. **Parked work keeps its recorded un-park triggers.** The go un-parks variable-width fonts (backlog), and the web editor once edition 1's interpreter exists. Both are scheduled after R7's milestone in the implementation plan.

## Twenty-first round: the language side of fonts (2026-11-09, ninth session)

Ben's answers after gbcli settled its font design ([gbcli's settled design for LoadHigh](../../gbcli/project/2026-11-09-pixel-fonts-for-loadhigh.md)). Applying them is leaf `vSBc4M`.

> **Applied the same day** as Revision 12 of 02, 04, 05, 07, 08 and 09 and in `scripts/ldh.lark` (leaf `vSBc4M`). Surface choices made there that these rulings did not dictate (how a text picks its font, the `\g{…}` name's spelling, glyph numbering, the new diagnostic codes) are listed in that leaf's notes for Ben.

1. **String escapes:** `\u{2665}` names a glyph by code point, and `\g{btn_a}` names a font's glyph by its name (a YAFF tag), for symbols Unicode lacks.
2. **Speed clause:** `say "Hello" speed 2` (ticks per letter) or `speed max`; omitted, the game-level typing speed applies. The same clause applies to `text` drawn in a variable font. Max is the static per-scene share of the write budget (Seventeenth round 3).
3. **NFC through one shared composition table, no Unicode dependency:** gbcli's mark table (Latin-1 and Latin Extended-A), published once in `gbcli_protocol` and extended with the kana voicing marks (U+3099, U+309A), normalizes LoadHigh's strings; a decomposed sequence the table lacks is a diagnostic. **This is an ask for gbcli:** publish the table in `gbcli_protocol`, with the kana marks.

## Twenty-second round: open questions 14–16 (2026-11-09, ninth session)

Ben accepted each recommendation in 11-open-questions.md ▸ 14–16. Not yet applied to 04, 06 or patterns.md: they ride with the next pattern-table touch (leaf `HwXQiq`'s re-lowering, or the Rust backend, whichever comes first). (Applied 2026-11-09 by leaves `QZEpr1` and `HwXQiq`: 04 §3 and §5 and 06 as Revision 13, patterns.md as Errata 6, and S2's interpreter; corrected 2026-11-09, tenth session: this said Revision 12, the number the fonts took when both landed the same day. Errata 7 followed after an independent review, leaf `mk5GSM`.)

1. **Open question 14: an `emit`'s trail finishes its turn when the handler it enters suspends.** A trail freezes at its turn, never in the middle of one; the trails after it in the walk are frozen (as Errata 5 lowers it and 04 §5 states).
2. **Open question 15: a `suspend others` reached in an `on hit` freezes the later `on hit` entries of that tick.** Each phase-4 entry tests the freeze bits, as K8's entries do (8 M).
3. **Open question 16: `Kind.alive` reads false for an actor killed this tick.** K6 takes F1's slot test at the same cost, so one "killed this tick" rule covers queries too.

## Twenty-third round: grammar questions from ldh-syntax (2026-11-09, tenth session)

Building the Rust parser (leaf `Wgw0hj`) found places where `scripts/ldh.lark` and 02 disagree, and a gap in 08. Applying these is leaf `SILAmL`.

1. **Keywords match whole words.** `ldh.lark` matched a keyword with no word boundary where a name cannot stand, so `variable: u8 = 0` read as `var iable` and `gameboy { }` as `game boy`. A bug, not a ruling: the grammar gets word boundaries, as the Rust parser already reads.
2. **A contextual keyword is not a name where its statement could begin; the checker says so by name.** Where both readings parse (`anim walk` against `anim = 3` at a statement's start; `await fade(x)`), the keyword reading wins, as Lark already does, and 02 is amended to say so. Using the word as a name there is a named diagnostic ("`anim` starts an anim statement here; rename the variable"), not a parse error at the token after. Elsewhere contextual keywords stay ordinary names. Ben chose this over accepting the name by lookahead and over reserving the words, following the precedent of S6's `hud` (Revision 9).
3. **After `held.`, the grammar takes a button name, `start` included.** Ben: `held.start` uses the reserved word for its reserved use. Reserved words stay illegal as field names in general: inside an actor the owner prefix is optional, so a field named `start` would read as `start = 3`, which Ben judged confusing. `start` also declares the start scene and sets a menu's first cursor position; after `held.` only a button can follow, so it is unambiguous there, as in `on press start`.
4. **A plain parse error gets a code, D-SYNTAX,** with a message of the shape `unexpected X; expected Y`, so every syntax error is an `ldh_diag::Diagnostic`.
5. **`all`, `any` and `flash` stay in the contextual keyword list for now,** though no grammar rule uses them yet (found applying round 2). Ben: "We can keep them reserved for now."

## Twenty-fourth round: open questions 17–23 (2026-11-09, tenth session)

Raised by `ldh-check` part 1 (leaf `YMuyXe`); [11-open-questions.md](design/11-open-questions.md) ▸ 17–23 has each question and its options. Applying them is leaf `4iXlod`; question 19's triage is leaf `MtMvWz`.

1. **Questions 17, 18, 20 and 23 as recommended.** Ben: "The rest all sound good, or you have more context and better judgment to render a decision." So: a protocol-typed parameter overlaps only what the protocol reaches, a concrete kind the whole actor (17); D-NARROWING gets a `{what}` hole, a catalog row may carry a second template, and D-UNKNOWN-NAME's nearest clause is optional (18); `sign` returns `i8` (20); a test is exempt from D-SINGLE-KIND-UNGUARDED, and a top-level callable guards or spawns within its own body (23).
2. **Question 19: the corpus's invented names are clues, weighed one by one.** Ben: "take invented items as clues for what the standard library should include, but let's be thoughtful about inclusions. It could also just be a gap in our help/documentation." Each of `use_raster`, `scx_on_line`, `stat.mode3_writes`, `set_bgp`, `rotate` and `angle_between` gets a decision: a `std` declaration, a documented existing spelling (an input to leaf `9fpFn0`, the `ldh help` layer), or a corpus edit. They stay provisional built-ins until then.
3. **Question 21: add D-TYPE-MISMATCH,** `expected {want} in {place}, found {got} ({expr})`, remedy `convert it (as), or change the declaration`. Ben: "Ideally the language would surface 'fixits' which an agent or human could accept." So the diagnostic carries a fix wherever the conversion is evident (a widening, a lossless `as`); a conversion that can change a value stays a suggestion, per 08 rule 5.
4. **Question 22: the reading must be unambiguous.** Ben: "it should be unambiguous … we could count directions as reserved keywords, which would make this illegal." Ruled (the integrator's reading, put to Ben the same day): binding a name that is a member of an enum in scope is an error, in a `let` pattern or any other binder, so `let down = …` is refused while `Dir` is in scope, and a single name in a pattern resolves to a union variant everywhere and to an enum member only in a `match` arm. This makes the line illegal, as Ben suggested, without reserving `up`/`down`/`left`/`right` everywhere (they stay button names after `held.` and usable as fields). The corpus's `let down`, `let up` and `let fled` are renamed.

## Twenty-fifth round: question 22 revised to Swift-style members (2026-11-09, eleventh session)

1. **Enum members and union variants are written with a leading dot, Swift-style; this replaces Twenty-fourth round 4.** Put to Ben as two options: the Swift style, or treating `let down` as shadowing and refusing it. He chose the Swift style. A member or variant is written `.down` where the type comes from context (an assignment, a comparison, an argument, a return, a `match` subject or a pattern), or qualified as `Dir.down` anywhere. A bare name is always a name: in a pattern it binds, and it never resolves to a member or variant. So `let down = …` is an ordinary binding, and nothing is reserved. `let d = .down` with no type in context is an error whose fix is `Dir.down`. The integrator recommended applying it to union variants as well as enum members (`.hit(n)`), so that a bare name in a pattern never means two things. This removes the earlier rule's action at a distance, where adding a member made a binder elsewhere an error.
2. **No S6 re-run for this change.** Ben: "I don't think it invalidates S6 to the point where we need to redo it. We will continue to build games and check them, and if agents hit this snag, let's deal with it. But the primer needs a bump." The primer moves to edition 4 with the new spelling, and the S6 programs and fixtures are rewritten to it, without a new run.
3. **Sub-patterns narrow but don't cover** (raised by the review of `ldh-check` part 1, 1a011c8; leaf `HQ9DIF`). A payload pattern may hold literals and nested variants (`.wrap(3)`, `.wrap(.fire)`), as in Rust and Swift. An arm whose sub-pattern doesn't match every value doesn't cover its variant, so `match o { .wrap(3) => …, .nothing => … }` is D-MATCH-NOT-EXHAUSTIVE until an arm such as `.wrap(n)` or `_` covers the rest. Ben chose this over refusing sub-patterns.
4. **A write through an actor reference reaches the actor** (same review). Actors are identities, writable without `&` (03), so `l.a.hp = 1` is legal when `l` is a read-only parameter or a `let` record holding `a: Enemy`. Read-only covers the record's own fields: `l.a = other` is still D-PARAM-READONLY or D-LET-REASSIGNED. Ben chose this over making read-only deep.
5. **The type checker never searches.** Ben: "we need to prevent the type checker from becoming turing complete. This is what kills Swift builds." Written into 03 ▸ Inference: one pass, bidirectional, no overloading, `.member` only against an expected type already known, no backtracking (except the one-function literal promotion), and Unknown rather than an approximate type. Checking time is linear in program size, and a test pins it. Ben added: "It's always okay to say 'this statement needs an explicit type annotation'." That is the new D-ANNOTATION-NEEDED (03 ▸ Inference, rule 5; 08). The checker refuses rather than infer harder, with a fix when one type is evident from a later use. `let d = .down` with no context is this code.
6. **Question 24: a nested `repeat n` or `for` body's wait counts for loop-must-wait,** as recommended. The loops are read as running at least once, so the static check reports only what is certainly wrong, and a zero-count spin is left to the interpreter's tick watchdog. S4's scroller stays legal.
7. **Question 25: D-WRITES-EXCEED-BUDGET charges the group header H and prints it,** as recommended (360 + 18 × E + H = 458 for a full-screen `blit`). 08's template and S6's program 08 text are revised, with no S6 re-run.
8. **Question 26: `cut` and the awaited `say`, `dialog`, `menu` and `fade` count as timed waits** until the lowering places their counters, as recommended. A spare timer costs 2 bytes, and a missing one would crash the compiler.


## Twenty-sixth round: the help layer, the invented names, open questions 27–29 (2026-11-09, twelfth session)

1. **The help layer is accepted as proposed** (07 ▸ Documentation layers, leaf `9fpFn0`): the topic set, recipes, `ldh help <CODE>` with no `explain` verb, help text written separately from the design parts under its four sync rules, and the new core crate `ldh-help`. **Without the S12 test.** Ben: "I don't know that we need to do the test. Let's save that criterion for future game design tests." The measure (a subject with `ldh help` invents at least 50% fewer names than one with the primer alone) goes to `project/backlog.md` for later game-design tests. Ben also asked that the house CLI guidelines (`agents-md/modules/cli-design.md`) be read before the layer is built.
2. **The six invented names, all as recommended** (`project/2026-11-09-invented-names-triage.md`, leaf `MtMvWz`): `raster NAME` as a scene setting; `bg.pal = NAME`, a background palette lvalue, so a DMG `palette` now counts as a shade map instead of being ignored; `rotated(v, by: u8)` and `angle_of(v) -> u8` in 256ths of a turn, with `angle_between` written as a subtraction; `scroll_x_at(line)` / `scroll_y_at(line)`, legal only in `test` blocks; and raster test Q3 dropped from the corpus.
3. **Palette animation is to be proposed, not parked.** Asked whether LoadHigh can animate palettes, the integrator answered that only `fade` and per-actor `pal` exist, and that `bg.pal` makes a hand-written loop possible; it recommended parking a declarative form. Ben: "DMG may want a palette animation for a lightning strike for example", a one-shot flash that changes the sprite palettes as well as the background. Filed as leaf `jWGuTD`: a proposal covering looping and one-shot forms.
4. **Question 27: `-a` on an unsigned value is an error, D-NEGATE-UNSIGNED, for `u8` and `u16` alike.** This replaces the recommendation to widen. Ben: "I just don't want someone being surprised by `let n = -a` and having the type change from under them … given hardware limitations, I wonder if we want to make it more explicit?" For `u8` the fix writes `-(a as i16)`, which is exact. For `u16` there is no fix, since `as i16` can lose the value. Subtraction's widening (`u8 - u8` is `i16`) stays: a difference really can go below zero, and the widened type is what makes D-NARROWING catch `hp - d`. A negated unsigned value is almost always a mistake or a sign the variable should be signed.

   > **Correction (2026-11-09):** the `u16` reason was wrong. LoadHigh has `i32` (03's table; 04 §6 widens to it), so `-(a as i32)` is an exact fix for a `u16`. The open question's text said `i32` did not exist, and the integrator repeated it to Ben. Put back to him, **Ben ruled the same day for the exact fix: `-(a as i32)` for a `u16`.** The explicit `i32` shows the cost, since 32-bit arithmetic is slow on the SM83. A `u32` has no wider signed type, so its `-a` has no fix.
5. **Question 28: a task called inside an expression is D-TASK-WITHOUT-AWAIT, with no fix at such a site,** as recommended. Asked whether anything like `await let x = t() + 1` exists: it doesn't, and none is added. `await` stays a whole right-hand side because inside an expression it made the grammar ambiguous (02 ▸ the LALR correction), and because it keeps every wait on a line of its own. The message carries the two-line rewrite (`let v = await t()`, then `let x = v + 1`). 08's row is `fixable` only where the call is a statement or a whole right-hand side. Ben: "No auto-fix for now."
6. **Question 29: a handler is an owner member only; 04's and 08's wording is corrected,** as recommended. Ben left it to the integrator ("You have a better handle on this than I do"). A handler scoped to a block would add a trail lifetime the scheduler and the trail-table sizing must model, no spec program needs one, and allowing it later breaks no program.
7. **Palette animation goes to the backlog, not into edition 1's design now.** The proposal (`project/2026-11-09-palette-animation-proposal.md`, leaf `jWGuTD`) recommended a layer model with `flash` and `animpal`. Ben: "we can backlog it for now, but I don't want to forget about it." Its backlog entry names what would un-park it.
8. **A proc call that is the whole expression of an arm of a `match` statement counts as a statement** (`0 => reset()`), as the integrator recommended. The review of 395fab4 found the checker giving it D-PROC-IN-EXPRESSION, which was right by 03's letter (only statements and whole right-hand sides) but not its purpose: such an arm exists only to run the call. Put to Ben as (a) allow it or (b) require `0 => { reset() }`; he chose (a). 03 ▸ Callables, Revision 16.

## Twenty-seventh round: pixels on the interpreter, and when the examples test runs (2026-11-09, thirteenth session)

1. **Asset conversion moves forward into stage 3, and the interpreter's framebuffer is built on it** (leaf `EH7rDq`; [stage 3 plan](2026-11-09-stage-3-plan.md) ▸ Order 5). Ben: "Yes, we can pull it forward." So `ldh run --shot` shows real tiles and sprites before the backend exists, and no placeholder framebuffer is written.
2. **No interpreter-only pilot of the example-games test** (leaf `TLRpK3`). Ben: "Let's hold on it for now (I want to test the CLI & lang together)." The test runs once, when `ldh build` and the rest of the loop exist.
3. **Who does what in the example-games test** (leaf `TLRpK3`). Ben: "kernel design might be a Fable task that should happen upfront, and game design should test a more reasonable model like Opus. Then I'd want to do some examples with a Sonnet class model to stress test." So: the kernels the examples need are designed first, on the main thread (leaf `Jj4eY1`), not by the example agents; the example games are built by Opus-class agents; a second pass has Sonnet-class agents build examples as a stress test. Which kernels is still open.
4. **One of the Opus example agents is given a kernel to design** (leaf `TLRpK3`), so the claim that a kernel is a module anyone can write is still tested. Ben: "Yes, one of the Opus agents should be given a kernel design task." This narrows item 3: the kernels that need new runtime are designed upfront on the main thread, and one self-contained kernel is left to an example agent. Which is chosen with the game list ([kernel catalog](2026-11-09-kernel-catalog.md)).

## Twenty-eighth round: open question 35 (2026-11-09, thirteenth session)

1. **Question 35: `x is Fire` is an error with a fix** to `x is .Fire`. Ben: "Correct, `x is Fire` should be a syntax error with a fixit." At 43d5326 it is a plain D-SYNTAX at the token after the name (`unexpected {; expected .`) with no fix; leaf `rYEXec` under `OSRTs9` makes it a coded recovery. Questions 36 and 37 were discussed the same day and are not ruled yet.
2. **The CLI conformance audit's six questions, as the integrator recommended** ([audit](2026-11-09-cli-conformance-audit.md) ▸ Open questions; leaf `ZBvfeb`). Ben: "I'll take your recommendations on all, but maybe `--seed` becomes `--rand-seed`?"
   - **The tick budget gets a name of its own, not `--ticks` and not `--frames`.** gbcli's `--ticks` is a 2^23 Hz hardware budget, and a logic tick is not a frame on the ROM when the game lags, which is the point of the tick model. The working name is `--logic-ticks`; Ben accepted "a distinct name" and did not pick the word, so the name is the integrator's until he says otherwise. The `@N` of `--keys` needs the same care: say on each verb's page that it counts logic ticks.
   - **`--json` uses gbcli's envelope on every verb:** `{ok, rev?, result | error: {code, exit, message, remedy}, warnings}`. This also settles the review's question about `--json` errors.
   - **CLI errors carry snake_case codes,** shared with gbcli where the meaning is the same, listed under each exit in `ldh help exit-codes`, in one line shape: `ldh: CODE: message`, then `remedy:`. Diagnostics keep their `D-`/`W-`/`L-` codes.
   - **Warnings stay on stdout,** as built: for a checker the diagnostics are the result. 08's line saying stderr is corrected in place.
   - **`--seed` becomes `--rand-seed`** (Ben's name; the audit proposed `--rng-seed`). gbcli's `--seed` is the RAM seed.
   - **Files are named relative to the working directory,** as gbcli names them, so every printed path can be opened from where the command ran.
3. **The review's remaining questions on the executable, as recommended** (review of e892511; leaf `ZBvfeb`): the lexer accepts a leading UTF-8 byte-order mark silently, so every tool that reads LoadHigh agrees; a symlinked folder inside a game is followed, with loop detection.
4. **Question 37: D-BARE-MEMBER stays, as an error.** A bare name in a pattern that names a member of the matched value's own type is refused with the fix `.name`, since it would otherwise bind a catch-all and leave later arms dead. Taken under Ben's "recommendations on all"; the integrator had recommended keeping it. **Question 36** (a `.` touching an operand is a field access; any other `.` starts a member) was explained and not objected to; it stays provisional until the independent review of 43d5326 reports, since that review was asked to try to break it.

Not covered by this round: the three questions of the [pool parameters proposal](2026-11-09-pool-parameters-proposal.md), and open questions 30–34.

> **Note on item 4 (2026-11-09, same session):** the independent review of 43d5326 found D-BARE-MEMBER firing on plain binders in `let`, `if let` and `for`, where a single name can only bind, and its fix there producing a refutable `let` with no `else`. Read "in a pattern" above as "in a `match` arm or a sub-pattern of a variant pattern". The review judged question 36 sound, asking that keywords not count as the token before a dot and that `...` be a named error suggesting `..=`; both are in leaf `uqoIRB`, and question 36 still awaits Ben's word.
5. **Question 36: ruled sound, with the review's two additions.** A `.` touching an operand before it (a name, a literal, `)` or `]`, never a keyword) is a field access; any other `.` starts an implicit member; and `...` is a named error suggesting `..=`. Ben: "that wording is fine." Applied by leaf `uqoIRB`.
6. **Pool parameters are accepted as proposed** ([proposal](2026-11-09-pool-parameters-proposal.md)), all three questions as recommended: `into: pool P`, parameter-only, spelled `spawn P(…) in into`; subject to the proposal's two unverified lowering points checking out. Ben: "it sounds reasonable to me; I'm inclined to accept your recommendation there." This un-parks the backlog entry "Pool-typed parameters and the shmup's pattern tasks". Leaf `Jj4eY1` applies it to 02, 03, 05 and 08 with the kernel design.
7. **Open questions 30, 32, 33 and 34, as recommended.** Ben: "The rest all sound good (your recommendations are fine)." 30: rebuild `rom/num` with the 256 sine table and re-freeze the numeric vectors. 32: `a +| b` saturates in the operands' common type. 33: a line-breaking pair table goes into 05, with the answers question 33 proposes. 34: `rng NAME seeded 0` is an error.
8. **Open question 38: a by-value argument is not copied, and the checker refuses a call that passes a place the callee writes** (option b). Ben: "Yeah, I think to do real COW we would need more of a runtime." Recorded as ruled on that sentence and the integrator's recommendation; Ben went on to ask whether the language has value and reference types, so confirm with him if a later answer changes the picture. **Question 31** (the trace record's shape) is not ruled: Ben asked what a trace record is.
9. **Question 31, as recommended:** 06's trace record is amended to the frozen files' shape. Ben: "sounds like a doc staleness issue, not a code issue then."
10. **`record` stays, and `struct` becomes a recognized slip with an auto-fix.** Ben asked whether `record` should be `struct`. No reason for the word was on record: it came from the first draft. No S6 subject wrote `struct` (`grep -rniw struct spikes/s6`, no hits). `record` is kept because it sits beside `union`, which here is tagged and safe, and `struct` with `union` reads as C's untagged pair; `struct` also suggests a fixed memory layout the compiler does not promise. An agent that writes `struct R { … }` gets a coded error fixable to `record`, as D-CONST-SPELLING does for `const`. Ben: "Yes, let's give it an auto-fix."

## Twenty-ninth round: open questions 40, 41, 47, 50, 55, 56 and the tick-budget flag (2026-11-09, fifteenth session)

1. **Question 40: a table cell may be `.member`,** typed by its column's field in the table's record. Ben: "Yes, we should allow .up. It's unambiguous, right?" It is: the header names the record and the column names the field, so the cell has one expected type, as a labeled argument does.
2. **Question 41: `class` waits** (option c). Ben: "let's hold, because `actor` and `Class` are not as equivalent as `record` and `struct`."
3. **Question 47, as recommended:** `min`, `max` and `clamp` take their arguments' common type by 04 ▸ 6, `clamp(v, lo, hi)` is `min(max(v, lo), hi)`, and `abs` keeps its operand's type, with `abs` of a signed type's minimum an interpreter-checked overflow. Ben: "sounds good."
4. **Question 50: integers only** (option a). Ben: "Integers." `fx & fx` and the other fixed-point, pixel and bool arms become D-TYPE-MISMATCH with no fix.
5. **Question 55: a manifest `target:` this `ldh` does not build is a positioned diagnostic** at the manifest's value, exit 1 with the rest. Ben: "Yes."
6. **Question 56: the test statement `sram "file"` becomes `sav "file"`.** Ben: "Yes."
7. **The tick-budget flag is `--logic-ticks`.** Ben: "I also signed off on the tick-budget flag."

8. **Question 39: a refutable pattern in a `let` with no `else` is an error** (option a, D-LET-REFUTABLE, not fixable; the remedy names `if let` and `else { … }`). Ben, told that `let .right = turn(d)` binds nothing and only tests: "Yes, `if let` works."
9. **Question 48, as recommended:** a scene's legend spawns are made at scene start and live in its first tick, and a `ram` map's shadow reloads from its data at every scene start. Ben: "Yes. That's more of a game design question, but I think a scene resets itself."

Discussed and not yet ruled: questions 45 and 46 (Ben asked what each means; 46 now turns on whether `rand` takes its expected type as a literal does), and ruling 32's reading for `-|` (Ben: "it should widen"; the consequence for `u8 -| u8` was put back to him). The example kernels (leaf `Jj4eY1`): Ben asked for the most diverse and interesting set, with at least one non-game such as a music app; the integrator's proposal is awaiting his word.
