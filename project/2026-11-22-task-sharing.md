# Task sharing: one body per trail for a task awaited often

2026-11-22, leaf `Ns9g9S` (designer share84), under stage 5 (`nTMObh`); a design doc, no product code. Ben ruled on 2026-11-22 (session 83) for option 3 of three: keep copying, always share, or **share a task's body past a size threshold, the rest copied in as today**. This doc settles how. Phase 2 builds it after review.

> **Main thread's calls (2026-11-22, session 84), two-way doors since none is observable:** all four recommendations taken: (1) one body per (task, awaiting trail); a body shared across trails is parked on the backlog; (2) `SHARE_OPS` = 128 over copy size (ops plus blocks) × (sites − 1); (3) a task holding a `goto`, a self `kill`, an `emit`, a `spawn`, a `suspend` or a `cut` stays copied, each exception un-parked when a task holding it crosses the threshold; (4) no new surface. Ben may reverse any of them; the build keeps the threshold one constant.

## Open questions for Ben

Each is marked **[Ben]** where it comes up below. Every other choice here is an implementation choice, marked **[impl]**. The compiler may make those, since none of them can be observed.

1. **[Ben] One body per trail, not one body for the whole program.** The ruling says "one body … frames per trail". As designed, a shared task gets one body **per awaiting trail**, holding its frame and its race records. Every await site on that trail jumps into it. A task awaited from two trails (two handlers, say) that crosses the threshold on each gets two bodies. One body serving several trails would need the trail's record address, the frame address and the race records to come from a pointer at run time. Today every one of them is a constant in the code (§ Why per trail). That would add a new addressing mode to every op in the body, for a saving no example needs: all 20 of `msg`'s sites are on one trail. Recommend per trail, and park the other on the backlog.
2. **[Ben] The threshold's measure and value.** Recommended: share a (task, trail) pair when *copy size × (sites on the trail − 1) ≥ 128*. Copy size counts the LIR ops one copy of the body puts in the lowering's own output, **plus one per block** (its terminator). This differs from the brief's "body size × await count" in two ways. (a) It uses *sites − 1*, the copies sharing removes, so a task with one site per trail never shares. (b) It counts terminators, unlike ldh-opt's `INLINE_OPS`, which counts ops only (crates/ldh-opt/src/inline.rs:84-90). A task's copy is mostly terminators: `msg`'s is 9 ops and 6 blocks, and its terminators are 80 of its 181 bytes (§ Measurements). With ops only, `msg` would measure 9. The value 128 is 8 × `INLINE_OPS`. It is set so only the RPG's `msg` crosses (285; the next highest is 66).
3. **[Ben] Some tasks are never shared, whatever their size.** A task whose body, through everything lowered in it, holds a `goto`, a `kill` that can name its own actor, an `emit`, a `spawn`, a `suspend` or a `cut` stays copied in this build (§ Which tasks may share). Each of those lowers differently depending on the races around the site. A shared body has one lowering, so it cannot honor them per site. None of the examples' candidates holds one. Is it acceptable that the threshold has these exceptions? The other choice is to build each one's site-dependent exit now.
4. **[Ben] No new surface.** Recommended: no CLI flag, no `ldh help` text and no diagnostic. The threshold is a compiler constant beside `INLINE_OPS`, and `ldh ir` already lists each owner's trails, which will show the drop. Tests force sharing through a library option of ldh-lower (§ Test plan), not a flag. If Ben wants `ldh budget` or `ldh ir` to name the tasks it shared, that output is a contract to settle first.

Two corrections to the brief and the leaf come before the design:

- **`msg` costs about 4.5 KB, not 1.5 KB.** bank82's 1,480 bytes counted only the terminators of the blocks at rpg.ldh:254 (1,120) and the `abort` ops (360), from crates/ldh/examples/script_bytes.rs. That count leaves out the ops a copy puts in its caller's block (the fork, the text-wait format and start, the copies) and the walk's step for each copy's race record. Measured whole (§ Measurements): **181 bytes of Battle.main, 44 of Battle's walk, 4 bytes of the scene union and 6 of frame a copy**, which is 4,500 bytes of ROM over 20 copies.
- **No task can be awaited from two trails of a `par`.** A `race` or `par` branch after the first that awaits is refused ("a `race` branch that awaits or cuts", crates/ldh-lower/src/races.rs:201-204; patterns.md Errata 255). A first branch runs on its parent's trail. So every await site is on its script's own trail: a scene's or kind's main, or a waiting handler. The par case does not arise today, and the per-trail scheme below still holds if that refusal is ever lifted (the key's trail would be the branch's).

## What is built today

A task is copied in at each `await`. crates/ldh-lower/src/tasks.rs:73-133 ▸ `await_task` stores the arguments into the site's frame (:111). It then lowers the task's body in place, in the awaiting trail's script (:118-119). So the body's first segment runs at once, and its waits store the awaiting trail's record (`Block::trail`, crates/ldh-ir/src/lir/code.rs:26-30; ldh-gb's `store_resume`, crates/ldh-gb/src/code.rs:532-541, which takes the record's address as a constant). A `return` jumps to the block after the `await`. The design text says the same: 06 ▸ Lowering waits ▸ Trails (06-compilation.md:88: "a `task` is the only waiting callee, its body lowered in place at each `await` with a frame per call site (T18)"), and patterns.md Errata 38. patterns.md's T18 row first described a shared body (`AwaitTask … call task_entry`), and Errata 38 replaced it with the copy.

Each copy has its own:

- **frame.** One per path of awaits from the trail's code (frames.rs:137-175 ▸ `TaskPath`, `task_frames`), named `wTask<n>_<name>`. The RPG has 20 `wTask*_msg` frames of 6 bytes each (`ldh ir examples/rpg --json`, `memory.symbols`).
- **race records.** The model walks into the body at each site (races.rs:147-188 ▸ `branch_trails`), so each site's races get their own trails (`RaceTrails::path`). Battle has 20 `race@254 branch 2` T records, at +10 to +86 of its 90-byte record (`ldh ir examples/rpg`).
- **`finally` bytes and bodies.** Each `Final` carries its site's `task_path` (finals.rs:44-47), and the trail's phase-5 abort entry tests every one (trail_code.rs:234-254).
- **text-wait site and suspend sites.** Each lowering of a `say` is a site (crates/ldh-ir/src/lir/text_waits.rs ▸ `TextWait`: "one per lowering of it, so a task inlined twice has two"). Its 20-byte state is already shared by every site of the trail.

The interpreter has no copies. `await t(args)` runs `t`'s body in the awaiting trail as a one-branch race frame holding its parameters and locals (crates/ldh-interp/src/task.rs:1-5).

## Measurements

These figures come from source variants of examples/rpg, each a copy of the folder with one edit. Each was measured with `LDH_GBCLI=/Users/ben/git/gbcli/target/debug/gbcli ldh budget <dir> --json` (bank bytes, WRAM), `ldh build <dir> --out X.gb` (the `.map` beside it gives each section's size) and `ldh ir <dir> --json --passes none` (LIR ops and blocks). The by-op-kind split comes from `LDH_GBCLI=… cargo run -q -p ldh --example script_bytes -- <dir> Battle.main`. All were run on main 4ffdc5cf, 2026-11-22. The variants:

- **A**: unchanged. ROM 48,423 bytes; bank 2 16,379 of 16,384, made of Battle.main 14,948, Battle walk 951 and Battle.every 8 480. WRAM 6,954, scene union 90.
- **Y1**: `await msg("The party fell...")` (rpg.ldh:562) awaits `task nop(t: text) { yield }` instead. This is one copy of `msg` replaced by a copy of a trivial waiting body with the same argument. An empty body is refused (D-TASK-NEVER-WAITS).
- **D20**: `msg`'s body is `yield`, so all 20 copies are trivial.
- **R1**: that site removed.
- **S**: `msg`'s body is `await say t` only, with no race.
- **H1** and **HY**: one `hit_foe` site removed, and `hit_foe`'s body `yield`.

| figure | A | Y1 | D20 | per `msg` copy |
|---|---|---|---|---|
| Battle.main section | 14,948 | 14,767 | 11,328 | **181** (A − Y1; (A − D20) / 20 = 181.0) |
| Battle walk section | 951 | 907 | 71 | **44**, one T record's walk step (880 / 20) |
| scene union | 90 | 86 | 36 | **4**, the race's T record |
| task frames | 20 × 6 | | | **6** |
| LIR ops, `--passes none` | 2,900 | 2,891 | 2,720 | **9** ((A − D20) / 20) |
| LIR blocks, `--passes none` | 474 | 469 | 374 | **5** over the yield body's; **6** in a copy (the blocks at :254) |

Where a copy's 181 bytes go (script_bytes, A − D20, over 20 copies): terminators 1,600, `text_wait_format` 720, `abort` 360, `copy` 340, `text_wait_step` 220, `fork` 200 and `text_wait_start` 180, which sum to 3,620. No `bin` op moves (5,665 in both), so a template argument's formatting (`"{foes[t].name} takes {d} damage."`) is the caller's, and it stays at each site when the body is shared.

`hit_foe` (awaited twice in Battle.main, from `act`): A − HY is 1,426 bytes of Battle.main, or 713 a copy, 362 of them its two `msg` copies. In LIR it is 50 ops and 15 blocks a copy over a yield body.

Every other example has no task awaited twice on one trail. pong, platformer, scroller and adventure have no task frame. Sokoban's `step` and `grid.slide` have 4 frames each, one per `on press` handler, so one site per trail (`ldh ir <example> --json --passes none`, counting `wTask*` symbols and checking each one's owner trail in the source). music has no `.ldh` at its top level.

### The RPG's saving, estimated

A shared site keeps its argument stores and adds two things: the store of its return index, `ld a, k; ld [nn], a` (5 bytes), and a jump into the body (3). The body's exit tests the index once per site, with `ld a, [nn]; cp k; jp z` (8 bytes; an `If` whose fall-through is the next test emits no `jp`, crates/ldh-gb/src/code.rs:620-624, 649-656). That is 16 bytes a site, 320 for 20. One copy of the body remains.

- **Battle.main**: 19 × 181 − 320 = **3,119 bytes saved at least.** Each removed copy also drops its share of the yield-copy baseline: Y1 − R1 = 24 bytes, of which the trivial body is about 9. So the saving is up to about 3,290.
- **Battle walk**: 19 × 44 = **836 bytes**, from 951 to 115.
- **Bank 2**: from 16,379 to about **12,250 to 12,425** of 16,384 (16,379 − 836 − 3,119 to 3,290), about 4.0 to 4.1 KB free where 5 bytes are free today. That clears leaf `nmnvae`'s wall.
- **WRAM**: 19 frames × 6, less the 1-byte return index, is 113 bytes. 19 race records × 4 is 76 bytes, taking Battle's arm of the scene union from 90 to 14 (the union is then Battle's 14). The total is about 189 bytes.
- **Cycles**: 10 M-cycles at each `await` (the index store and the jump), and at most 20 tests at the return, about 200 M once a message. A message's ticks of waiting cost the same as today, since the walk resumes into the shared body directly.

Phase 2 replaces these with the built figures from the same commands.

> **Corrected 2026-11-22 (phase 2, built):** the built figures beat the estimate. Commands: `LDH_GBCLI=/Users/ben/git/gbcli/target/debug/gbcli ldh budget examples/rpg --rom` and `--wram`, and the `.map` from `ldh build examples/rpg --out X.gb`, before (main 2bbcf80d) and after.
>
> - **Battle.main** went from 14,948 to **11,537** bytes, saving 3,411 (the estimate was 3,119 to 3,290).
> - **Battle walk** went from 951 to **115**, saving 836, as estimated.
> - **The ROM's code** went from 46,980 to **42,733** bytes, saving 4,247. The ROM went from 48,423 bytes in 4 banks to **44,176 in 3**.
> - **Bank 2** now holds **13,812** of 16,384 bytes. That is Battle's family (12,132), plus the map's cells (1,680), which the bank plan moved there from bank 3 now that they fit. So the Battle family has 4,252 bytes free beside its scripts where it had 5, and leaf `nmnvae`'s wall is gone.
> - **WRAM used** went from 6,954 to **6,900** bytes, not the 189 estimated. The scene union went from 90 to 36 bytes; Overworld's arm is now the longest. The 113 bytes the 19 frames freed went to alignment (634 to 747 bytes), since the page-aligned frames after them (`inn`, `victory`) still start on a page.
> - `ldh ir examples/rpg` lists one `race@254 branch 2` under Battle where it listed 20.

## The design

### Which tasks share

**The unit is a pair (task, awaiting trail)** **[Ben, question 1]**. Its *sites* are every `await` of the task whose code runs on that trail, counted through copied callers: `msg` inside two copies of `hit_foe` is four sites. Its *copy size* is the number of ops plus blocks one copy of the body puts in the lowering's output. That is measured from the first block of the body to its exit, with the stubs of any shared callees counted as stubs, before ldh-opt runs. It is **shared** when copy size × (sites − 1) ≥ `SHARE_OPS` = 128 **[Ben, question 2]** and the task may share (below).

**The decision is made by lowering twice, only when it can change anything** **[impl]**. `program::lower` already runs `lower_once` to a fixpoint over the text layout and the union alignment (crates/ldh-lower/src/program.rs:18-55). The share set joins that loop:

1. Pass 1 lowers with no task shared, exactly today's lowering. Each `await_task` records its pair's copy size and site count.
2. Pairs that cross are added to the set, callee first in the task call graph (as ldh-opt inlines callee first, inline.rs:47-74). A pass then lowers with that set, since the model's trails (`Model::new`, program.rs:77) and the statics' frames (`Statics::new`, :91) both depend on it.
3. The set only grows, and the loop ends when a pass adds nothing. Sharing only shrinks callers' copies, so a later pass can only find fewer new pairs.

> **Corrected 2026-11-22 (phase 2, as built):** step 2 adds every crossing pair at once, not callee first. Sharing only adds to the set, so the order changes nothing but how many passes run. The bodies are **lowered** in the opposite order, caller first (crates/ldh-lower/src/tasks.rs ▸ `lower_shared_bodies`). A body is lowered only once every pending shared body that can await it has been, because its exit needs all of its sites. The test uses `shares::reaches`.

A program with no crossing pair is lowered exactly as today, so **every other example's ROM is byte-identical by construction**. The build checks this by SHA-1 anyway (§ Test plan). For the RPG, pass 1 finds `msg` on Battle.main at 15 × 19 = 285 and `hit_foe` at 66 × 1 = 66. Pass 2 shares `msg` and measures `hit_foe` at about 40 × 1 (its two `msg` copies become stubs), and adds nothing more.

**The decision does not depend on ldh-opt** **[impl]**. It is made on the lowering's own output, so `--passes none` and `--passes all` share the same tasks. ldh-opt then sees a shared body as ordinary blocks of its script. Its inline pass expands small K1 routines into the body once rather than at every copy, which saves more ROM. The two decisions mirror each other: a routine is shared by default and copied below `INLINE_OPS`, and a task is copied by default and shared above `SHARE_OPS`.

### Which tasks may share

Recommended: a task may share unless its body, or anything lowered in it (copied callees, inline procs), holds one of the statements below **[Ben, question 3]**. Each depends on the races around its site:

- a `goto`, or a `kill` that can name its own actor: it stops the trail and runs the `finally` bodies of every enclosing statement, the caller's included (`stop_trail`; finals.rs ▸ `leave_races`).
- an `emit` or a `cut`: refused in a race branch by testing `in_race` at the site (code.rs:669-673, cuts.rs:30-32).
- a `suspend`: its site is reserved per race branch (branch_sites.rs:68-81).
- a spawn: it reads its caller's scene reach. It is likely safe per trail, but excluded until a test shows it.

A shared body is lowered once, starting from a context with none of its sites' enclosing races, so it cannot honor any of these per site. Fail closed: such a task stays copied.

> **Corrected 2026-11-22 (phase 2, as built):** two more conditions keep a pair copied (crates/ldh-lower/src/shares.rs ▸ `may_share`, `crossing`).
>
> - **Any `kill`**, not only one that can name the task's own actor. This is simpler and stricter, and no candidate holds one.
> - **Sites both inside and outside an `allow tear` block.** A body lowered once opts in to tearing at every site or at none (tear.rs). Pass 1 records whether each copy was inside a block.

The shared body begins at the join of its sites' turns, above the most temporaries and staging values any site holds. Each site's continuation is entered as after a wait (`Lower::waited(true)`), since the body may have waited.

### Why per trail

Within one trail every site of a task is sequential: a trail runs one chain of awaits at a time, and D-RECURSION refuses a task awaiting itself, so no two of its activations are live on one trail. A body per (task, trail) can therefore keep everything a copy keeps as a constant: the trail record its waits store (`Block::trail`, lir/code.rs:26-30, emitted as a fixed address, ldh-gb code.rs:237-247 and 532-541), its frame's `Abs` addresses, and its races' branch records. Nothing in the backend changes.

Sharing one body across trails would make all three run-time values: a record pointer for every wait, a frame base for every frame read, and per-trail race records. That is a new addressing mode in ldh-gb and a cost on every op of the body. The body also lives in its trail's script, so it stays in that script's bank (§ Banking).

### Frame layout

**One frame per shared pair, `wTask<n>_<name>`, laid out as a copied task's** **[impl]** (frames.rs:195-301 ▸ `frame`): by-value parameters, value slot, locals, repeat and range counters, and race and par bytes (`repeats::place_task`). It gains **one byte, the return index**, after them. Sequential awaits on the trail share it, which is the ruling's "frames per trail, not per call site". The 06 ▸ Frames text "a task called from two sequential sites shares one slot" was never built for copies (each site has its own frame, Revision 737) and becomes true for shared ones.

`TaskPath` gains a root, `(Root, Vec<Origin>)`, with `Root` one of `Trail` (as today) or `Shared(task, trail)`. A copied task inside a shared body is keyed below the shared root, so the body's own nested copies have one frame each. A shared task awaited inside another shared body is its own pair on the same trail. `crossing.rs` seeds a shared frame's slots as it seeds a site's. So do the snapshot buffers (snapshots.rs: "a task's per call site" becomes per key).

### The return point

**A site is a stub** **[impl]**: it stores the arguments into the shared frame (`store_args`, as today), then `Copy { dst: Abs(ret), src: Imm(k) }`, `k` the site's index from 1 on the pair, then `Goto(entry)`. The first segment still runs at once, since a `Goto` is no wait.

**The body's exit is a dispatch**: a chain of `If { cond: Compare(Ne, Abs(ret), Imm(k)), then: next, otherwise: continuation_k }`, each test's `next` the block after it, so ldh-gb emits it as `cp k; jp z, continuation_k` with no `jp` for the fall-through (code.rs:620-624, 649-656). The last test is a plain `Goto`. Every `return`, and the body's end, goes to the exit. A `return` inside a race in the body leaves that race first, as `task_return` does today (tasks.rs:140-157): its races are all in the body's own `in_race`, so `from` is 0. A task's value stays in the frame's `ret` slot, which the continuation reads (`await_value`, tasks.rs:45-58).

This uses no new LIR construct: a `Copy`, a `Goto` and an `If` that every pass, ldh-opt's `known`, `fold`, `forward` and `live` included, already handles at a block with many predecessors. The return byte is an `Abs` place that ldh-opt does not track. `Private` covers routine frames only (crates/ldh-opt/src/ops.rs:33-41), so no pass can drop the store across the wait. A stored code pointer with `jp hl` would be smaller for 20 sites (11 bytes a site plus 7, against 16 a site). But it needs a new terminator that lists its targets for every pass's successor walk. It is left for later, if a task with many more sites appears.

**The shared body is lowered after its trail's own code** **[impl]**, from a worklist, since its exit needs every site's continuation. It enters with `next_temp` and the staging floor at the most any site had in use (code.rs:193-203 ▸ `stage_floors`, as `stage_bases` does for routines, review rv247 F1). No caller temporary is live across the stub, since an `await` of a task that can wait already moves every local used after it into storage (trail_frames.rs:10-14). Each site **marks its continuation reached** with `Lower::reach` (code.rs:420-427). The dispatch that names the continuation is lowered later, and without the mark the code after the `await` reads as dead (gotchas ▸ "Some blocks have no LIR edge").

### Race records and walk order

**A shared body's races get one set of branch records per pair** **[impl]**: for `msg` on Battle.main, one `race@254 branch 2` in place of 20. `branch_trails` does not walk into a shared task at each site. Instead it places each shared pair's records **right after the awaiting trail's own record, ahead of the trail's other nested races, with the shared pairs in callee-first order**.

This keeps the interpreter's order, where a race turn runs the first branch and what is nested in it, then each later branch in order (races.rs:1-14). A shared body always runs as part of the awaiting trail's current statement, inside the first branch of every race that statement is in. So its records belong before any later branch nested under that trail. Two shared bodies are live together only when one is awaited inside the other, and then the callee's statement is inside the caller's. Records of trails not live at once can be in any order.

### Aborts, `finally` and freeing the frame

A `finally` byte is 0 unless its statement is live (finals.rs:1-24), so a static list may name bytes that are not live. The design leans on that:

- **An enclosing race's win aborts a shared task.** For example, `race { await msg(x) } with { wait press b }`, won by the button while `msg` is in its `say`. Every `RaceScope` whose first branch on the trail holds a site of a shared pair (directly or through copied or shared callees) lists that pair's records in its `nested` (`Op::Abort`), its `finally` statements in `finals`, and its suspend sites (none, by § Which tasks may share). The winner nulls `msg`'s branch record, runs `msg`'s live `finally` bodies, and stores the join in the trail's record.
- **`finally` order.** In the abort order (`nested_finals`, finals.rs:213-226: each statement's branches' bodies first, then its own), a shared pair's bodies come **before** the trail's other statements', shared pairs callee first. That is innermost first, for the same reason as the walk order.
- **A kill or scene change (phase 5).** The trail's abort entry (trail_code.rs:234-254) runs the shared pairs' `finally` bodies first, each guarded by its byte, then the trail's own.
- **"Freeing the frame" costs nothing** **[impl]**: the frame is static and the next activation writes it before reading it. The stub writes the arguments and the return index before the jump, and the body writes its locals before their reads, as each frame's locals are today. The interpreter drops its frame, and nothing on the ROM reads the stale bytes, so the two agree.

### Nested and recursive cases

- **A shared task awaiting a shared task** (A awaits B): two pairs on one trail, each with its own frame and return byte. B's dispatch has continuations inside A's body, all blocks of one script. If B is also awaited elsewhere on the trail, it is one pair with more sites.
- **A copied task inside a shared body, and a shared task inside a copied one.** The first is copied per site within the body, keyed under `Root::Shared`. The second's sites in each copy are sites of its pair (`msg` in `hit_foe`).
- **The same task on two trails** (two handlers awaiting `twice`, crates/ldh-oracle/tests/it/sok_tasks.rs): two pairs, judged apart, each sharing only if it crosses on its own trail.
- **A `when` handler.** A waiting handler is its own trail (06 ▸ Trails), so its sites form their own pairs. A busy handler's `track` block is untouched.
- **A kind's trail.** Only a kind with one slot can await (tasks.rs:84-91 refuses a pooled kind), so the body's base-relative field reads name the same slot at every site.
- **Recursion** is refused (D-RECURSION) and the call graph is acyclic, so the worklist ends.

### Banking

**The shared body is blocks of its trail's script** **[impl]**, so it is in that script's section, and the bank plan places it with the script: in its family's bank, or in ROM0 for a script shared by scenes (crates/ldh-gb/src/bank_plan.rs:1-15; 06 ▸ Banking ▸ What a banked game moves out of ROM0). The walk resumes into it in that bank. There is no body shared across families, because a body never spans trails. ROM0 is untouched for the RPG: Battle.main stays in bank 2 and shrinks.

## What the interpreter needs

**Nothing.** Sharing is a choice of code layout. Each `await` still runs the same ops, in the same order, at the same turn of the same trail, on a frame holding the same values. Only the code address and the frame's address are shared. The interpreter already runs each `await` as a fresh activation (ldh-interp task.rs:1-5). The one cross-trail order the ROM keeps, the walk order of live records, is kept (§ Race records). The trace and the oracle read traced fields only (`ldh build`'s `.layout.json` lists vars and scene fields, not trail records or frames), so the hidden bytes that change are not compared. No observable behavior changes, so 04 and the checker are untouched too.

## Test plan

The ROM must agree with the interpreter tick by tick, and every example not sharing must stay byte-identical.

1. **Byte-identity.** Compare the SHA-1 of each ROM before and after: pong, platformer, sokoban, scroller and adventure (with `LDH_GBCLI` set), as Revision 1305 did. Also compare `ldh ir --json` for every program under fixtures/programs. cli_budget's pinned Pong bytes must not move.
2. **The RPG.** `ldh test examples/rpg --on both` passes as before (R1's seeded battle runs every message path through the shared `msg`). `ldh budget examples/rpg --rom` gives the built saving, recorded in the doc with its command. `ldh ir examples/rpg` shows one `race@254 branch 2`.
3. **Lowering tests** (crates/ldh-lower/tests/it/task_shares.rs, threshold forced through the test option):
   - one body, one frame and one record set per pair;
   - copies below the threshold;
   - an ineligible body stays copied (one test per statement in § Which tasks may share, each also asserting a sibling eligible task still shares);
   - the walk order of shared records;
   - every enclosing race's `nested` and `finals` include the pair's.

   Gotcha ▸ "A proc's blocks are in `Program::routines`": scan both.
4. **Agreement tests** (crates/ldh-oracle/tests/it/task_shares.rs, `must_agree`, through `ldh_lower::lower_with(&checked, Options { share_ops: 0 })`, which shares every pair with two or more sites). Each is red first, or a mutant shows it would catch the fault:
   - two sequential sites with different arguments, a value (`let x = await t()`), and code after each `await` that the ROM must run (continuation reach);
   - an `msg` shape (race of `say` and `wait`) won by each branch, from 3 sites;
   - an outer race in the caller won while the shared body waits, its `finally` and the body's `finally` both running, then the task awaited again from a later site;
   - a `return` out of a race in the shared body, at 2 sites;
   - a scene change from another trail and a kill of a one-slot actor while the body waits (phase-5 abort entry);
   - shared in shared, shared in copied, copied in shared;
   - two handlers awaiting one task at once (sok_tasks' shape);
   - a `when` handler's sites;
   - an actor trail reading `self` in the body;
   - sites inside a `repeat`, a range `for` and an array walk whose body waits (the RPG's FIRE branch shape);
   - a template text argument with a hole.
5. **Mutation probes for review.** Each of these must turn a test red:
   - drop the continuation's `reach` mark;
   - leave the shared records out of an enclosing race's `nested`;
   - put the shared `finally` bodies after the trail's own;
   - place the shared records after the trail's nested races;
   - start the body's staging floor at 0.

The option is library-only: `ldh_lower::lower` keeps its signature and calls `lower_with` with the default **[Ben, question 4]**.

## Docs to change in phase 2

- 06 ▸ Trails: the sentence at 06-compilation.md:88, "a `task` is the only waiting callee, its body lowered in place at each `await` with a frame per call site (T18)", gets a revision for the shared case.
- 06 ▸ Frames (:89): one frame per shared pair, with the return index.
- patterns.md: a new Errata after 38 and 255, and T18's row brought back to what is built.
- The leaf `nmnvae` note: the wall cleared, with the figure.

> **Done 2026-11-22 (phase 2):** 06 ▸ Trails got Revision 1480 and 06 ▸ Frames Revision 1481. patterns.md got Errata 432, a pointer to it from Errata 38, and a note under the T18 row. Leaf `nmnvae` has a note with the figures.

Nothing here goes in the backlog unless Ben declines question 1, in which case "one body across trails" is parked with what would un-park it: a game whose task crosses the threshold on many trails at once.
