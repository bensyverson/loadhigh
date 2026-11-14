# Proposal: the flow analyses as dataflow over the typed core (2026-11-13)

For decision `gWYQ9r`, after the cut-over `kVipam`. Written by the integrator at the end of the fortieth session. Ben asked whether the implementation's architecture explains the steady stream of edge cases; this is the answer's second half. The first half is the cut-over itself: one checker, not two.

## The problem

Once the cut-over lands, the front of the toolchain has the right shape:

- a lossless CST from a recursive-descent parser (ldh-syntax, about 3,800 lines);
- desugaring to a small Core;
- name resolution;
- bidirectional typing with one entry point (part 12 ▸ Typing: one entry point);
- a typed AST that the interpreter runs (and later the backend).

The analyses that come after typing do not have that shape. Four groups walk the CST by hand and read types from side tables keyed by CST nodes:

| Group | Where | Size (`wc -l`, 2026-11-13) |
|---|---|---|
| Effects: wait and kill facts, D-REF-ACROSS-WAIT, D-FINALLY-EFFECT, budgets, emit cycles, pool kills, moves | `crates/ldh-check/src/effects/` (36 files) | 6,937 |
| Optional flow: D-OPTIONAL-UNCHECKED, D-NEVER-NONE, early-exit remedies | `optional_*.rs`, `early_exit.rs` | about 4,400 |
| Exclusivity: overlapping `inout` arguments | `exclusivity.rs` | (in the 4,764 below) |
| "CFG checks": D-LOOP-UNBOUNDED, D-LOOP-WITHOUT-WAIT, W-UNREACHABLE | `effects/cfg.rs` | (in effects) |

`optional_*.rs`, `early_exit.rs`, `exclusivity.rs` and three effects files together come to 4,764 lines.

The "CFG checks" build no control-flow graph: they are a structural walk of statements. Each group re-decides for itself what `wait`, `return`, `break`, `finally`, `race`, `par`, `suspend` and a call do to what it tracks.

### What that cost this session

Every one of these was found in the fortieth session, and every one is this design's fault, not a typo's:

- **rv66b F1.** The optional judge read `b.mate`'s type from a side table in which today's typing had left the unwrapped `b` as `Ball?`, so the field read through it typed Unknown and went unjudged.
- **`a4KK5Z`.** Both checkers' optional flow treat a `return` in a `finally` as leaving the trail, after Ben ruled it leaves only the `finally` (Seventy-eighth round 4). The interpreter was fixed in one place. Each analysis walk has its own copy of the rule, and each must now be found and fixed.
- **`5phtAV`.** A hand-written per-access scan of the whole item (`early_exit.rs ▸ waits_between`, among the suspects) made one linearity probe 15 times slower. A walk that rescans for each fact is quadratic by default. A dataflow pass is linear by construction.

  > **Correction (2026-11-13, forty-first session):** the cause named above was a guess, and it was wrong for this probe. Agent quad67 sampled it with `/usr/bin/sample`: about 97% of the time was in `early_exit.rs ▸ guard_holds`, which walked the rest of the block at each early exit, in both checkers. `waits_between` is a second quadratic of the same shape that this probe does not reach; a new probe (`early_exit_linear.rs`) showed it. Both are now answered from one index per item (`ExitIndex`). The point stands: each was a per-fact rescan.
- **rv66a F1 and F2.** The interpreter ran a `finally` two different ways depending on how its race ended. The analyses mirror the same split, because each encodes "how a race ends" separately.
- **The `optional_passed` table** (12 Revision 41). The `hurt(c)` judgment needs the expected type, which only typing knows, and where `c` is unwrapped, which only the flow walk knows. Today a new side table joins them. The cut-over deletes the typing that fills it, so it must be replumbed.
- **rv66c F1.** Two effects files each had their own "is this argument a pool" filter that read only a bare name. A third place still has to be checked by hand whenever the language adds a form.

## The proposal

### 1. One flow graph, built once, from the typed program

A new module, call it `flow`, builds a control-flow graph per body (script, handler, task, proc, fn, `finally`) from the typed AST. Its nodes are statements and the evaluation points inside them that matter: a call, a spawn, a kill, a wait, a field access through a reference. Its edges carry the language's control rules, written once:

- **Sequencing:** `if`, `match`, loops, `break` and `continue`.
- **`return`:** to the body's exit, through every enclosing `finally` innermost first. In a `finally`, `return` reaches only the `finally`'s own end (Seventy-eighth round 4).
- **`race` and `par`:**
  - each branch from the fork;
  - every branch's exit to the losing branches' `finally` bodies, then the statement's own `finally`;
  - a `break`, `continue` or `return` in a branch through all of them.

  These are 04 §3 and §4, as the interpreter's `race.rs` now runs them.
- **Waits:** `wait`, `yield`, `await`, and a `suspend` that must wait are distinguished *wait nodes*. Every fact that a wait can invalidate is killed there.
- **Calls:** a call node carries its callee's *summary* (below), not an inlined body.

Each statement kind gets one builder function. A new statement form means one new builder, and every analysis then sees it.

### 2. Each analysis is a small lattice over that graph

A standard worklist solver runs each analysis to its fixed point. Each analysis supplies only its fact type, its join, and a transfer function per node kind:

| Analysis | Fact | Direction | Replaces |
|---|---|---|---|
| Reachability | reachable or not | forward | W-UNREACHABLE's walk |
| Loop waits | "a wait since the loop head" on each path | forward | D-LOOP-WITHOUT-WAIT's walk |
| Unwrapped names | the set of names an `if let` / `guard let` unwrapped that still hold (must, so intersection) | forward | the optional flow walk's scope tracking |
| References across waits | references held across a wait whose kind may be killed | forward | `refwait.rs` |
| Exclusivity | the places each `inout` argument borrows | per call | `exclusivity.rs` |

The optional rules got simple once only `if let` and `guard let` unwrap (Seventy-sixth round). The unwrapped-names analysis is then almost all scoping plus "a wait that can kill the kind ends it". That kill rule is the part no walk agrees on today (rv66b's notes, 12 Revision 41).

D-OPTIONAL-UNCHECKED itself becomes a check at each access node: is this a field read, write, kill or pass through a value whose type is optional and whose name is not in the unwrapped set here? The elaborator already knows the expected type at a pass site, so the `optional_passed` table disappears.

### 3. Per-callable summaries, computed bottom-up

The effect facts the effects pass already computes become one summary per callable: may wait, may kill which kinds, kills in which pool parameters, may `goto`, `emit` or `spawn`, which `inout` places it touches.

They are computed over the call graph's strongly connected components, callees first. The call graph is already acyclic for `fn`, and checked for emits. A call node's transfer function reads its callee's summary. This replaces the scattered "does this proc kill through its parameter" logic (`pool_kills.rs`, `local_calls.rs`, `finally_effect.rs`) with one table.

### 4. Diagnostics keep their codes, wording and spans

The typed AST keeps every node's origin (part 12, guarantee 6). So each diagnostic can be reported at the same span with the same wording. Lints and fix, which read codes and spans, need not change. The existing tests are the oracle: a port is done when its old tests pass unchanged, or changed with a stated reason.

## The decision this needs first

**The typed AST exists only for a program with no errors.** The flow analyses must also run on a program that has a type error elsewhere: a user fixing one mistake should still see D-OPTIONAL-UNCHECKED on another line. Two options:

- **(a) Build the graph from Core, with types from the elaborator's tables.** Core exists for every program that parses. This keeps a side table, but one keyed by Core nodes and filled by the same elaborator that types them, not re-derived. It is smaller to build.
- **(b) Make the typed AST always exist, with an `Error` node wherever typing failed.** This is the rust-analyzer and Roslyn approach. The interpreter and backend refuse a tree that holds any `Error` (today's `typed == None` becomes "has errors"). The analyses treat `Error` as Unknown poison (part 12 ▸ Unknown is poison) and report nothing through it.

**Recommendation: (b).** It removes the last side table. It gives the fuzzer's typed-AST property a tree to check on every program. It makes "accepted but not typed" (the class `untyped_survey.py` exists to find) impossible by construction. It costs one elaborator leaf before the first port.

## How to port, given what the two-checker transition cost

The shadow-mode transition paid for every rule twice, and every disagreement became a finding. The port should not repeat that at length:

- **One analysis per leaf.** Build the new pass, run it beside the old one over the test suite, the corpus and a fuzzer run, and settle every difference. Then **delete the old walk in the same leaf**. No feature flag outlives its leaf.
- **Order, simplest first, so the graph builder is proven before the hard analyses lean on it:**
  1. The graph builder, with reachability and loop waits. These are small, and their diagnostics are well tested.
  2. Unwrapped names and D-OPTIONAL-UNCHECKED. This is the largest source of findings, and it retires `optional_passed` and the early-exit scans.
  3. Callable summaries, then references across waits.
  4. Exclusivity.
  5. Whatever of `effects/` remains: budgets, emit cycles, moves. Each either moves or is recorded as staying on the CST with a reason.
- **Measure each step:** `wc -l crates/ldh-check/src` before and after; the warm suite's time (AGENTS.md's 30 s line); `scripts/pre-release.sh` for the linearity probes; the fuzzer's long run.

## What this does not change

- The parser stays.
- Formatting and fixes stay on the lossless CST.
- The elaborator's typing stays, apart from option (b)'s `Error` nodes.
- The interpreter stays.
- The language does not change: every diagnostic and every rule stays as the design parts state them.

## What would make this the wrong call

- **The cut-over shows the flow passes are already stable.** After the cut-over, the side tables come from one typing. If the fuzzer and the next two reviews find no flow-pass defects, the case weakens to cleanliness alone. Then leave the passes on the CST, and park this in `project/backlog.md`.
- **The port costs more than a few sessions.** If the graph builder alone needs more than a session, stop at step 1 and re-decide.

## Questions for Ben

1. The direction: move the flow analyses onto one graph with per-analysis lattices?
2. Option (a) or (b) for programs with errors? The recommendation is (b).
3. The port discipline: one analysis per leaf, the old walk deleted in the same leaf, no long shadow period?

> **Ben's answers (2026-11-13, after reading this in full):** yes to all three — the direction, option (b), and the port discipline — and to this order: the cut-over (`kVipam`) first, then option (b)'s `Error` nodes as their own leaf (`48599m`, worth building even if the port is parked), then measure, then decide the port by "What would make this the wrong call" above. Each port leaf still compares the old and new analysis over the tests, the corpus and a fuzzer run before deleting the old walk.
