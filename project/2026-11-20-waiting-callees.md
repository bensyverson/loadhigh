# Waiting callees on the ROM: no callee waits; some stop their caller

2026-11-20, leaf `XfwjIa` (designer callees65), under stage 4 (`1n5eTd`); a design doc, no product code. The question for Ben is [question 908](design/11-answered-questions.md#908-how-should-the-rom-lower-a-proc-that-can-stop-its-callers-trail-found-2026-11-20-leaf-xfwjia--ruled-2026-11-20).

**Finding: the leaf's premise is wrong.** No `proc` or `fn` can wait in the language: 03 ▸ Callables says a proc "may wait: no", and the checker refuses one that does (D-PROC-WAITS). A waiting callee is a `task`, and the ROM already lowers each `await` by putting the task's body in place at the call site, with a frame per call site (T18, crates/ldh-lower/src/tasks.rs). `emit`, `goto`, a `kill` that can name the caller's own actor, `spawn` and `suspend` inside a proc need no suspension. What they need is a **non-local stop**: the statement can stop the caller's trail (04 §3), so the proc's body stops at that statement, its caller stops at the call, and the caller's `finally` bodies run there. The ROM can already do this for a proc with no parameters, locals or value: it puts the body in place (crates/ldh-lower/src/frames.rs ▸ `inlined`), and the same `emit`/`goto` lowers there.

**Recommendation:** extend that path. **Put in place, at each call, every proc whose body can stop its caller or needs its caller's turn**: one that holds, at any depth of proc calls, an `emit`, a `goto`, a `kill` that can name the caller's own actor, a `spawn` or a `suspend`. Its parameters and locals stay in its one static frame, and a value comes back through the frame's result slot. This adds no cycles on any path and no WRAM. It costs ROM: the body is copied at each call site past the first. No real program has such a proc today, so that cost has not been measured on one. A stop-signal shape (B) is the fallback if ROM ever bites. Refusing these statements in procs (D) would undo rulings already made, for no cycle gain.

## What is refused, and what each needs

The lowering refuses these statements in a K1 routine (a `proc` with parameters, locals or a value, or any `fn`): crates/ldh-lower/src/code.rs ▸ `stmt_unpinned`, "`{stmt}` in a proc or fn (K1's callees never wait)". It also refuses, in kills.rs ▸ `kill_other`, "a `kill` in a proc or fn that can name its caller's own actor (the caller stops inside the call; K1's callees return)". What 04 and the interpreter do with each:

| statement in a proc | does the language allow it | what it does to the caller (04 §3; ldh-interp) | needs a suspension? |
|---|---|---|---|
| `wait`, `await` of a waiting task, a `repeat` or `for` that waits, `cut`, a `race`/`par` whose branches wait | **no**: D-PROC-WAITS ("proc p reaches wait at :2 via wait 1; remedy: declare it task and call it with await", `ldh check` on a three-line probe) | n/a; the lowering's refusal is a backstop that checked programs never reach | n/a |
| `goto S` | yes | the issuing trail stops at once and its `finally` bodies run; the scene change is phase 5's (04 §3 ▸ "`goto` diverges"). A proc in an expression stops its caller at the statement, the assignment not made (question 352 (a), rulings ▸ Seventy-third round 1). The interpreter returns `Flow::Stop` (control.rs ▸ `goto_stmt`), which a call passes up (stmts.rs ▸ `Called::Stopped`) | no: a stop |
| `kill` (self), or `kill e` where `e` can be the caller's own actor | yes | "a trail stops at the end of the statement during which its slot was killed, whatever killed it"; "a proc's body stops at the statement that killed its caller's slot, … and its caller stops at the call" (rulings ▸ Fifty-first round 5, question 366 (a)). Interpreter: `kill_stmt` gives `Flow::Stop` when the target is the owner | no: a stop |
| `emit E` | yes | runs the handlers' entry blocks inside the statement. If one of them kills the emitter's slot, the emitter stops when the `emit` returns (rulings ▸ Fiftieth round 1, question 320 (b)), "wherever the `emit` is, a proc's body included". A `goto` inside an entered handler stops only that handler (interp test `rv28.expr_stop.a_stop_in_an_entered_handler_does_not_stop_the_emitter`) | no: a stop, plus the emitter's turn position for the K8 raise (06 ▸ Resume, `wEmitPos`) |
| `spawn` | yes | stops the spawner only when a default it runs kills the spawner (rulings ▸ Fifty-first round 5). A `recycle` replacement of the spawner is refused by name anyway ("a spawn into a `recycle` pool from code its own members can run") | no; it needs the caller's scene reach (call_reach.rs) |
| `suspend [others\|names]` | yes; "issues as its calling trail" (06 ▸ Trails, Revision 23) | sets its site's bit at the statement, which freezes the rest of the walk | no; it needs the caller's trail and its site bits |

So none of the five that the language allows needs a callee to keep a resume point across ticks. Three of them (`goto`, an own-slot `kill`, `emit`) need the caller to **stop at the call** when the callee stopped. All five need facts **that belong to the caller's turn**: whose slot this is, which trail, which scene, which side of a record the emitter lies on. A K1 routine is lowered once, owner `Scene(0)`, `Turn::NESTED` (routines.rs ▸ `lower_routine`), so it has none of those facts.

The existing in-place path shows the split. These two programs differ only in a parameter:

```
proc leave() { emit ping; goto Away }      // lowers: put in place (frames::inlined)
proc leave(n: u8) { emit ping; goto Away } // refused: "`emit` in a proc or fn (K1's callees never wait)"
```

(Each called from `every frame` of an actor with `on ping { kill }`; `target/debug/examples/build_survey` on the two files gives `ok` and `refuse` at a556f55f.) Whether the put-in-place one agrees with the interpreter on the ROM was not run here. It takes the trail's own `emit`, stop and `goto` code, and the order cases test that code.

## How many programs each shape reaches

`python3 -I scripts/build_survey.py --list` at a556f55f lowers 1,625 programs and refuses 447 at their first refusal. Real programs are the corpus, std, help, design blocks and fixtures; "interp" programs are ldh-interp's test snippets, as the script classes them:

| first refusal | all | real | the programs |
|---|---|---|---|
| "`emit` in a proc or fn" | 7 | 0 | rv27/rv28 `expr_stop` probes: a proc in an expression whose `emit` kills its caller |
| "`kill` in a proc or fn" (self) | 5 | 0 | rv28 `expr_stop` and `stack` probes |
| "`goto` in a proc or fn" | 2 | 0 | rv27 `expr_stop`, rv28 `expr_stop` |
| "a `kill` in a proc or fn that can name its caller's own actor" | 1 | 0 | rv28 `a_kill_of_self_by_reference_in_an_expression_proc_stops_the_trail` |
| "a spawn in a proc or fn" | 5 | 0 | pool_params, rv67b probes |
| "a spawn with `else` in a proc or fn" | 5 | 0 | pool_params, rv67b probes |
| "`suspend others` in a proc or fn" | 0 | 0 | reachable: a proc holding `suspend others { a = n }` checks clean and is refused (probe, build_survey) |
| **total** | **25** | **0** | |

These counts are lower bounds. The survey shows only each program's first refusal, so a program refused earlier for something else, and holding one of these too, is not counted. A text scan of the real programs' proc bodies (a scratch heuristic, not kept: each `proc` or `fn` body, its braces matched, searched for `\b(emit|kill|goto|spawn|suspend)\b`, over spikes/s4, spikes/s8, fixtures/programs, std, examples, crates/ldh-help/text and the design parts' `ldh` blocks; an over-approximation) finds no `emit`, `goto` or self-`kill` in any proc. It finds `spawn` in **spikes/s4/shmup.ldh's `fire`, `fire_aimed` and `die`** (which the survey skips for checker errors, so they are uncounted), in 05-kernel-shmup's `aimed`, `fan` and `burst`, and in 05-kernel-sequencer's `show`. It also finds 05-kernel-shmup's `pulse(victims: pool Actor, …)`, whose `kill v` can name its caller's own actor when a member of the pool it is passed calls it. The brief's counts were 6, 5 and 2. `emit` is now 7, and the brief left out `spawn`, the largest row and the only one a real game (the shmup) needs.

## The shapes

What R7 has to keep: the scroller's worst gameplay tick is 96.3% of the frame and the platformer's 58.5% (rulings ▸ Hundred-sixth round 1; project/2026-11-19-r7-scroller-levers.md). None of the four reference games has a proc that stops or spawns (above), so any shape is free for them unless it adds cost to a call that cannot stop. Every shape below adds none to such a call.

### A. Put in place every proc that can stop its caller or needs its caller's turn (recommended)

**The set.** A fact computed over the acyclic call graph (D-RECURSION), like `waits`. A proc is **placed** when its body holds, at any depth of proc calls: a `goto`; a `kill` self; a `kill e` whose kinds can include a kind that calls it (kills.rs ▸ `kind_calls`, the test that refuses it today); an `emit`; a `spawn`; or a `suspend`. Every caller of a placed proc on the way up is itself placed, so a non-placed K1 routine never calls a placed one. A `fn` is never placed, since its purity rules allow none of these. Today's `frames::inlined` set (no parameters, locals or value) stays placed as it is.

**Trail and frame layout.** Nothing new. The body is lowered as the caller's own statements, as `call_stmt` does now for a parameterless proc and `await_task` for a task. So a `goto` takes `stop_trail` (races left, `finally` bodies innermost first, suspend sites cleared, `LeaveFor` inside a `for` body). A `kill` self takes the caller's `Op::Kill` and End. An own-kind `kill e` takes `kill_other`'s `stop_if_killed`. An `emit` takes the caller's `EmitSite`, `wEmitPos` place, raise analysis and `stop_if_emit_killed`. A `spawn` takes the caller's scene reach. A `suspend` takes the caller's trail. The parameters and locals live in the proc's **one static frame** (frames.rs ▸ `frames`, as K1 has it). The arguments are stored there as `call` stores them, the body reads them there, and a `return v` writes the frame's `ret` slot and leaves through `inline_exits`. The statement around the call (`let v = p()`, `x = p()`, `x += p()`, `a[i] = p()`) then reads `ret`. A stop leaves before that read, so the assignment is not made, as question 352 (a) has it. **A per-call-site frame is not needed**, as it is for a task, because a proc never waits, so no two activations of one proc are ever live at once:
- not across ticks (D-PROC-WAITS);
- not by recursion (D-RECURSION);
- not through an `emit`: a proc active at an `emit` contains it, so a handler whose entry block reaches that proc again reaches that `emit` again, which is D-EVENT-CYCLE. This holds even when the inner `emit` is guarded off: `proc tell(n) { if n == 1 { emit ping } … }` with `on ping { tell(2) }` is refused, "emit ping → on ping emits ping via tell" (`ldh check` probe);
- not through a field default: a proc active at a `spawn` contains it, and a default reaching it again spawns its own kind, D-DEFAULT-SPAWNS-OWN-KIND (03 ▸ Callables, Revision 721, "through any depth of proc calls").

**WRAM per trail:** 0 bytes. The static frame exists either way, and a placed proc's frame is the K1 frame it would have had.

**Cycles on the common path:** 0. A call that cannot stop stays a K1 call, unchanged. A placed call gets cheaper: no `call`/`ret` (6 + 4 M [I, SM83 timings]), no `save_temps`/`restore_temps` around it (crates/ldh-gb/src/calls.rs), and ldh-opt's forwarding can carry the arguments into the body (06 ▸ Optimization passes, pass 1), which K1's frame stores prevent. The tests added after the call are the trail's own (`stop_if_killed`: one compare of the slot byte, as after a trail-level `emit`). The program would have them anyway if the statement were written in the script.

**ROM:** the body once per call site instead of once. The extra is about (sites − 1) × body − 3 × sites (each `call nn`) − 1 (the `ret`) bytes, plus whatever saving forwarding finds; the argument stores are the same either way. Nesting multiplies: a placed proc called by a placed proc is copied into each of its caller's copies. That stays finite because the graph is acyclic, and it is charged in `ldh budget`'s ROM by class. **Not measured**: no program that lowers has a placed proc with parameters, and the probes' bodies are one to three statements. The shmup is the first real case once it checks. In spikes/s4/shmup.ldh, `fire` (two statements) has one call site, `die` (four statements) three, and `fire_aimed` (three statements) five (`grep -n "fire(\|die(\|fire_aimed(" spikes/s4/shmup.ldh`). So `fire_aimed` is copied five times, the most that program would grow.

**Interactions:**
- `kill`, `goto`, scene change: the caller's own code, which the order cases and rv166's `goto` fixes test. A `goto` from a later race branch stops at its parent's turn (races.rs ▸ `goto_stmt`).
- `finally`: a `finally` may not call a proc that emits, kills or goes to a scene (D-FINALLY-EFFECT, 04 §3 ▸ Lifecycle, Revision 81). So no stopping proc is placed inside a `finally`. A placed proc that only spawns or suspends is refused there too (`spawn` is in D-FINALLY-EFFECT's list; a `suspend` in a `finally` lowers through `final_suspend`, which the placed body reaches unchanged).
- Race exits: a placed proc in a race branch stops the race as a `goto` there does. "`emit` in a `race` branch" stays refused by name (6 programs), now also for an emitting proc placed in a branch. That refusal names the construct; it is not a divergence.
- Recycled pools: the existing refusal of a spawn into a `recycle` pool from code its own members can run is decided on the caller's owner. A K1 routine's owner is `Scene(0)` and cannot tell, so placing makes this more precise.
- Handlers: a placed proc in an entered handler stops that handler only, because the handler's End is what its stop takes, and the emitter goes on (interp test above).
- `for` over a pool: placed code inside a `for` body has `self.item` set, so `goto` pops the pushed base first and a self-`kill` keeps today's refusal ("this `kill`").
- `allow tear`: an `emit` inside the block stays refused by name ("an `emit` inside an `allow tear` block"), as written in a script. A placed proc's writes take the caller's tear context directly, with no `tear.callers` fact needed.
- Banking: the copy lands in the caller's script bank (06 ▸ Banking, Errata 100), which saves a trampoline. A routine's tables that only its scene reads follow its scene as before.
- The optimizer: ldh-opt's own `inline` pass (16 LIR ops) works on LIR after this. A placed body is already code, so the two do not interact.

**What it costs to build** (sized for the leaves): `call_stmt` and the value-call sites take the placed set instead of `frames::inlined`; `store_args` into the proc's static frame (tasks.rs uses it for a task's per-site frame); a `return v` from placed code into `ret` (today "a value returned from an inlined proc" is refused, and "an `await` as a value", 2 programs, is the same gap for tasks, so one leaf serves both); the placed-set fact (a walk like reach.rs's). The body's temporaries start past those the caller keeps, as a task's do and as ldh-opt's inline places them, and anything past LIR's 8 bytes spills as the lowering already does. Then the 25 programs above, each re-run on the oracle (`agrees_or_is_refused`).

### B. Keep K1 calls; carry the stop out through a signal

**Layout:** one program byte `wStop`, and where a routine can see an own-slot kill, a program word `wTurnBase` holding the turn owner's slot base. Each trail-level call site of a stopping routine stores `wTurnBase` from DE or from the `for` body's pushed base: 10 M [I]. Inside the routine, after each statement that can stop, test and `ret`:
- a `goto`: set `wStop`, `ret` (5 + 4 M);
- an own-kind `kill e`: compare the slot with `wTurnBase` (about 14 M [I]);
- an `emit` or a spawn: read `[wTurnBase]`'s state byte (about 12 M [I]).

At each routine-level call site of a stopping routine: test `wStop` or the slot, `ret` (7–8 M [I]: `ld a,[nn]` 4, `and a` 1, `jr` 2/3). At each trail-level call site: the same test, then clear `wStop` and take the trail's stop path.

**WRAM:** 3 program bytes; 0 per trail. **Cycles on the common path:** 0 for routines that cannot stop. For a stopping routine, 10–25 M per call on the path that does not stop. **ROM:** a few bytes per stopping statement and per call site.

**What it costs to build, and why it is not recommended:** besides the signal, every emit site in a routine needs the raise analysis done for **each caller's turn position**. That is the union of the callers' places, so the dynamic `wEmitPos` compare wherever they disagree, plus a dispatch through the event's vector rather than a scene's direct label, since a routine runs in several scenes. A spawn needs the routine's scene reach (`run_scenes`, which exists). A `suspend` needs the issuing trail, which a routine only has through `wTurnBase` and a trail id. That is two new runtime mechanisms and a new analysis, all of which A gets free by being the caller's code. B is the lever if A's ROM ever bites: a large placed proc with many call sites. A per-proc switch (placed when `sites × body` is under a threshold, B otherwise) would choose between them.

### C. A suspending callee: a per-trail callee stack, per-call-site frames with a resume point, a proc run as a joined task

The brief's shapes. **Not needed**: nothing the language allows makes a proc or fn wait. The waiting callee the language has, `task`, already lowers as the third of these on the ROM: its body placed in the awaiting trail, its waits storing to the awaiting trail's record, its frame per call site (tasks.rs, T18, patterns.md Errata 38). A per-trail callee stack would cost a stack pointer per trail (2 bytes × trails: 22 bytes at the platformer's 11 trails, 104 at the shmup's 52 [I, 06 ▸ Trails' counts]) plus a push and pop on every call. It buys only recursion-free code sharing for tasks, which ROM has not yet needed. The task gaps that remain are separate backend leaves, each counted by the same survey run: "an `await` in a pooled kind's code (a task's frame per slot is not built)" 1, "an `await` as a value" 2, "an `await` as a record or vector" 1, "a `race` or `par` in a task" 1, "a `cut` in a `race` branch or a task" 1; 0 real programs in each.

### D. Refuse these statements in procs, in the language

Make `emit`, `goto`, a `kill` that can name the caller, `spawn` and `suspend` legal only in scripts, handlers and tasks. A proc could then never stop its caller, and question 352 (a), the Fiftieth round 1's "a proc's body included", and the Fifty-first round 5's "a proc's body stops at the statement" would all be withdrawn. It costs authors the helper shape the shmup is written in (`proc fire(s)`, `proc die(at, points)`: spawn, play, score; `spawn` could be kept legal, since it stops only through a default) and the kernels' `pulse`. The interpreter and checker would change, and roughly 25 interpreter tests would be rewritten. It saves the ROM nothing that A costs, since A adds no cycles. **Not recommended.**

## Recommendation

**A.** Build it as these leaves under stage 4:
1. **The placed set**: the fact, `call_stmt` and the value-call sites using it, the arguments stored to the static frame, `return v` through `ret` (shared with "an `await` as a value").
2. **The stop through placed code**: the rv27 and rv28 `expr_stop` and `stack` probes on the oracle.
3. **`spawn` and `suspend` in placed procs**: the pool_params and rv67b probes, and the shmup's `fire`/`die` once spikes/s4/shmup.ldh checks.

Then the refusals at code.rs ▸ `stmt_unpinned` for these five statements, and kills.rs ▸ `kill_other`'s caller-kind refusal, become unreachable assertions: a placed proc never reaches them as a routine.

**Every builder's TASK carries this line:** "Before coding, list every place this rule must reach in both checkers, and what your change makes newly reachable; test each." Here the checker side is unchanged; the reach is every statement that today's `frames::inlined` path handles plus parameters, locals and a value.

## What 06 should say

In 06 ▸ Lowering waits ▸ Trails, after "A `suspend others` in a callable issues as its calling trail, and a callable has no resume point of its own …", add:

> **A callable never waits** (03 ▸ Callables, D-PROC-WAITS): a `task` is the only waiting callee, its body lowered in place at each `await` with a frame per call site (T18). **A `proc` that can stop its caller's trail, or that needs its caller's turn, is lowered in place at each call** rather than through K1. That is one that holds, at any depth of proc calls, a `goto`, a `kill` that can name its caller's own actor, an `emit`, a `spawn` or a `suspend` (04 §3: such a statement stops the caller's trail at the call, the call's assignment not made, its `finally` bodies run there). Its stop, its `emit`'s place and raise, its spawn's scene reach and its suspend site are then its caller's own. Its parameters, locals and value stay in its one static frame, since no two activations of a proc are live at once: D-PROC-WAITS, D-RECURSION, D-EVENT-CYCLE and D-DEFAULT-SPAWNS-OWN-KIND refuse every way to start one inside another. A call of such a proc costs no cycles over the same statements written in place; its ROM is its body at each call site.

and correct the leaf's premise where 06 or the plan says a proc may wait (the breadth-pass plan's item 4 and leaf text say "waits inside procs and fns"; 04 never allowed one).
