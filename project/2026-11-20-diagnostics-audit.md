# Diagnostics audit: every code's wording and fix, the accept-all verb, and the help examples (2026-11-20)

For Ben to rule on (leaf `i8n1rZ`). Ben, 2026-11-11: "we should do a pass on the wording of the error text, along with a review of whether a fixit could be suggested. I want as many things as possible to be fixit-able, and we maybe want a verb or flag that accepts all fixits." His standing rule: "if we *can* offer a fixit, we should" (rulings ▸ Forty-seventh round 1). This doc changes no code and no design part. Every rewording below is a proposal, because 08's code rows are byte-tied to `crates/ldh-diag/src/catalog.rs` by `crates/ldh-diag/tests/it/catalog_matches_08.rs`. Once Ben rules, the accepted rows become leaves (▸ Proposed leaves).

## Summary

**The catalog has 207 codes**, not the "about 165" the leaf says: 165 errors (`D-`), 20 warnings (`W-`) and 22 lints (`L-`) (`ldh help codes | grep -cE '^  [DWL]-'`). The catalog marks 16 codes always fixable (14 `D-`, W-INEXACT-LITERAL and the unbuilt L-VAR-NEVER-MUTATED), 16 fixable at some sites, and 175 never (the `grep` in ▸ How this was measured). One code also carries a suggestion: D-TYPE-MISMATCH's `round(v) as u8`. **58 codes are in the catalog but nothing emits them yet:** 27 `D-`, 11 `W-` and 20 of the 22 lints, because `crates/ldh-lint` is a 14-line stub. They are marked † in the tables, and their verdicts read the catalog text alone.

| verdict | count |
|---|---|
| wording **ok** | 174 |
| wording **reword**: true, but vague, a fragment, or missing what to type | 29 |
| wording **wrong**: untrue for a case the checker meets | 4 |
| fix **has**: carries one today that works (L-VAR-NEVER-MUTATED once ldh-lint is built) | 31 |
| fix **broken**: the catalog promises a fix the checker never attaches | 1 (D-LET-REASSIGNED) |
| fix **add fix**: could carry one that cannot change a value (applied by default) | 19 |
| fix **add suggestion**: could carry one that can change a value (applied only with `--all`) | 54 |
| fix **none**: the remedy needs the author's judgment, art, or a budget choice | 102 |

Codes that already have a fix and could also gain a suggestion are counted under **has**. The proposed fixes would take fixable codes from 32 to 51 (25%), and to 105 (51%) once suggestions are counted. The verdict counts tally the Wording and Fix columns of this doc's 207 code rows, one per code (`grep -cE '^\| (D|W|L)-' project/2026-11-20-diagnostics-audit.md` gives 207).

**The top ten changes, by value** (how often a beginner or an agent hits the code, times how much the change saves):

1. **D-LET-REASSIGNED promises a fix it never gives.** The catalog marks it `Always`, and `ldh help D-LET-REASSIGNED` says "ldh fix applies it", but the elaborator attaches no edit (crates/ldh-check/src/core_lang/elab/place_base.rs:57). Seen with `let x: u8 = 1` then `x = 2`: no `fix:` line. Build the fix, `let` → `var` at the declaration, and mark the row `fixable when the name is a let declaration (not a name if let or guard let unwrapped)`.
2. **A `say` (or `menu`, or `fade`) written without `await` is reported as D-RESERVED-NAME, "`say` is a reserved word / rename it".** Both the message and the remedy are wrong: the author wrote a statement, not a name. Seen in a scene and in a proc. Report it as a wait form missing its `await`, and give a fix that inserts `await ` (▸ Names, D-RESERVED-NAME).
3. **D-MIXED-TYPES gets a default fix.** Its remedy already prints the exact edit (`write total + (points as u16)`, seen), and the edit only widens, so it keeps every value. This is the commonest arithmetic error a beginner meets.
4. **D-UNKNOWN-NAME picks its "nearest" name only from names that can stand in that position, and learns the slips other languages teach.** Seen: `var x: u9` gives "nearest: x" (a variable offered for a type), and `null` gives "nearest: Ball". `null`, `nil` and `None` → `none`, and `True` and `False` → `true` and `false`, are default fixes. `int` and `string` get a plain message ("LoadHigh has no int: integers are u8, i8, u16 and i16"; `string` → `text`). Whether a one-typo nearest name gets a fix is Question 1.
5. **D-SYNTAX learns the common slips, and stops pointing at a design doc.** Fixes for `elif` → `else if`, `x++` → `x += 1`, `if x = 1` → `==`, `let x == 1` → `=`, and `===` → `==`. The remedy "rewrite the code here as the grammar allows (02-grammar)" names a file an agent working with `ldh` does not have; name the `ldh help` topic for the construct instead.
6. **D-LOOP-UNBOUNDED's remedy is the fixed text `write while c max 8 { }`, whatever the loop.** Seen for `while i < 9` and for `loop { }`, and `loop max 8` does not parse. Fill in the loop's own head (`while i < 9 max N`, or `while true max N` for a `loop`). Where the loop counts a local from one constant to another, add a default fix that inserts the bound the count already reaches.
7. **D-PROC-WAITS gets a default fix, the mirror of D-TASK-NEVER-WAITS's:** `proc` → `task`, and `await ` before each call, where every call is a statement or a whole right-hand side in a task or script. Its direct-wait wording also reads badly ("proc hurt reaches wait at :1 via wait 3", seen).
8. **D-OPTIONAL-UNCHECKED gets a suggestion,** the commonest optional error: ` else { return }` after a `spawn` binding, or a `?.` chain for a statement use. Its remedy already lists both (seen).
9. **Three cheap fixes that keep meaning exactly:** D-UNION-EQUALITY `a == .idle` → `a is .idle`, D-ARG-ORDER labels the stray positional argument with its parameter's name, and D-STATEMENT-IN-ARM wraps the statement in `{ }`.
10. **The spelling remedies say what to type.** Four rows (D-LOGIC-SPELLING, D-SAV-SPELLING, D-COND-SPELLING, D-ELSE-ON-NEW-LINE) say only "ldh fix rewrites it" or "ldh fix joins them", and D-LABEL-SPELLING gives the edit only as what ldh fix does. An agent editing by hand learns nothing from that. Write `write && (ldh fix rewrites it)`, and so on.

**Part (2), `ldh fix`:** 07 already says what rulings ▸ Hundred-ninth round 4 ruled (its Revision 764 added `--all`). 08 does not: rule 5 still says suggestions are applied "with `--only CODE`", and 08 ▸ `ldh fix` says the same in two places. ▸ Part 2 gives the three edits. **crates/ldh-fix is a stub:** a 14-line `lib.rs` holding only lint attributes, and `ldh fix` exits 2 with `not_built`.

**Part (3), help examples:** 65 of 207 codes show a failing and a fixed program, not the 40 the leaf says (`ls crates/ldh-help/text/codes | wc -l`). 142 lack one. ▸ Part 3 ranks the twenty that most need one, led by D-UNKNOWN-NAME, D-TYPE-MISMATCH and D-MATCH-NOT-EXHAUSTIVE.

**Found on the way:** a proc with a result and no `return` passes `ldh check` (Question 6). Two cascades break 08 rule 3 (one diagnostic per cause). L-INEXACT-DEFAULT-FIELD duplicates W-INEXACT-LITERAL (▸ Found on the way).

## Questions for Ben

Each is a choice with a recommendation. The tables below already assume the recommendation, and say where a verdict turns on the answer.

1. **Fixing a name to the one nearest name: a fix or a suggestion?** Today D-UNKNOWN-FRAME applies "nearest: jump" by default, while D-UNKNOWN-NAME offers no edit for "nearest: score". A broken program has no value to change, but the edit is a guess at which name was meant.
   - (a) **Default fix when exactly one candidate of the right kind lies within one edit, or differs only in case; a suggestion when it is further away or one of several.** D-UNKNOWN-NAME, D-UNKNOWN-FRAME, D-UNKNOWN-TARGET, D-VOICE-UNKNOWN and D-RASTER-TARGET all follow the same rule.
   - (b) Every nearest-name edit is a suggestion. This demotes D-UNKNOWN-FRAME's fix.
   - (c) Leave each code as it is.
   - *Recommend (a):* a one-letter typo has one reading, and (a) gives the five codes one rule.
2. **May a fix delete code that does nothing?** 08 ▸ `ldh fix` says a fix never deletes code. Several proposed fixes delete a no-op: `wait 0`, `speed 2` on a fixed font (which draws at once anyway), an always-true `b != none` test, and a second identical setting line. W-UNREACHABLE's statements never run either.
   - (a) **A fix may delete code that cannot run or does nothing; nothing ever deletes code that runs, not even `--all`.**
   - (b) Such deletions are suggestions.
   - (c) No deletions at all.
   - *Recommend (a),* with 08 ▸ `ldh fix` saying so. The rows marked "(Q2)" turn on this.
3. **Renames that keep meaning but invent a name.** Renaming a shadowing local, a reserved word used as a name, or a contextual keyword, along with every use of it, changes no value. But the new name (`n2`) is the tool's choice, not the author's.
   - (a) A default fix, naming it `{name}2` (the first free name).
   - (b) **A suggestion.**
   - (c) No fix.
   - *Recommend (b):* names are the author's, and a silent `ldh fix` should not litter a program with `n2`. D-PALETTE-NAME is the exception: `Red` → `red` is fully determined, so it is a default fix.
4. **Edits that spend a budget but change no value** (D-SAVE-NEEDS-SRAM inserting `sram: 8192`, D-SRAM-SIZE rounding 8000 up to 8192, D-MAP-NEEDS-STORAGE adding `ram`, D-LEGEND-SPAWN-SINGLE declaring a pool).
   - (a) Default fixes.
   - (b) **Suggestions.**
   - *Recommend (b):* they change the cartridge or the memory map, which is the author's call. Re-check would catch an overflow either way.
5. **Accept the wording table?** The 33 rewordings (29 **reword** and 4 **wrong**) are proposals, each of which moves an 08 row and its catalog row together.
   - (a) **Accept them all, as one leaf per family.**
   - (b) Rule them row by row.
   - *Recommend (a),* with the four **wrong** rows first, since each misleads today.
6. **A proc with a result that reaches its end without `return` passes `ldh check`.** `proc f() -> u8 { }` exits 0. So does a `match` whose arms are values, used as the proc's last statement (seen, ▸ Found on the way). I found no rule or code for it in 03, 04, 08 or 12.
   - (a) **File a leaf for a new code, D-NO-RETURN `fixable`-never: "proc f returns u8 but can reach its end at :2 without return", remedy "end every path with return VALUE".**
   - (b) It is ruled somewhere I missed (say where).
   - *Recommend (a).*
7. **`--only` and `--all` together.** 07 now says suggestions apply only with `--all`. 08 rule 5's older text made `--only CODE` the opt-in for a code's suggestions.
   - (a) **`--only` only filters: `ldh fix --only D-X` applies D-X's fixes, and `ldh fix --only D-X --all` its suggestions too.**
   - (b) `--only CODE` also admits that code's suggestions.
   - *Recommend (a):* it is what Hundred-ninth round 4 rules ("only fixes that cannot change a value unless a flag is passed: the flag is `--all`"), and it keeps one switch for every edit that can change a value. The 08 edits in ▸ Part 2 assume (a).
8. **Retire L-INEXACT-DEFAULT-FIELD?** W-INEXACT-LITERAL already fires at a field default, with a fix (seen: `gravity: fx = 0.3` in an actor gives W-INEXACT-LITERAL, `fix: 0.3 → 0.30078125`). The lint is unbuilt.
   - (a) **Retire it** (the code is never reused, as 08 says).
   - (b) Keep it for some case the warning misses (name one).
   - *Recommend (a).*

## How this was measured

All commands were run from the worktree at main `43d21dd5` with `cargo build -q -p ldh` and `target/debug/ldh`.

- **Codes and fixability:** `grep -oE '^    [A-Za-z0-9]+ = "[DWL]-[A-Z0-9-]+", (Always|Sometimes|Never)' crates/ldh-diag/src/catalog.rs | awk '{print substr($3,2,1), $4}' | sort | uniq -c` gave D Always 14, D Sometimes 16, D Never 135, W Always 1, W Never 19, L Always 1, L Never 21.
- **Fixes attached today:** `grep -rn "with_suggestion\|\.with_fix(" crates/*/src`, outside ldh-diag, gave 40 sites. Exactly one of them is `with_suggestion`: crates/ldh-check/src/core_lang/elab/report.rs:236, D-TYPE-MISMATCH's rounding.
- **Emitted or catalog-only:** a code counts as emitted when `Code::<Variant>` appears in `crates/*/src` outside crates/ldh-diag/src, or its name appears as a string in an emitter. ldh-interp emits D-MAP-EDITS-OVERFLOW and D-VOICE-NOT-OWNED by string (crates/ldh-interp/src/edits.rs, sound.rs). That leaves 58 catalog-only codes.
- **Examples:** `ls crates/ldh-help/text/codes | wc -l` gives 65. Each page is listed in crates/ldh-help/src/code_page.rs ▸ `EXAMPLES` (65 names).
- **What the checker says:** about 85 small failing programs, each run as `target/debug/ldh check FILE.ldh`. Rows that say "seen" quote that output. The programs were scratch files and are not kept: each is the minimal program the row describes (for example, D-MIXED-TYPES: `var total: u16 = 0` and `proc score(points: u8) { total = total + points }`).

## Part 1: every code

The columns:

- **Code:** † marks a code nothing emits yet; its verdicts read the catalog row alone.
- **Today:** the catalog's `Fixability`.
- **Wording:** ok, reword or wrong.
- **Fix:** has, broken, add fix, add suggestion or none.
- **Proposal:** the new message or remedy text, or the edit the fix makes, or why there is none.

### 1. Waiting, effects and callables

| Code | Today | Wording | Fix | Proposal |
|---|---|---|---|---|
| D-TASK-NEVER-WAITS | Always | ok | has | Seen: `task → proc`, and `delete await` at each call. |
| D-TASK-WITHOUT-AWAIT | Sometimes | ok | has | Seen: `insert await`. |
| D-AWAIT-NOT-TASK | Always | ok | has | Seen: `delete await`. |
| D-PROC-WAITS | Never | reword | add fix | Seen: "proc hurt reaches wait at :1 via wait 3". Direct: `proc hurt waits at :1 (wait 3); a proc finishes within one tick`. Through a call: `proc hurt waits at :3 through its call of say`. Remedy: `declare it task, and call it with await: await hurt()`. Fix where every call is a statement or a whole right-hand side in a task or script: `proc` → `task`, and insert `await ` at each call. |
| D-FN-IMPURE | Sometimes | ok | has | Seen: `fn → proc`. |
| D-PROC-IN-EXPRESSION | Sometimes | ok | has | Seen: hoists `let r2 = r()`. |
| D-INOUT-IN-TASK | Never | ok | none | Choosing a value parameter or an actor is a redesign. |
| D-LOOP-WITHOUT-WAIT | Never | reword | add suggestion | Remedy names the place: `add yield at the end of the loop's body (:N), wait until …, or bound it with max N`. Suggestion: insert `yield` as the body's last statement. This changes timing: one pass a tick. |
| D-LOOP-UNBOUNDED | Never | wrong | add fix | Seen: the remedy is always `write while c max 8 { }`, also for `loop` (and `loop max` does not parse). Remedy: `bound it: while i < 9 max N { … }, N the most passes it may make` (the loop's own head), and for `loop`, `write while true max N { … }`. Fix only where the loop counts a local from a constant to a constant by a constant step and nothing else writes it: insert ` max K`, the count it already reaches, so the bound never binds. |
| D-LOOP-BOUND-NOT-CONSTANT † | Never | ok | none | The bound's value is the author's. |
| D-RACE-BRANCH-NEVER-WAITS † | Never | ok | none | Which statements move out is judgment. |
| D-RECURSION | Never | reword | none | Seen: "proc walk calls itself via walk". Direct: `proc walk calls itself at :2`. Keep "via X" for a cycle through another callable. |
| D-WAIT-ZERO | Never | ok | add fix | (Q2) `wait 0` waits nothing, so the fix deletes it and behavior is unchanged. `every 0` stays unfixed, since its meaning is unclear. |
| D-EVENT-CYCLE | Never | reword | none | "break the cycle" is not an edit. Remedy: `emit Hit somewhere a handler on Hit cannot reach, or set a field and emit it in the next tick`. |
| D-EMIT-MISMATCH | Never | reword | none | Remedy shows the declaration: `pass what event Scored declares, in its order: Scored(n: u8)`. |
| D-FINALLY-EFFECT | Never | ok | none | Moving a `goto` changes control. |
| D-DEFAULT-SPAWNS-OWN-KIND | Never | ok | none | |
| D-DEFAULT-NEEDS-TRAIL | Never | ok | none | |
| D-BREAK-OUTSIDE-LOOP | Never | ok | add suggestion | Where the `break` ends a match arm (C's `switch` habit), the suggestion deletes it. Elsewhere there is no edit. |
| D-CALLABLE-NOT-TOP-LEVEL | Never | ok | none | What it captures must become parameters. |
| D-LINK-TWICE † | Never | ok | none | |
| W-TASK-COPIES-ARG | Never | ok | none | |
| W-UNREACHABLE | Never | ok | add fix | (Q2) The statements never run, so deleting them changes nothing. Under (b) this is a suggestion. |
| W-KIND-NEVER-SPAWNED | Never | ok | none | |
| L-KILL-AFTER-AWAIT † | Never | ok | none | Restructure. |
| L-HANDLER-WAITS † | Never | ok | none | Restructure. |
| L-HIT-EDGE-WANTS-LEVEL † | Never | ok | none | The guard's field is new state. |
| L-EVERY-AWAIT-CADENCE † | Never | ok | add suggestion | `every 30 { await blink() }` → `loop { await blink(); wait 30 }` (the 38-tick period). |
| L-LINK-NOT-FIRST † | Never | ok | none | Handler order is meaning (08 ▸ `ldh fix`). |
| L-WAIT-IN-LOOP-NO-GUARD † | Never | ok | add suggestion | Add `OldMan` to the suspended set. |
| L-SPAWN-ORDER-DEPENDENCE † | Never | ok | none | |

### 2. Numbers and types

| Code | Today | Wording | Fix | Proposal |
|---|---|---|---|---|
| D-DIVIDE-BY-ZERO | Never | ok | none | Seen. |
| D-LITERAL-RANGE | Sometimes | reword | has | Seen: "144 does not fit fx (max 127.996) in v / use px, or a smaller value". Remedy: `declare v as px, or write a value up to 127.996`. Add a suggestion where the target is a declared var or field: change its declared type to the one that holds the literal. That changes the arithmetic at every other use. |
| D-RNG-SEED-ZERO | Never | ok | add suggestion | `seeded 0` → `seeded 1`. This changes the stream. |
| D-RNG-UNSEEDED | Always | ok | has | Seen: inserts ` seeded 1`. |
| D-NEGATE-UNSIGNED | Sometimes | ok | has | Seen. |
| D-NARROWING | Sometimes | ok | has | Seen. Also add a suggestion where no fix applies: `total` → `min(total, 255) as u8`, the remedy's clamp, which the interpreter and the ROM agree on. |
| D-TYPE-MISMATCH | Sometimes | reword | has | Seen: `bool` → integer is fixed (`alive as u8`), and `fx` → integer is suggested (`round(v) as u8`). The general remedy "convert it (as), or change the declaration" is vague. Wherever an `as` exists, print it: `write v as u8`. Where none exists, name the declaration: `declare hp as fx at :1`. The `for` over a kind cascade is under ▸ Found on the way. |
| D-NO-RESULT | Never | ok | add suggestion | Where `let x = g()` and `x` is never read: replace it with `g()`. |
| D-MIXED-TYPES | Never | ok | add fix | Seen: the remedy prints the edit (`total + (points as u16)`, `(hp as i16) - (d as i16)`). The fix applies it. It only widens, so every value is kept. Where the result type then fails, re-check refuses the fix. |
| D-COUNT-RANGE | Never | ok | add suggestion | Clamp to the nearest bound: `fade 0` → `fade 1`. |
| D-TYPE-AS-VALUE | Never | ok | none | Which member is meant is the author's choice. |
| D-TYPE-HOLDS-ITSELF | Never | ok | none | |
| D-TYPE-TOO-BIG | Never | ok | none | |
| D-INDEX-OF-EMPTY | Never | ok | none | |
| D-UNION-EQUALITY | Never | ok | add fix | Seen. Where the right side is a variant with no payload: `a == .idle` → `a is .idle`, and `a != .idle` → `!(a is .idle)`. The meaning is the same. |
| D-TEXT-EQUALITY | Never | ok | none | |
| D-CHECKER-GAP | Never | ok | none | |
| W-INEXACT-LITERAL | Always | ok | has | Seen. Writing the stored value changes nothing, so this is rightly a fix. |
| W-SHIFT-SIGNED-DIVIDE † | Never | ok | add suggestion | `dx >> 3` → `dx / 8`. This changes negative results. |
| W-INDEX-UNCHECKED † | Never | wrong | add suggestion | The template's `{array}' {len} entries` only reads right for a name ending in s ("level' 64 entries"). Write `the {len} entries of {array}`. Suggestion: `tiles[i]` → `tiles[i as tiles.Index]`, which the interpreter checks. |
| L-COUNTER-WRAP † | Never | ok | add suggestion | `hp -= 1` → `hp -\|= 1` (saturating, 08 rule 5's own example of a suggestion). |
| L-INEXACT-DEFAULT-FIELD † | Never | ok | none | Retire it (Question 8): W-INEXACT-LITERAL covers this case, with a fix. |
| L-DIVIDE-IN-LOOP † | Never | ok | none | |
| L-MAGIC-NUMBER † | Never | ok | none | Naming the constant is the author's. |

### 3. Calls, arguments and parameters

| Code | Today | Wording | Fix | Proposal |
|---|---|---|---|---|
| D-INOUT-UNMARKED | Sometimes | ok | has | Seen: `insert &`. |
| D-ARG-COUNT | Never | reword | none | Seen: "g takes 2 arguments; this call passes 3 / pass one argument per parameter…". Remedy names the signature: `g takes (a: u8, b: u8): drop the extra argument`, or, when too few are passed, `pass b: u8`. Which argument to drop is the author's choice. |
| D-ARG-ORDER | Never | ok | add fix | Seen. Label the positional argument with the parameter in its position: `g(a: 1, 2)` → `g(a: 1, b: 2)`. That parameter is the one it binds already. |
| D-ARG-TWICE | Never | ok | none | |
| D-PARAM-READONLY | Never | ok | add suggestion | Seen. Add `inout` to the parameter and `&` at each call. Callers then see the writes. |
| D-EXCLUSIVITY | Never | ok | none | |
| D-LABEL-SPELLING | Always | reword | has | Seen: "ldh fix rewrites it to hp: …". Remedy: `write hp: 1 (ldh fix rewrites it)`. |
| D-POOL-TYPE-PLACE | Never | ok | none | |

### 4. Constants, initialization, ROM data and tests

| Code | Today | Wording | Fix | Proposal |
|---|---|---|---|---|
| D-ARRAY-RULE-NOT-FILL | Never | ok | none | |
| D-LET-NOT-CONSTANT | Never | ok | add suggestion | Top-level `let SWAY` → `var SWAY`. It is now computed at power-on, and re-check refuses it where a constant is needed. |
| D-LET-FAULTS | Never | ok | none | |
| D-VAR-NOT-STARTED | Never | ok | add suggestion | Move `var later` above `var x`. Moving declarations changes the order they start in. |
| D-TABLE-NOT-CONSTANT | Never | ok | none | |
| D-LET-REASSIGNED | Always | reword | broken | Seen: no `fix:` line, although `ldh help` says "ldh fix applies it". Build the fix, `let` → `var` at the declaration, and make the row `Sometimes` (the unwrapped-name case has no fix, as 08's Revision 142 says). Remedy: `declare it with var at :2: var x: u8 = 1`. |
| D-TABLE-PAYLOAD-UNION | Never | ok | none | |
| D-ROM-WRITE | Never | ok | none | |
| D-TEST-ONLY | Never | ok | none | |
| D-KEYS-OPPOSING † | Never | ok | none | |
| L-VAR-NEVER-MUTATED † | Always | ok | has | Catalog-only (ldh-lint is a stub). `var` → `let` when built. |
| L-VAR-RESET-IN-SCENE † | Never | ok | add suggestion | Move the var to a field of scene Play (08 rule 5's own example). |

### 5. Optionals, patterns and actor references

| Code | Today | Wording | Fix | Proposal |
|---|---|---|---|---|
| D-MATCH-NOT-EXHAUSTIVE | Always | ok | has | Seen. In a value `match` the inserted `{ }` bodies are no value. Re-check should refuse that fix, once ldh fix runs re-checks. Today the result passes, through the gap in Question 6. |
| D-PATTERN-MISSING-PAYLOAD | Always | ok | has | Seen. |
| D-BARE-MEMBER | Always | ok | has | Seen. |
| D-OPTIONAL-UNCHECKED | Never | ok | add suggestion | Seen (the remedy lists four forms). For a `spawn` binding, append ` else { return }`. For a statement whose root is the name, use `b?.vx = 2`. Both skip work when the reference is none. |
| D-NEVER-NONE | Sometimes | ok | has | Seen: `b != none` gets no edit. (Q2) Also: `if b != none { body }` → `body`; any other `b != none` → `true` and `b == none` → `false`. The test is always the same, so nothing changes. |
| D-UNWRAP-NOT-LOCAL | Never | ok | add suggestion | `if let target {` → `if let t = target {`, with `t` at each read in the block. |
| D-ANNOTATION-NEEDED | Sometimes | ok | has | Seen: `insert : Dir`. |
| D-OPTIONAL-VALUE | Never | ok | none | A union or a sentinel is a redesign. |
| D-OPTIONAL-RESULT | Never | ok | none | `??` needs a default value only the author knows. |
| D-REF-ACROSS-WAIT | Never | ok | none | |
| D-SINGLE-KIND-UNGUARDED | Never | ok | add suggestion | Seen. Wrap the statement in `if Ball.alive { … }`, which skips it when Ball is absent. |
| D-NOT-SINGLE-KIND | Never | ok | add suggestion | For a read in a statement: `Paddle.pos` → `paddles.first?.pos`. |
| D-PROTOCOL-FIELD-MISSING | Never | ok | add suggestion | Insert `cell: Cell` in the actor, where the type has a zero value. |
| D-PROTOCOL-FIELD-READONLY | Never | ok | none | |
| D-LET-REFUTABLE | Never | ok | add suggestion | Seen. Append ` else { return }`. |
| D-ELSE-MUST-LEAVE | Never | ok | add suggestion | Insert `return` as the else block's last statement, in a body with no result. |
| D-VAR-IN-CONDITION | Sometimes | ok | has | Seen: `var → let`. |
| D-SCENE-NOT-CURRENT | Never | ok | none | |
| D-TARGETS-SHAPE | Never | ok | none | |
| D-STATEMENT-IN-ARM | Never | ok | add fix | `.x => return 1` → `.x => { return 1 }`. The arm still runs the same statement. |

### 6. Names and declarations

| Code | Today | Wording | Fix | Proposal |
|---|---|---|---|---|
| D-SHADOWS-FIELD | Never | reword | add suggestion | (Q3) Seen: "rename one". Remedy: `rename the local, such as cpu2`. Suggestion: rename the local and its uses. |
| D-SHADOWS-LOCAL | Never | reword | add suggestion | (Q3) Seen. Remedy: `rename the local, such as n2; a name means one thing in one body`. Suggestion as above. |
| D-SHADOWS-BUILTIN | Never | reword | add suggestion | (Q3) Seen: "rename it". Remedy: `rename it, such as ticks2`. |
| D-UNKNOWN-FRAME | Sometimes | ok | has | (Q1) |
| D-UNKNOWN-NAME | Sometimes | wrong | has | Seen: `u9` → "nearest: x", `null` → "nearest: Ball", `int`, `string` and `True` with no hint at all. Offer nearest names only of the kind the position takes (a type, a value, a field). Slip table: `null`, `nil` and `None` → `none`, and `True` and `False` → `true` and `false`, are fixes. `string` → `text` is a suggestion. For `int`: `LoadHigh has no int; integers are u8, i8, u16 and i16`. (Q1) One-typo nearest name. |
| D-AMBIGUOUS-NAME | Never | ok | none | Which module is meant is the author's choice. |
| D-RESERVED-NAME | Never | wrong | add fix | Seen: `say "hi"` in a scene or a proc gives "`say` is a reserved word / rename it". `say` is a wait form that parses only after `await` (crates/ldh-syntax/src/parser/stmts.rs ▸ `wait_expr`). For `say`, `menu` or `fade` at a statement's head: `say waits, so it is written with await: await say "hi"`, with a fix that inserts `await `. For a real name: (Q3) a rename suggestion. |
| D-KEYWORD-AS-NAME | Never | reword | add suggestion | (Q3) Remedy: `rename it, such as anim2`. |
| D-MEMBER-TWICE | Sometimes | ok | has | Seen in an enum: no edit, rightly. |
| D-SETTING-TWICE | Never | ok | add fix | (Q2) An identical second line is deleted. Two different `voices` lines: a suggestion merges them. |
| D-PART-NAME-TAKEN | Never | ok | none | |
| D-PALETTE-NAME † | Never | ok | add fix | `Red` → `red` at the declaration and each use. Lowercasing is fully determined. |
| D-ORDER † | Never | reword | add fix | The remedy cites `ldh fmt --check`, which does not move declarations. Remedy: `move field hp above the first handler: fields, then handlers, then the script`. Fix: move the field above the first handler. Handler order is untouched. |
| D-SCENE-SETTING-IN-ACTOR | Never | ok | none | Which scene is the author's. |
| D-MAP-OUTSIDE-SCENE | Never | ok | add suggestion | Where exactly one scene spawns the actor: `map` → `Level.map`. |
| D-BUILTIN-READONLY | Never | ok | none | |
| D-REGISTER-WRITE-ONLY | Never | ok | none | |
| L-SHADOWS-FRAME | Never | ok | none | Which name was meant is the author's. |
| L-UNUSED † | Never | ok | none | Deleting a field moves the save layout and the memory map. It stays a lint. |
| L-SHARED-CURSOR † | Never | ok | none | |
| L-LONG-FILE † | Never | ok | none | |

### 7. Spellings and syntax

| Code | Today | Wording | Fix | Proposal |
|---|---|---|---|---|
| D-CONST-SPELLING | Always | ok | has | Seen. |
| D-RECORD-SPELLING | Always | ok | has | Seen. |
| D-LOGIC-SPELLING | Always | reword | has | Seen: "ldh fix rewrites it". Remedy: `write && (ldh fix rewrites it)` (and `\|\|`, `!`). |
| D-RANGE-SPELLING | Sometimes | ok | has | Seen. |
| D-SAV-SPELLING | Always | reword | has | Remedy: `write sav (ldh fix rewrites it)`. |
| D-COND-SPELLING | Always | reword | has | Seen. Remedy: `write if c { a } else { b } (ldh fix rewrites it)`. |
| D-ELSE-ON-NEW-LINE | Always | reword | has | Seen. Remedy: `write } else { on one line (ldh fix joins them)`. |
| D-SYNTAX | Never | reword | add fix | Seen: the remedy cites "02-grammar", a design part. Remedy: name the `ldh help` topic for the construct being parsed (`ldh help scripts`, and so on). Slip fixes, each with its own message: `elif` → `else if`; `x++` and `x--` → `x += 1` and `x -= 1`; `if x = 1` → `==`; `let x == 1` → `=`; `===` and `!==` → `==` and `!=`; `func`, `def` and `function` → a suggestion of `proc`. |
| D-NESTING-TOO-DEEP | Never | ok | none | |

### 8. Templates, text and fonts

| Code | Today | Wording | Fix | Proposal |
|---|---|---|---|---|
| D-TEMPLATE-HOLE-NOT-ADDRESSABLE | Never | ok | add suggestion | Hoist `let d = atk * 2` and write `{d}`. A stored template then shows the value at that moment, not the live one. |
| D-HOLE-FORMAT | Sometimes | ok | has | |
| D-HOLE-ROW-UNNAMED | Never | ok | add suggestion | `{r}` → `{r as u8}`, which shows the number. |
| D-TEXT-OUTSIDE-MAP | Never | ok | none | |
| D-TEXT-TOO-LONG | Never | ok | none | |
| D-BLIT-OUTSIDE-MAP | Never | ok | add suggestion | Clamp the column to the last that fits (13 → 12). |
| D-FIXED-ROW-UNDECLARED | Never | ok | add suggestion | Append ` overlay 9` to the HUD declaration. |
| D-HUD-OVERLAY | Never | ok | none | |
| D-FONT-MISSING-GLYPH † | Never | ok | none | Needs art. |
| D-FONT-NOT-FIXED † | Never | ok | add suggestion | `fixed` → `variable`. |
| D-FONT-TOO-MANY-GLYPHS † | Never | ok | none | |
| D-VARIABLE-FONT-NO-WAIT | Never | ok | add fix | As D-PROC-WAITS: `proc` → `task`, and `await ` at each call, where every call is a statement in a task or script. |
| D-VARIABLE-FONT-FIXED-ONLY † | Never | ok | add suggestion | Where exactly one fixed font is declared, switch to it. |
| D-SPEED-FIXED-FONT † | Never | ok | add fix | (Q2) Delete `speed 2`: a fixed font draws at once anyway. |
| D-UNKNOWN-DECOMPOSED | Never | ok | none | No composed character exists. |
| W-TEXT-OVERFLOWS † | Never | ok | none | |
| W-FONT-COMPOSED-OVERLAP † | Never | ok | none | |
| L-TEXT-ON-BG-SCROLLING † | Never | ok | add suggestion | `on bg` → `on fixed`, where the scene declares the row. |
| L-WORD-WIDER-THAN-BOX † | Never | ok | none | |

### 9. Maps, tiles, raster and the screen

| Code | Today | Wording | Fix | Proposal |
|---|---|---|---|---|
| D-MAP-NEEDS-STORAGE † | Never | reword | add suggestion | (Q4) The remedy is a fragment, "map level … ram (80 bytes) or … edits 64". Write: `add ram to map level's options (80 bytes of RAM), or edits 64 to log up to 64 changes`. Suggestion: add `edits 64`. |
| D-DOUBLE-WINDOW-ROWS † | Never | ok | none | |
| D-BAND-NOT-TABLE † | Never | ok | none | A large transform. |
| D-MAP-EDITS-OVERFLOW | Never | reword | add suggestion | A run-time fragment, "map … edits 128". Write: `raise the capacity: map level1 … edits 128`. Suggestion: double the declared capacity. |
| D-PLATFORMER-CELL-SIZE † | Never | ok | none | The map's art is drawn at its cell size. |
| D-GRID-CELL-SIZE † | Never | ok | none | Same. |
| D-GRID-MAP-OPEN † | Never | ok | none | |
| D-TILE-AT-TILESETS | Never | ok | none | |
| D-RASTER-TARGET | Never | reword | add fix | (Q1) "name one of the targets listed" → `write scroll.x, scroll.y or show`. Fix where one target is one edit away. |
| D-RASTER-TARGET-TWICE | Never | ok | none | |
| D-ANIMTILES-TILESET | Never | ok | none | |
| D-ANIMTILES-FRAME-PLACED † | Never | ok | add suggestion | `water2` → `water` in the legend. The frame shown at the start may differ. |
| D-ANIMTILES-UNEQUAL-LISTS | Never | ok | add suggestion | Write out the common length, as the remedy shows. |
| D-ANIMTILES-BASE-TWICE † | Never | ok | none | |
| D-ANIMTILES-OVER-BUDGET † | Never | ok | none | |
| D-MAP-OPTION | Never | ok | none | Which option is the author's choice. |
| D-MAP-NO-TILESET | Never | ok | none | |
| D-LEGEND-NO-TILE | Never | ok | none | |
| D-LEGEND-SPAWN-SINGLE | Never | ok | add suggestion | (Q4) Declare `pool dots: Dot` sized to the cell count. |
| W-RAW-REGISTER † | Never | ok | none | |
| W-CAMERA-CLAMPED | Never | ok | none | |
| W-SCENE-INHERITS-SCREEN † | Never | ok | add suggestion | Insert `clear(bg)` as the scene's first statement. |
| L-HARDCODED-MAP † | Never | ok | add suggestion | `level1` → `map`. |

### 10. Budgets, cartridge and saving

| Code | Today | Wording | Fix | Proposal |
|---|---|---|---|---|
| D-CYCLE-KEEP-OVER | Never | ok | none | |
| D-CYCLE-ACTOR-TOO-BIG | Never | ok | none | |
| D-WRITES-EXCEED-BUDGET | Never | ok | add suggestion | Wrap the statement in `cut { }`. |
| D-WRAM-OVERFLOW † | Never | ok | none | |
| D-ROM-OVERFLOW | Never | ok | none | |
| D-ROM-32K-OVERFLOW | Never | reword | add suggestion | Remedy adds the way out: `shrink the largest, or delete rom: 32k to build for MBC5, which has banks`. Suggestion: delete `rom: 32k`. |
| D-SRAM-SIZE | Never | reword | add suggestion | (Q4) "write one of 8192, 32768, a byte count" reads as three choices. Write: `write sram: 8192 (8 KiB) or sram: 32768 (32 KiB)`. Suggestion: round up to the next size offered. |
| D-ROM-LAYOUT | Never | ok | none | |
| D-NO-SAVE-RAM | Never | ok | add suggestion | Delete `rom: 32k`. |
| D-SAVE-NEEDS-SRAM | Never | ok | add suggestion | (Q4) Insert `sram: 8192` in the game block, where 8 KiB holds the saved vars. |
| D-SAVED-REFERENCE | Never | ok | none | |
| D-SAVED-TAG-CLASH | Never | ok | none | |
| D-SAVE-SLOTS | Never | ok | none | |
| W-OAM-OVERSUBSCRIBED | Never | ok | add suggestion | Add `sprites cycle` to the scene. |
| W-CYCLE-KEEP-LINE | Never | ok | none | |
| W-SEAMLESS-LAG † | Never | ok | add suggestion | Delete `seamless`. |
| W-SEAMLESS-MAY-EXCEED † | Never | ok | none | `ldh measure` decides first. |
| W-SEAMLESS-STREAMS † | Never | ok | add suggestion | Append ` fade 4`. |
| W-TICK-OVERRAN | Never | ok | none | |
| L-SAVE-WITHOUT-HAS † | Never | ok | add suggestion | Wrap the statement in `if has_save(0) { … }`. |

### 11. Assets, sprites and sound

| Code | Today | Wording | Fix | Proposal |
|---|---|---|---|---|
| D-ASSET-MISSING † | Never | reword | none | Remedy: `add assets/sprites/hero.png, or name the file: sprite hero from "path"`. |
| D-ASSET-FRAME-COUNT † | Never | reword | add suggestion | "match the declaration to the sheet" → `declare 4 frames, or draw a fifth in hero.png`. Suggestion: set the declared count to the sheet's. |
| D-ASSET-SIZE | Never | ok | none | Needs art. |
| D-TONE-NOTE | Never | ok | none | |
| D-ASSET-PATH † | Never | ok | none | The file moves, not the source. |
| D-ANIM-NO-EVERY | Never | reword | add suggestion | The remedy is a fragment, "write the ticks each frame shows: run:". Write: `give it a rate: run: every 8 (…)`. Suggestion: insert `every 8`. |
| D-SPRITE-TARGET-TWICE | Never | ok | none | |
| D-VOICE-UNKNOWN | Never | ok | add fix | (Q1) Where one voice is one edit away. |
| D-VOICES-UNDECLARED | Never | ok | add suggestion | Add `voices pulse1, pulse2` to each scene that plays them. |
| D-VOICE-NOT-OWNED | Never | ok | add suggestion | Add `pulse2` to Title's voices. |
| W-PALETTE-COLORS-MERGE † | Never | ok | none | |
| W-PARTS-SHARED | Never | ok | none | |
| W-SONG-SETS-MIX † | Never | ok | none | |
| L-SFX-VOICE-OWNED | Never | ok | none | |

### 12. Targets, editions and asm

| Code | Today | Wording | Fix | Proposal |
|---|---|---|---|---|
| D-ASM-UNDECLARED-ACCESS † | Never | reword | add fix | "add it to writes" → `add wCamX to its writes: writes [wCamX]`. Fix: insert the symbol into the list, which declares what the body already does. |
| D-ASM-TARGET-TWICE | Never | ok | none | |
| D-ASM-NO-BODY-FOR-TARGET † | Never | ok | none | |
| D-TARGET-ONLY † | Never | ok | none | |
| D-UNKNOWN-TARGET | Never | ok | add fix | (Q1) `nez` → `nes`, where one target is one edit away. |
| D-UNKNOWN-EDITION | Never | ok | add suggestion | `edition: 2` → `edition: 1`, while 1 is the only edition built. |

## Found on the way

- **A callable with a result can reach its end without `return`** (Question 6). Seen: `proc f() -> u8 { }` exits 0 from `ldh check`, and so does `scene Main { let x = f() }` after it. A value `match` as the last statement, `.idle => 1` with `.walk => { }`, also passes.
- **Two cascades break 08 rule 3** (one diagnostic per cause).
  - `for w in Walker { kill w }` gives D-SINGLE-KIND-UNGUARDED ("Walker used in scene B…") and D-TYPE-MISMATCH ("expected an array, a pool or a range in for, found Walker"). Only the second is the cause.
  - `guard let b = Ball.first` gives D-UNKNOWN-NAME ("Ball.first is not declared") and also D-SINGLE-KIND-UNGUARDED ("Ball.first read in proc f…"), which reads the unknown member as a field read.
- **L-INEXACT-DEFAULT-FIELD duplicates W-INEXACT-LITERAL** (Question 8).
- **The leaf's numbers are stale:** 207 codes, not about 165, and 65 example pages, not 40.

> **Built 2026-11-20 (leaf `QQybPJ`; 08 Revisions 1215 and 1216):** D-NO-RETURN refuses the first item, the two cascades report only the elaborator's error (crates/ldh-check/src/single_kind.rs; tests/it/audit_cascades.rs), and L-INEXACT-DEFAULT-FIELD is out of the catalog.

## Part 2: the accept-all verb, `ldh fix`

**State:** crates/ldh-fix is a stub. Its `src/lib.rs` is 14 lines: a doc comment and the core-crate lint attributes, with no code. It depends on ldh-diag and ldh-lint (a stub too) and has no tests. `ldh fix .` prints `ldh: not_built: ldh fix is not built yet` and exits 2 (`target/debug/ldh fix .`). `Verb::Fix` is not in `Verb::is_built` (crates/ldh-help/src/verb.rs:100). Fixes and suggestions exist only as edits that `ldh check` prints and puts in `--json`.

**07 already says what the ruling says.** 07 ▸ Verbs, line 60: `fix [path] [--only CODE] [--all] [--dry-run] [--rev h]`, "apply machine-applicable fixes, and with `--all` the suggestions that can change a value too (08 rule 5); prints a one-line-per-edit report, and without `--all`, when suggestions were left, how many and that `--all` applies them (Revision 764 (2026-11-20, rulings ▸ Hundred-ninth round 4))". No edit is needed there.

**08 does not say it yet. These are the exact edits needed** (not made: they wait for this audit's ruling, as the leaf's note says). They assume Question 7 (a).

1. **08 ▸ Style guide rule 5**, the sentence `fixes that change behavior (saturating add, making a `var` a scene field) are *suggestions* an agent applies with `--only CODE`.` becomes: `fixes that change behavior (saturating add, making a `var` a scene field) are *suggestions*, which `ldh fix` applies only with `--all`; without it, when suggestions were left, it says how many and that `--all` applies them, and `--only CODE` narrows either set to one code.` It also needs a revision note citing rulings ▸ Hundred-ninth round 4 and leaf `i8n1rZ`.
2. **08 ▸ `ldh fix` ▸ Fixes**, `ldh fix` applies all (or `--only CODE`)` becomes `ldh fix` applies every fix (or `--only CODE`'s), and with `--all` every suggestion too`. The output sentence gains: `then, without --all, "N suggestions not applied; ldh fix --all applies them" when N > 0`.
3. **08 ▸ `ldh fix` ▸ What fix never does**, `change a numeric result without a `--only` opt-in, delete code, or reorder handlers` becomes `change a value without `--all`, delete code that runs, or reorder handlers`. "Delete code that runs" applies only if Question 2 is (a). Otherwise it keeps "delete code".

**Also needed when ldh fix is built** (not design edits): a `verb-fix.txt` help golden, the built-verb list in `primer.txt` and `error-not-built-verb.txt` (gotchas 2026-11-15), and 07 line 180's workflow, which already shows `ldh fix . ; ldh fmt .`.

**Does `--all` need a further split?** Hundred-ninth round 4 settles that suggestions need the flag. Nothing in this audit argues for a third tier: each proposed suggestion changes a value in a way the author can read off the printed edit. So no question beyond Question 7.

## Part 3: `ldh help <CODE>` examples

**65 codes have a page.** They are the files in crates/ldh-help/text/codes/, each listed in code_page.rs ▸ `EXAMPLES`.

**These 142 codes have none:**

D-TASK-WITHOUT-AWAIT, D-AWAIT-NOT-TASK, D-PROC-WAITS, D-FN-IMPURE, D-PROC-IN-EXPRESSION, D-INOUT-IN-TASK, D-INOUT-UNMARKED, D-LOOP-WITHOUT-WAIT, D-RACE-BRANCH-NEVER-WAITS, D-RECURSION, D-DIVIDE-BY-ZERO, D-RNG-SEED-ZERO, D-NEGATE-UNSIGNED, D-TYPE-MISMATCH, D-ARG-COUNT, D-VAR-NOT-STARTED, D-TABLE-NOT-CONSTANT, D-MATCH-NOT-EXHAUSTIVE, D-PATTERN-MISSING-PAYLOAD, D-BARE-MEMBER, D-UNWRAP-NOT-LOCAL, D-ANNOTATION-NEEDED, D-OPTIONAL-VALUE, D-SINGLE-KIND-UNGUARDED, D-NOT-SINGLE-KIND, D-PROTOCOL-FIELD-MISSING, D-POOL-TYPE-PLACE, D-CYCLE-KEEP-OVER, D-CONST-SPELLING, D-LET-REASSIGNED, D-PROTOCOL-FIELD-READONLY, D-TARGETS-SHAPE, D-PARAM-READONLY, D-EXCLUSIVITY, D-SHADOWS-FIELD, D-SHADOWS-LOCAL, D-UNKNOWN-NAME, D-AMBIGUOUS-NAME, D-WAIT-ZERO, D-EVENT-CYCLE, D-FINALLY-EFFECT, D-BREAK-OUTSIDE-LOOP, D-ROM-WRITE, D-WRITES-EXCEED-BUDGET, D-LABEL-SPELLING, D-MAP-NEEDS-STORAGE, D-DOUBLE-WINDOW-ROWS, D-LINK-TWICE, D-BAND-NOT-TABLE, D-WRAM-OVERFLOW, D-ROM-OVERFLOW, D-ROM-32K-OVERFLOW, D-ASM-UNDECLARED-ACCESS, D-ASSET-MISSING, D-ASSET-FRAME-COUNT, D-ASSET-SIZE, D-TONE-NOTE, D-ASSET-PATH, D-PALETTE-NAME, D-ORDER, D-LOGIC-SPELLING, D-RANGE-SPELLING, D-SAV-SPELLING, D-COND-SPELLING, D-ELSE-ON-NEW-LINE, D-MAP-EDITS-OVERFLOW, D-SCENE-SETTING-IN-ACTOR, D-RESERVED-NAME, D-ASM-TARGET-TWICE, D-SPRITE-TARGET-TWICE, D-CALLABLE-NOT-TOP-LEVEL, D-KEYWORD-AS-NAME, D-SYNTAX, D-NESTING-TOO-DEEP, D-MAP-OUTSIDE-SCENE, D-KEYS-OPPOSING, D-PLATFORMER-CELL-SIZE, D-GRID-CELL-SIZE, D-GRID-MAP-OPEN, D-RASTER-TARGET-TWICE, D-TEXT-TOO-LONG, D-BLIT-OUTSIDE-MAP, D-FIXED-ROW-UNDECLARED, D-HUD-OVERLAY, D-ASM-NO-BODY-FOR-TARGET, D-TARGET-ONLY, D-ANIMTILES-TILESET, D-ANIMTILES-FRAME-PLACED, D-ANIMTILES-UNEQUAL-LISTS, D-ANIMTILES-BASE-TWICE, D-ANIMTILES-OVER-BUDGET, D-LOOP-BOUND-NOT-CONSTANT, D-FONT-MISSING-GLYPH, D-FONT-NOT-FIXED, D-FONT-TOO-MANY-GLYPHS, D-VARIABLE-FONT-NO-WAIT, D-VARIABLE-FONT-FIXED-ONLY, D-SPEED-FIXED-FONT, D-UNKNOWN-DECOMPOSED, D-REGISTER-WRITE-ONLY, D-VOICE-NOT-OWNED, D-MAP-OPTION, D-LEGEND-NO-TILE, D-ANIM-NO-EVERY, D-CHECKER-GAP, W-INEXACT-LITERAL, W-SHIFT-SIGNED-DIVIDE, W-TEXT-OVERFLOWS, W-INDEX-UNCHECKED, W-OAM-OVERSUBSCRIBED, W-CYCLE-KEEP-LINE, W-RAW-REGISTER, W-UNREACHABLE, W-PALETTE-COLORS-MERGE, W-SCENE-INHERITS-SCREEN, W-SEAMLESS-LAG, W-SEAMLESS-MAY-EXCEED, W-SEAMLESS-STREAMS, W-SONG-SETS-MIX, W-TICK-OVERRAN, W-CAMERA-CLAMPED, W-FONT-COMPOSED-OVERLAP, L-VAR-NEVER-MUTATED, L-COUNTER-WRAP, L-KILL-AFTER-AWAIT, L-HANDLER-WAITS, L-HIT-EDGE-WANTS-LEVEL, L-EVERY-AWAIT-CADENCE, L-LINK-NOT-FIRST, L-VAR-RESET-IN-SCENE, L-WAIT-IN-LOOP-NO-GUARD, L-SPAWN-ORDER-DEPENDENCE, L-DIVIDE-IN-LOOP, L-SHARED-CURSOR, L-SAVE-WITHOUT-HAS, L-TEXT-ON-BG-SCROLLING, L-HARDCODED-MAP, L-INEXACT-DEFAULT-FIELD, L-LONG-FILE, L-UNUSED, L-MAGIC-NUMBER, L-WORD-WIDER-THAN-BOX.

**The twenty that most need one,** ranked by how often a beginner meets the code, and by how hard its remedy is to apply from the message alone. Each is emitted today.

| rank | code | why |
|---|---|---|
| 1 | D-UNKNOWN-NAME | The commonest error of all, and the missing-`use` case (a `use` reaches only its own file) surprises people. |
| 2 | D-TYPE-MISMATCH | The broadest row: a page showing an `as` edit and a declaration edit teaches both remedies. |
| 3 | D-MATCH-NOT-EXHAUSTIVE | Common. The page can show the inserted arms. |
| 4 | D-LOOP-WITHOUT-WAIT | Waiting within ticks is the language's most foreign idea. "add yield on that path" needs a picture. |
| 5 | D-PROC-WAITS | The proc/task split, from the other side of D-TASK-NEVER-WAITS's page. |
| 6 | D-TASK-WITHOUT-AWAIT | The same split. A common slip. |
| 7 | D-PROC-IN-EXPRESSION | The hoisting rule is unusual. The page shows the `let` the fix writes. |
| 8 | D-FN-IMPURE | fn vs proc. "make it a proc, or return the value" needs both shown. |
| 9 | D-LET-REASSIGNED | Very common. One line. |
| 10 | D-SINGLE-KIND-UNGUARDED | An actor-model rule with no analogue elsewhere. The `if Ball.alive` wrap needs showing. |
| 11 | D-NOT-SINGLE-KIND | A pool vs one actor. `paddles.first` is not guessable. |
| 12 | D-INOUT-UNMARKED | `&` at the call site is unfamiliar to Python and JS writers. |
| 13 | D-PARAM-READONLY | Needs both edits, `inout` and `&`, shown together. |
| 14 | D-ANNOTATION-NEEDED | `.down` with no expected type. The page shows where the type goes. |
| 15 | D-PATTERN-MISSING-PAYLOAD | `.heal(_)` syntax. |
| 16 | D-UNWRAP-NOT-LOCAL | Why a field cannot be unwrapped in place is not obvious. Show the rebinding. |
| 17 | D-ARG-COUNT | Common, and defaults make it subtle. |
| 18 | D-EXCLUSIVITY | Aliasing is abstract. "split the call" needs an example. |
| 19 | D-RECURSION | "use a loop with a bound, or a ring" is hard to apply cold. |
| 20 | D-WRITES-EXCEED-BUDGET | The first hardware budget most games hit. `cut { }` needs showing. |

Next in line: D-OPTIONAL-VALUE, D-SHADOWS-LOCAL, D-DIVIDE-BY-ZERO, D-BARE-MEMBER, D-AWAIT-NOT-TASK, D-INOUT-IN-TASK, W-INEXACT-LITERAL and D-RESERVED-NAME (once reworded). Each page must fit the help layer's line budget, about 13 code lines across both blocks (gotchas 2026-11-10).

## Proposed leaves (for what Ben accepts)

Not filed. These are this doc's proposals, in the order of the top ten.

1. **D-LET-REASSIGNED's fix, `let` → `var`** (crates/ldh-check elab place_base.rs; the catalog becomes `Sometimes`, and the 08 row moves with it). A regression test that the plain case carries the edit and the unwrapped case does not.
2. **A wait form without `await`** (`say`, `menu`, `fade`) gets its own message and an `await ` fix, in place of D-RESERVED-NAME (ldh-syntax). A design note in 08 picks the code: the D-TASK-WITHOUT-AWAIT family, or a new row.
3. **The default fixes that keep meaning:** D-MIXED-TYPES, D-UNION-EQUALITY, D-ARG-ORDER, D-STATEMENT-IN-ARM, D-PROC-WAITS, D-VARIABLE-FONT-NO-WAIT, D-ASM-UNDECLARED-ACCESS (when built), D-PALETTE-NAME (when built), D-ORDER (when built), and the counted-loop D-LOOP-UNBOUNDED. One leaf per family. effort "higher" for D-PROC-WAITS, which spans the effect checks.
4. **D-UNKNOWN-NAME's kind-aware nearest name and slip table,** and Question 1's rule across the five nearest-name codes.
5. **D-SYNTAX's slip table and its help-topic remedy.**
6. **The deletion fixes,** if Question 2 is (a): D-WAIT-ZERO, D-SPEED-FIXED-FONT, D-NEVER-NONE's whole-condition case, D-SETTING-TWICE's identical line, W-UNREACHABLE.
7. **The suggestions** (54 rows): one leaf per family, after ldh fix is built, since only `--all` applies them.
8. **The rewordings** (33 rows, Question 5): one leaf per family, catalog and 08 together, the four **wrong** rows first.
9. **08's three `ldh fix` edits** (Part 2).
10. **Build `ldh fix`** (crates/ldh-fix): apply, re-check, refuse an edit that adds an error, `--only`, `--all` with its hint, `--dry-run`, and `--rev`.
11. **The twenty help pages** (Part 3), in two leaves of ten, all in crates/ldh-help.
12. **The missing-return gap** (Question 6) and **the two cascades** (Found on the way), as checker leaves.
13. **Retire L-INEXACT-DEFAULT-FIELD** (Question 8).
