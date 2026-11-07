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
