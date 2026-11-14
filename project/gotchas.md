# Gotchas

Project-specific traps that cost real time and that no general rule predicts. Read at session start; append when you hit one.

- **Fix at the source when you can.** A gotcha is a bug report on our tooling, not a permanent fact — if it can be fixed in code, file it in `job` and fix it instead of recording it here.
- **Delete anything that becomes obvious, gets fixed, or stops recurring.** Keep this list short; a long list is one nobody reads.
- **Feedback about `AGENTS.md` itself** — a rule that was wrong, misread, or cost time — goes here too, prefixed `rule:`. It is harvested when the shared rules are reviewed.

Format: one dated H2 headline, then one paragraph. If an entry needs more than that, it's a finding — write it as a dated doc under `project/` and link it from the paragraph.

---

## 2026-11-07 — Restoring a file after a mutation test can leave stale bytecode

Python's `__pycache__` checks source mtime (1 s resolution) and size. A mutation that keeps the size (`return n` → `return 0`) and is reverted within the same second leaves the mutant's `.pyc` valid, so the restored, correct code still "fails" its tests. Delete `scripts/__pycache__` after any mutation check, or run with `PYTHONDONTWRITEBYTECODE=1`.

## 2026-11-07 — A heredoc whose last line is a code fence loses that line

Writing a plan with `cat > file <<'EOF'` drops a closing triple-backtick when it is the heredoc's final line (seen twice), so `job import` reports "no importable tasks found". Write plan docs with the Write tool, or check the file's tail before importing.

## 2026-11-07 — `uv` needs `--no-cache` in the sandbox

`uv run` fails sandboxed with `failed to open file '~/.cache/uv/…': Operation not permitted`, because its cache lives under the home folder. `uv run --no-cache --with <pkg>` works sandboxed when the call's `allowed_domains` names `pypi.org` and `files.pythonhosted.org`, so scripts in `scripts/` that pin a dependency inline run that way. (`uv` went missing from the machine once, on 2026-11-07, and was reinstalled with `brew install uv`; if `command -v uv` is empty, install it the same way.)

## 2026-11-07 — rule: the auto-mode classifier refuses an unsandboxed re-run

`harness.md` ▸ The Bash sandbox says the fix for a sandbox denial "is always the same: re-run that one call with the sandbox disabled". In auto mode the classifier refused exactly that for `uv run` ("Safety Bypass Flag"). A tool's own flag that keeps its state in temp (`uv --no-cache`) was the way through; the harness doc's "never invent cache redirects" may be too strong where the tool offers such a flag.

## 2026-11-07 — rule: a worktree subagent in auto mode may have no git at all

The delegation template's sync preamble (`git merge --ff-only main`) assumes the agent can run git. Here it couldn't: plain `git` is denied by the sandbox (`~/.gitconfig`), the worktree-isolation check refuses `GIT_CONFIG_GLOBAL=…` and `HOME=…` prefixes ("injecting git configuration whose effect on where git writes can't be verified"), and the auto-mode classifier refuses the unsandboxed retry. The designer verified its base by reading `.git/refs` instead. Ben ruled on 2026-11-07 that subagents don't get git, since they don't need it: they never commit, their base is the commit made just before dispatch, and the integrator produces their diff when it squashes. The fix belongs upstream in agents-md (`modules/delegation.md`'s briefing-template sync preamble), not as a local override; until it lands, briefs here omit every git line. The same isolation check also refused a shell glob next to `uv`.

## 2026-11-07 — rule: harness worktrees branch from the remote default branch unless `worktree.baseRef` is `"head"`

`delegation.md` and `harness.md` say a harness-made worktree "branches from local HEAD at dispatch", so committing is enough. That is wrong for Claude Code's default: the `worktree.baseRef` setting defaults to `"fresh"`, the remote default branch (code.claude.com/docs/en/worktrees.md ▸ Choose the base branch; sub-agents.md ▸ `isolation`), falling back to local HEAD only when there is no remote or `origin/HEAD` can't be resolved. `"head"` gives local HEAD. On 2026-11-07 three agents dispatched after four unpushed commits started at `origin/main` (`176a87b`) and read pre-fix design text. Sessions that saw local HEAD were likely set to `"head"` or had no remote. Ben set `"worktree": { "baseRef": "head" }` in his user settings on 2026-11-07, so dispatches from his machine now start at local HEAD; on another machine, push first or set the same. The shared rule should name the setting.

## 2026-11-07 — gbcli quirks the spikes hit

gbcli session and project names allow only `[a-z0-9-]` (underscores are refused); `gbcli build --out` still writes object files under the project's `build/obj/` (now ignored as `spikes/*/build/`); SameBoy gives line 153 no start, so `run --raster` reports `ticks_into_line` as null there and a bound on that line rests on arithmetic; a ROM that ends in `halt` makes gbcli stop with `halt_forever` and refuse a `shot`, so test ROMs end in `jr @`. Under worktree isolation, a compound command that names a path under `/Users/ben/git/` is refused as "too complex"; run gbcli one call per command. The shared scratchpad's path (`…/-Users-ben-git-loadhigh/…`) trips the same check, reported as "names git", in any command with `;`, `&&`, a redirect plus a pipe, or `$?` (2026-11-09). gbcli finds its session store by walking up from the working directory to the nearest `.gbcli/`, so a workdir inside the shared scratchpad uses the scratchpad's store, where parallel agents' sessions live (and same-named sessions collide); `spikes/s3/s3.py` now makes `WORKDIR/.gbcli/` first. A gbcli project whose songs live in `assets/music` gets `build/music/` written under the project even with `--out` elsewhere (`spikes/s3/music/build/`, which `s3d.py` deletes).

## 2026-11-07 — gbcli `--keys` and `sessions rm` quirks (S1)

A `--keys` release that falls after a `--until` stop is dropped, so the button stays held into the next run, and a press at `@0` can be missed; script presses after tick 0 and re-send releases. `gbcli sessions rm` fails with no JSON when the directory has no `.gbcli/`; create it first. The linker can place code in `$0000–$00FF` without error, where a resume label reads as a null trail (S1's first figure was false for this); reserve that range with guard sections.

## 2026-11-07 — rule: "commit all uncommitted files together" sweeps in agents' half-written files

AGENTS.md ▸ Git says to commit every uncommitted file together, and delegation.md lets a lone agent write in the main checkout. With several agents writing new files in the main checkout at once, `git add -A project` in an unrelated commit (`87d90d6`) committed two recommendation docs and the S4(2) log mid-draft. While agents write in the main checkout, stage by path; the shared rule should say so.

## 2026-11-07 — gbcli masks opposing directions; `python3 -I` ignores PYTHONDONTWRITEBYTECODE; session-less batch needs `--dir`

gbcli never reports Up with Down or Right with Left: it masks Down under Up and Left under Right, in either press order, so a key script that presses both diverges from an interpreter that takes the script's set as given (S0's `s0-mash`). `python3 -I` ignores environment variables, `PYTHONDONTWRITEBYTECODE` included, so interp.py runs leave `__pycache__` in `spikes/`; delete it or pass `-B`. `gbcli batch` with no session still needs `--dir WORKDIR` pointing at a `.gbcli/` store when run from a source directory.

## 2026-11-08 — gbcli `sessions rm` needs `--with-checkpoints`; `EQU` exports miss the `.sym`

`gbcli sessions rm` refuses a session that has checkpoints unless given `--with-checkpoints`. Constants exported with `EXPORT` on an `EQU` do not appear in the `.sym`, so a layout or a static model cannot find them there (S5 read S7's labels instead); reserve such data with a labeled `ds` if a tool must read it. The worktree-isolation check also refuses a Bash `for` loop and heredocs containing `$` strings such as gbcli pokes; write a script file.

## 2026-11-08 — `python -I -m unittest <module>` cannot find `scripts/` tests

Under `-I` the current directory is not on `sys.path`, so `python -I -m unittest test_freeze_fixtures` (or a dotted path) fails to import even from inside `scripts/`. Run one class with `python -I -m unittest discover -s scripts -k WriteSyntax`, which puts `scripts/` on the path itself.

## 2026-11-09 — The Write tool can turn a `\u` escape into its character

Writing a Rust test with the literal `r#"\u2665"#` through the Write tool put the heart character itself in the file, so a test meant to hold a bad escape held a plain string and failed for the wrong reason (`crates/ldh-syntax/tests/it/lexer.rs`). The braced form `\u{2665}` survived. After writing escape-heavy text (LoadHigh strings, lexer tests), grep the file for the escape before trusting a red or green; fix it with `sed`.

## 2026-11-09 — Use gbcli's debug build, and an agent's open-question numbers collide

`gbcli` is not on `PATH` in agent shells; use `../gbcli/target/debug/gbcli`, and run `cargo build` in `../gbcli` first if it is missing (on 2026-11-13 `../gbcli` had no `target/`, so leaf 7qQnUn never ran its vectors on the ROM; on 2026-11-14 the stale release binary was gone and the debug build, protocol 8, was current). ldh-oracle's tests find it through `LDH_GBCLI` or that path. Separately, two agents appending to `design/11-open-questions.md` in parallel both took numbers 30–32, and the second one's numbers were cited in thirteen files by the time it merged. Give each parallel agent its own number range in the brief.

## 2026-11-09 — rule: a brief that names a design part must also name the guide that part calls binding

`design/07-toolchain-cli.md` opens by naming `agents-md/modules/cli-design.md` as its binding guide. The brief for the `ldh` executable pointed at 07 and gbcli's primer only, and the result differed from gbcli in twenty places (`project/2026-11-09-cli-conformance-audit.md`). delegation.md's "restate anything the agent cannot proceed without" did not predict this, because the agent could proceed. When a task builds a surface that has a house guide, the guide goes in the brief's reading list by path.

## 2026-11-09 — `job issue` has no issue-tree root here, and fixtures are named by design-doc line

`job issue` fails with "no issue-tree root in this database": found work is filed as an ordinary leaf under the tree it belongs to (`job add <parent> … --found-in <id>`), so a brief must not tell an agent to run `job issue`; have it leave the finding as a `job note` on its leaf. Separately, `fixtures/parse/design/*.L<line>.ldh` are named by the line of their block in the design part, so any edit above a block renames fixtures: after integrating design edits, re-run `python3 -B -I scripts/freeze_fixtures.py syntax` on main rather than trusting an agent's re-freeze from an older base (`scripts/test_freeze_fixtures.py` ▸ `DesignFixturesAreCurrent` fails the gate while they are stale). And the pre-commit hook prints about 400 lines: send a commit's output to a scratch file (`git commit … > file 2>&1; echo $?`), never to the conversation.

## 2026-11-09 — Parallel agents collide on revision numbers

Two agents editing one design part in parallel each took the next "Revision N" (03, 07, 08 all got two Revision 20s on 2026-11-09), and two agents adding a help code page each bumped `examples_check`'s page count to the same number; give each agent a revision number per part in the brief, or renumber at integration, and grep each part's `Revision N (` for duplicates after every squash (seen again 2026-11-13).

## 2026-11-09 — A ruling can be ruled and not yet in the design parts

A round of rulings can sit in the rulings log for a day before a leaf applies it to the design parts, and a design written from the parts in that gap duplicates it (the shmup kernel proposed three built-ins the Twenty-sixth round had already ruled). Before proposing a name or filing an open question, grep the rulings log and `job ls` for the gap's id (`G43`, `G51`), not only the design parts.

## 2026-11-10 — A clean `ldh check` proves parsing and names, not types; a new kernel's example checks only joined to its kernel

The racer's designer seeded six type errors (a `bool` set to 3 through a pool member, a missing `&`, a `px` stored in a `u16`, an array length mismatch, a third index on a two-level array, `* line` in a band) and `ldh check` passed all of them: `Unknown` absorbs what leaf `Y4AjbJ` has not built. So "the bodies check clean" in a design part means they parse and resolve. Also: `use std.<new module>` is D-UNKNOWN-NAME until ldh-std embeds it, so check an example concatenated with its kernel; `actor X: racer.Rival` (a qualified protocol) is a syntax error, write `use std.racer { Rival }`; and a local named `line` is D-SHADOWS-BUILTIN.

## 2026-11-10 — More `ldh check` blind spots, and reserved words that bite natural names

Found by the tracker's and roguelike's designers. `ldh check` is silent on every member of an unknown module after the one D-UNKNOWN-NAME, and `ldh check DIR` does not resolve a sibling file as a module by `use name`; so a std module's bodies are checked by stripping the `use` lines and the `module.` prefixes into one program. `none`, `cut`, `song`, `on` and `line` are reserved or built-in, which rules out the obvious names in a tracker (`05-kernel-sequencer.md` uses `idle`, `chop`, `piece`, `hushed`). A top-level `var a: u8[18]` needs no initializer, but a local array `var` does (and what the top-level one starts as is unstated, TG-2). Running `scripts/freeze_fixtures.py syntax` while an agent is mid-way through a design part freezes its half-written blocks: freeze after the agents report.

## 2026-11-10 — `start` and `back` are reserved; a woodcase mockup drifts from the script that first made it

`ldh check` refuses `start` and `back` as names (D-RESERVED-NAME), which rules out the obvious names in a sequencer (`05-kernel-sequencer.md` uses `begin` and `ago`). Separately, `project/mockups/music-app.umbra` was first generated by `spikes/s12/music_mockup.py screens` and then edited many times with `woodcase set`, so the script's screens are stale and re-running `woodcase replace` from them would undo those edits; a root replaced from JSON with no `x` also lands at 0,0 on top of another artboard. Edit the mockup with woodcase, and treat the script as the source of the creatures only.

## 2026-11-10 — The pre-commit gate can pass two minutes after a crate changes

A commit that followed a one-line change in `crates/ldh-diag` ran past the Bash tool's default 120 s and was moved to the background, where it finished and pushed on its own. Give a commit after any Rust change `timeout: 300000`, and do not start a second commit while one is still running. Separately, `job split` refuses a leaf with pending criteria: mark them `skipped` first and put them on the children.

## 2026-11-10 — A help page's line budget counts rendered lines; a length of 0 once meant "unknown"

A code page under `crates/ldh-help/text/codes/` is exactly one `ldh failing L:C` block and one `ldh fixed` block and no prose (`code_page.rs` ▸ `examples()` refuses anything else; the message and remedy come from the catalog), so a new case is shown only by adding lines to those two programs. `every_page_fits_its_layer_line_budget` counts the rendered page, 20 lines with seven of overhead: about 13 code lines across both blocks (agent help25, 2026-11-11; this entry said "about 17 lines" of file, which was wrong). Separately, when a commit adds a comparison over a type's field (array lengths, in `bbe2808`), grep for every place that field is built with a placeholder: `Ty::Array(_, 0)` stood for "unknown length" in three files, and the new check refused a table passed as an array until `25a2b2a` made the length optional. `Ty::Ring`'s length still uses `unwrap_or(0)`.

## 2026-11-10 — A help page prints its examples after all its prose

`crates/ldh-help` renders a topic or recipe as title, then every prose line, then every code block, then `Run:`/`Codes:`/`See also:`, wherever the block sits in the `.md` file; a block mid-page leaves a double blank line and a lead-in like "as below:" dangling. Put each page's block after the prose, just before `Codes:`. Recipe lines are tight: with no prose a recipe's code may be 20 lines (header, blanks, `Run:` and `See also:` take 5; `Words:` is not printed).

## 2026-11-10 — One more call in ldh-check's `Checker::call` overflows `tests/it/depth.rs`

Adding a single helper call (with an `Option::flatten`) to the body of `Checker::call` in `crates/ldh-check/src/expr.rs` made `right_nested_calls_and_sums_check` abort with a stack overflow in debug builds, even with the helper `#[inline(never)]`: `call` recurses once per nested call, so its own frame is the budget. Put per-call bookkeeping in a callee that already runs out of line (`std_callee` in `std_members.rs`, leaf `5vUXyz`), not in `call`, and run `cargo test -p ldh-check --test it depth::` after touching it. Debug builds do not inline, so `#[inline(never)]` changes nothing: what costs is any new temporary in the body of a function on the nested-call cycle (`call`, `expecting_inner`, `binary_level`). Leaf `pdoED6` overflowed `g(g(…))` 600 deep by passing one more argument, `&args`, from `call` to an existing callee, and fixed it by running the check from `stmt` instead; a match arm that only forwards to a helper (`Expr::Field(f) => self.helper(f, want)?`) fit.

## 2026-11-10 — The Rust parser's `nth` sees past a pending TERM, `at` and `eat` do not

In crates/ldh-syntax, `Parser::nth(0)` ignores TERMs while `kind()`, `at()` and `eat()` return None for a newline not yet eaten, so a recovery that skips tokens by `nth` to a `}` on the next line then calls `eat(RBrace)` eats nothing, and the arm's recovery closes the enclosing `match` at that `}` instead (leaf `yLYYMw`, `statement_in_arm_if`). Call `eat_term()` before eating a closer found by `nth`. Separately, an owner's field is written `hp: u8 = 1`; `var hp: u8` in an actor or scene body is a local of its script, so "an actor's field declared twice" means the first form.

## 2026-11-10 — `review_probes2`'s 256 nested calls run within a few KB of the test thread's stack

`deep_expression_beyond_the_guard_gives_no_false_error` (crates/ldh-check/tests/it/review_probes2.rs) overflowed after a struct update, `Output { event_types: …, ..Default::default() }`, was written in `ldh_check::check`'s own frame: that frame sits under the whole walk, and the debug build needed between 2,097,152 and 2,105,000 bytes (`RUST_MIN_STACK=2105000 cargo test -p ldh-check --test it review_probes2::deep_expression` passed, the default 2 MiB did not). Building the value in an out-of-line helper (`events::output_with_event_types`) fixed it. Not only `Checker::call`'s frame counts: anything live in `check`, `item` or `stmt` during the walk does. An overflow aborts the test binary without a `FAILED` line, so grep a run for `has overflowed`, not only `FAILED`. The margin is now bytes, not KB: one more `HashMap` field in `Symbols` (48 bytes; why so little costs so much is not measured) overflowed the same test on 2026-11-10 (leaf `Fu9zoe`), and widening an existing map's value instead fixed it; add no field to `Symbols` or `Output` without running it.

## 2026-11-10 — A new code page touches three files; a probe script the gate cannot see; a per-`let` scan fails the gate

A help code page under `crates/ldh-help/text/codes/` must also be listed in `crates/ldh-help/src/code_page.rs` ▸ `EXAMPLES`, and counted in `tests/it/examples_check.rs` (`tests/golden/codes.txt` lists catalog rows and changes only with the catalog, not with a page); new recipes likewise touch `src/recipe.rs`, `tests/it/routing.rs` and four goldens. Give one agent all of `crates/ldh-help` or name these files in both briefs. A Python probe file must be named `test_*.py` or the gate's `unittest discover -s scripts` never runs it (`rv12_probes.py` sat unseen for a session). And `tests/it/review_probes3.rs` times the checker on bodies of thousands of locals: a rule that scans a scope at every `let` (the first duplicate-local test, `a2f99e2`) passes an agent's quiet run and fails the gate under load, so index, never scan, in `bind` and `local`.

## 2026-11-10 — rule: `contextfill` inside a subagent can report the parent's fill

`harness.md` ▸ Your context fill says a subagent reads its own fill with `contextfill`. Three agents this session (twenty-second) saw the main session's figure, unchanged across many calls, and could not find their 40% line. Until the tool or the rule is fixed, give a brief a second stop rule in tool calls (about 250), and read each agent's real fill from its completion notice.

## 2026-11-11 — ldh-check resolves a written type in two places

`Checker::resolve_type` (check.rs) types a local's annotation and a cast; a parameter's, field's, payload's, return's and global's written type is resolved earlier by `Symbols::resolve_type` (symbols.rs) and never passes through the checker's. So a type built only in the first (`foes.Index`, leaf `LbZ4Us`) is typed in `let i: foes.Index` and `k as foes.Index` and Unknown in `proc f(i: foes.Index)`. Add a new written type in symbols.rs, or in both.

## 2026-11-11 — The effects pass types binders itself; a local's type is not in `expr_types`

`crates/ldh-check/src/effects/binders.rs` re-derives every `let`, `var`, `for` and `match` binder's type from the recorded expression types (the checker records no binder's type), with its own rules: a pair `for (i, f)` binds both Unknown there, whatever check.rs gives them. So typing a binder in check.rs (leaf `Migi0K`'s `foes.Index` and row) does not reach the effects pass; change binders.rs too.

## 2026-11-11 — `ldh_check::check` drops identical diagnostics, so a test cannot see one reported twice

`crates/ldh-check/src/lib.rs` sorts the diagnostics and calls `dedup()`, so a rule that reports the same diagnostic twice (say, a value typed twice) passes any test of its output. A test meant to catch double reporting passed with the guard it tested removed (leaf `MhSE3w`, `literal_locals.rs ▸ steps_keep`, now `steps_type`,'s truncate): only a diagnostic whose text differs between the two reports can show it. Prove such a guard by mutation, and expect it may be unobservable. The resolver's and desugarer's own diagnostics are visible undeduplicated in `core_lang::debug::elaborated(..).earlier`, so a double report there is testable (leaf `kHNYWZ`, rv60 S3: the resolver reported a compound assignment's place at the name and again at its read, which spans the whole place).

## 2026-11-11 — A `Pattern` has no words of its own

In ldh-syntax, a `let`/`for` pattern's name is in a `Path` child, so `pattern.0.words()` is empty and reads as "no binder": `for k in ms` looked like a destructuring pattern to the interpreter's old CST walk. Read a binder with `Pattern::shape()` (`PatternShape::Path { path, subs: None }`, `crates/ldh-syntax/src/ast/forms.rs`).

## 2026-11-11 — optional_flow.rs ▸ `visit` is on a deep recursion too

The stack entries above name `Checker::call`, `expr` and `check`; the D-OPTIONAL-UNCHECKED walk (crates/ldh-check/src/optional_flow.rs, `node` → `visit` → `children`, 640 nodes deep) is a fourth. Moving a few lines of silencing logic inline into `visit`'s match arms (leaf `TyuGsy`) overflowed `tests/it/depth.rs` (`right_nested_calls_and_sums_check`, `nested_union_comparisons_in_calls_check`); moving each arm's body into an `#[inline(never)]` helper fixed it. Keep `visit`'s arms to one helper call plus `children`.

## 2026-11-11 — ldh-interp's stack is budgeted by weights in `src/depth.rs`

A frame on `eval`, `binary`, the call path or `race_turn` that grows past its weight in `crates/ldh-interp/src/depth.rs` overflows `rv22::limits::the_deepest_*` or `rv25::stack::` (an abort with no `FAILED` line). The weights were measured in a debug build on one machine, not proved; re-measure as depth.rs says after changing any of those functions. `exec.rs ▸ run`/`step` and `stmts.rs ▸ stmt`/`other_stmt` are on every statement-level recursion (calls, `emit`, `finally`): keep each arm one helper call, since debug builds give every arm's temporaries their own stack slots (one `match` in `stmt` was 16 KB a level before leaf `eSKQC0` split it), and a new recursion path needs its own `deeper` charge. A constant's first read charges `CONST_WEIGHT` (leaf `52Pfen`); `rv28::stack::measure` (with `RV28_CASE` and `RV28_STACK`) bisects a case's smallest stack. (This said `eval.rs ▸ eval`, the bridge from a CST statement to its typed expression, was on every statement's path; leaf `YiU7Z2` deleted it with the CST walk.)

## 2026-11-11 — A reviewer's SUSPECTED items reach nobody unless the integrator files them

A fix brief that points at "the reviewer's note" for its suspected items gave the fixer nothing, since the reviewer's `job note` held only the confirmed findings: paste suspected items into the fix leaf. (The squash-merge half of this entry is now the 2026-11-14 entry on `.jobs`.)

## 2026-11-11 — ldh-interp's tests run only programs ldh-check accepts

`crates/ldh-interp/tests/it/support.rs` ▸ `run` asserts the checker gives no error before it runs a program, so a new refusal in ldh-check fails every interpreter probe that pinned the old defect with the refused program (leaf `1RMWGH`: nine rv22 probes, each a panic that looked like an interpreter bug). Since leaf `52Pfen` the interpreter runs only the typed AST, which a refused program does not have (`ldh_interp::REFUSED`), so such a probe keeps its refusal through `support.rs` ▸ `not_run` and loses its run. A program the checker accepts can still have no typed AST, when the elaborator meets one of its defects: the interpreter's suite shows those (`support.rs` ▸ `no_typed_ast`). A checker leaf should run `cargo test -p ldh-interp` too, not only ldh-check's suite.

## 2026-11-11 — A Rust mutation restored with `mv file.bak file` is not rebuilt

`sed -i '.bak' …` to plant a mutant, then `mv x.rs.bak x.rs` to restore it, gives the restored file the backup's mtime, older than the mutant's build, so cargo keeps the mutant binary and the next run fails against correct code (leaf `cLnmx7`: two tests "failed" after the restore). `touch` the restored files before testing again; the same holds for any restore that keeps an old mtime (`cp -p`, `git stash`-style tools).

## 2026-11-11 — Under worktree isolation a heredoc is refused with no `$` in it

The entry of 2026-11-08 names heredocs holding `$`; in leaf `mPaBV2` `cat >> file <<'EOF'` of plain Rust, and `python3 - <<'EOF'` scripts holding `{s}` and `&`, were refused as "too complex to verify", while other heredocs passed, with no pattern found. Write the script with the Write tool into the scratchpad and run `python3 /path/script.py ARGS` as a plain command; that never failed.

## 2026-11-11 — std/sound.ldh and 05-kernel-sequencer.md's module blocks are tied byte for byte

`crates/ldh-std/tests/it/design_blocks.rs` fails unless each std module's source equals its block in the design part, so a new checker refusal that touches std (leaf `Y9BjfP`: `0x11 << n`) means editing both, then re-freezing `fixtures/parse/design` on main (`python3 -B -I scripts/freeze_fixtures.py syntax`). A brief that says "do not edit design blocks" must except these. `fixtures/parse/s4/*.ldh` are exact copies of `spikes/s4/*.ldh` the same way.

## 2026-11-11 — A field read through a `Kind?` types Unknown; a test's `set` place was never typed

In ldh-check, `Checker::member_type` knows a `Kind`, a `Protocol`, a record and a vector, not an optional, so `b.hp` with `b: Ball?` records Unknown in `expr_types` even where the flow walk has narrowed `b` (narrowing is a later pass and never re-types). Code that needs that field's type goes through `optional_chain::present` first, as the chain typing does; optional_judge.rs looks it up in the symbols itself. So does a field of a field through a name `if let b` unwrapped (`b.mate.hp`: `b.mate` is Unknown, since `b` is still `Ball?` here), which optional_judge.rs ▸ optional_value types through `b` and judges only where `b` is unwrapped (`Access::via`; leaf `y2KD93`), and optional_escapes.rs ▸ unwrapped_field_passed for `hurt(b.mate)`. Separately, until leaf `5MZetN` a test's `set place = value` reached the checker as a `StmtKind::Test` read only through its parts, so its place had no resolution and no access through it was judged (`set walkers[0].pos = …` drew nothing); test_set.rs types it now. Under worktree isolation a Bash call ending in `; echo x=$?`, or one running `cmp` on several files after a `;`, was refused as "names git in a form too complex" (leaf `5MZetN`): run the gating command alone and read its output file in a second call.

## 2026-11-12 — A bigger `DebugCheck` variant overflows ldh-interp's stack

`DebugCheck` sits inside `Fault`, and every `R<Val>` on the interpreter's recursion is as large as `Fault`, so a variant that grows the enum grows every frame on the walk at once, with no change to `eval` or `binary`. Leaf `hQIjWV`'s first `DebugCheck::Overflow { op: &'static str, a: Value, b: Option<Value>, wrapped: Value }` (64 bytes of payload) aborted `rv27_probes::depth_a_chain_of_constants_through_fns` with a stack overflow; the same facts as an operator enum, one `Scalar` and three `i64`s fit. Keep a new variant's payload within `Narrowing`'s (a `Value` and a `Scalar`) or box it, and run `cargo test -p ldh-interp` (not only a filter) after adding one.


## 2026-11-12 — 08's code rows are byte-tied to the catalog; fixtures/programs are hand-written

`crates/ldh-diag/tests/it/catalog_matches_08.rs` holds 08's code column, example message and remedy to `crates/ldh-diag/src/catalog.rs` in both directions, so a design leaf cannot rename, remove or reword a code's row in prose alone (leaf `ERLZt9` had to leave D-MIXED-WIDTH's rename as a note until the checker leaf changed the catalog). Plan such a change with the catalog. Separately, `fixtures/programs/*.ldh` are hand-written, not frozen from a spike: their statement-for-statement twins are the Python ASTs in `spikes/s2/programs.py`, and a re-freeze re-runs only those, so edit both.


## 2026-11-12 — a fixed-point literal's type has no value in today's checker

In ldh-check `Ty::FixedLit` carries no value, so a fixed-point literal's range is read from its text (`literal_scan::literal`), as `write.rs ▸ check_value` does; a fold such as `100.0 + 100.0` is never judged. A fixed-point top-level `let` named alone is the exception: `const_values.rs` keeps its value in 256ths and `check_value` judges it by that (review rv44); `-B` or `(B)` is still text, so unjudged. (This entry also said ldh-interp could not tell a `Dir` from a `u8`; since leaf `52Pfen` the typed AST's `Conversion::DirUnit` says where a `Dir` is a unit `v2`.)

## 2026-11-12 — Worktree builds fill the disk

Each agent's worktree gets its own `target/` (1 to 5 GB after a full test build; stm64's reached 5.0 GB with the `core-typing` feature build beside the default one), and the main checkout's `target/debug` had grown to 19 GB (14 GB of stale `deps`, 4.6 GB `incremental`). With two agents building, the volume reached 162 MB free and review rv47 lost every probe run to ENOSPC, which reads as a cargo exit with no output. After integrating an agent, delete its worktree's `target/` with the worktree; check `df -h /Users/ben` before dispatching builders; `target/debug/incremental` is safe to delete (one slower rebuild).

## 2026-11-12 — ldh-ir's printer is on the elaborator probes' stack too

The expression probes (core_lang/elab/debug.rs) print the typed AST, and `Printer::write_expr` (crates/ldh-ir/src/ast/print/expr.rs) recurses once per nesting level, so its frame counts toward `core_elab_members::the_new_forms_nested_to_the_depth_limit_stay_within_the_stack` (250 nested `abs(…)`) as much as the elaborator's do. Leaf `Gq9lnJ`'s two new `write_expr` arms, each with a `format!` and an `Option` inline, overflowed it with no elaborator change on that path (it passed at `RUST_MIN_STACK=2200000`); one `#[inline(never)]` helper for both fixed it. Keep `write_expr`'s arms one helper call each. `Printer::call` is on the same path (every nested `abs(…)` is a call): leaf `hNndjM`'s one inline `format!` arm there for `bag.rand` overflowed the same test, fixed the same way.

## 2026-11-12 — Tests stand an unembedded std module in for an opaque one

Many ldh-check tests write `use std.<m>` and call made-up members (`grid.step(1)`, `use std.grid { place }`) to test what an unknown callee does to the facts or to typing. Embedding that module makes those members real or D-UNKNOWN-NAME, and about eight tests break for no fault of the change (leaf `1Kvtb8` met it embedding `std.grid`, and moved them to `std.topdown`). Before embedding a module, `grep -rn "std.<m>" crates/*/tests` and move the opaque-module tests to a module that stays in `ldh_std::UNEMBEDDED`.

## 2026-11-13 — An elaborator probe with no diagnostics can still print no typed AST

`probe(src).program` (core_lang/elab/debug_program.rs) is None whenever today's checker reports an error, even when the elaborator gives no diagnostic and no defect, so "no program" is not "refused". Leaf `qxjUwv` read a None program as an inference fault; the elaborator's own result is in `diags` and `defects`, and a debug `eprintln!` of `Elab::events` at the end of `infer_events` shows the payloads. Also: the elaborator runs no arm of a `match` whose scrutinee is Unknown, so an `emit` inside one is never captured by the event inference.

## 2026-11-13 — The elaborator sees no effect facts unless it is handed them

D-EXCLUSIVITY's half against a callee's own writes lives only in the effect pass (effects/by_value.rs), which reads today's checker's expression types, so the elaborator cannot judge it from the Core alone. Since leaf `0otgxb` `core_lang::elaborate` takes `&EffectFacts` and reads the effect pass's verdict by source range (`EffectFacts::lent_written`); a new elaborator rule that needs a callee's writes should do the same rather than re-derive them. Separately, a worktree agent's Bash call that redirects into the scratchpad and adds a second command is refused as one that "names git", because the scratchpad path contains `-Users-ben-git-loadhigh`: run the redirecting command alone.

## 2026-11-13 — An `animtiles` is `Def::Asset(AssetKind::Tiles)`

Symbols gives `tiles` and `animtiles` declarations one `Def`, so counting a program's tilesets by `Def::Asset(AssetKind::Tiles)` counts every `animtiles` too: leaf `s47p8g` read spikes/s4/scroller.ldh (one tileset, one `animtiles`) as a program of two tilesets and refused its bare `map` handle. `Symbols::tilesets` lists the `tiles` declarations alone, in declaration order.

## 2026-11-13 — The program probe takes the walk's error for the elaborator's when they are identical

`core_lang::debug::elaborated` (elab/debug_program.rs) reads the walk (check.rs) as clean when every error `ldh_check::check` gave is also one the elaborator gave, byte for byte, since `check` merges the elaborator's diagnostics into the walk's (owners.rs). A non-judge code both word the same (leaf `Qkj0AH`'s D-UNKNOWN-NAME for `record R { e: Foo }`) therefore makes `old_clean` true, and the elaborator's gaps there become defects.

## 2026-11-13 — The typed AST's lists are in name order, not declaration order

`ldh_ir::ast::Program`'s kinds, pools, globals and the rest are indexed by id, and the elaborator numbers ids by sorted name (core_lang/elab/decls.rs ▸ `Ids`), so `typed.kinds` puts `actor P` before an earlier `actor Q`. Leaf `YiU7Z2` built the interpreter's walk from that order and broke eight frozen traces and four freeze tests, all of which read like suspension bugs; `var` initializers ran in name order too. Read declaration order from each declaration's origin (`(origin.file, origin.span.start)`), as model.rs does (part 12 ▸ The typed AST 7).

## 2026-11-13 — The typed AST holds no `asm` item, and implied declarations sit at file 0, byte 0

An `asm proc` is in none of `ldh_ir::ast::Program`'s lists (symbols.rs gives it `Def::Proc`, but the elaborator's skeleton builds no `CallableDecl` for it), so a program that calls one is refused with D-CHECKER-GAP since part 12 Revision 65 (leaf `Ijxin6`, crates/ldh-interp/tests/it/rv66a.rs). The lists also carry declarations the language implies (the built-in records), whose origin is `FileId(0)`, span 0..0, `Link::Hidden(Implied)`: they sort first by `(file, start)` and read as "" through the source, so filter on `Link::Cst(_)` before treating an origin as something the program wrote. A std module's declarations have file ids past `program.files.len()`.

## 2026-11-13 — An actor's or scene's script has no `Block` node; a worktree agent that may not commit syncs by patch

The statements of an actor's or a scene's script are children of the item node itself, not of a `NodeKind::Block`, so a helper that finds "the block around" a statement by its innermost `Block` ancestor finds none there (leaf `y2KD93`: early_exit.rs ▸ guard_holds dropped the `guard let` remedy in every scene script until it took the statement's parent node instead). Separately, a worktree agent told neither to commit nor to stash, whose files `main` changed meanwhile, synced with `git diff > <scratch>/x.patch`, `git restore -- <paths>`, `git merge --ff-only main`, `git apply --3way <scratch>/x.patch` (one conflict, in `tests/it/main.rs`'s module list, resolved by hand), then `git restore --staged`, since `--3way` stages what it applies.

## 2026-11-13 — A bisect build sharing the main `target/` leaves stale artifacts there

Bisecting a slow test in a scratch worktree with `CARGO_TARGET_DIR=<main>/target` (to skip a cold build) built an older ldh-std into the shared directory, and the next gate run on main failed to compile (`no variant … Module::Shmup`) although main's source had it: the bisect's files were newer than main's, so cargo kept the old artifacts. `find crates -name '*.rs' -path '*/src/*' -exec touch {} +` (and the `.ldh` files) forced the rebuild. Bisect in a worktree with its own `target/`, or touch the sources after.


## 2026-11-13 — A qualified std call's callee node carries the member's resolution; typing a base only to pass on its Unknown can report it

In today's checker `shmup.nearest(…)` records `Resolution::Item(Def::Fn)` at the callee node itself, the `FieldExpr` or the call statement's `Place` (args.rs ▸ declared_call), and `Resolution::Item(Def::Module)` at the `shmup` NameRef (std_members.rs ▸ std_callee); an analysis that finds a callee only as a bare `NameRef` misses every qualified call (leaf `Rp6Uv9`, parts_shared.rs ▸ reads_only). Separately, in the elaborator, `synth`ing a method call's base just to forward its Unknown (`b.rand(0, 9)` after `let b = bag`) reports any base that is no value anew: `oam.drawn_within(…)` became D-TYPE-AS-VALUE for `oam` and failed `core_elab_corpus` (leaf `NAvAoc`); method_calls.rs ▸ no_ring_method reads only a local or a parameter.

## 2026-11-13 — optional_finally.rs ▸ `finally_block` is on the flow walk's recursion; the resolver's codes are not in `elaborated().diags`

A `finally` may hold a race with a `finally` of its own, so `finally_block` recurses through `node` once per level, and ldh-interp's `rv25::stack::deeply_nested_finally_bodies_do_not_overflow` (250 levels) runs the checker on it: one more helper frame between `finally_block` and `node` (leaf `a4KK5Z`'s first `finally_body`) overflowed it, a failure only `cargo test -p ldh-interp` shows. Keep `finally_block` to open, `node`, close, with the work out of line (`open_finally_body`, `close_finally_body`). Separately, a probe comparing `ldh_check::check`'s list with `core_lang::debug::elaborated(..).diags` can never match on a code the core pipeline's resolver reports (D-UNWRAP-NOT-LOCAL, D-UNKNOWN-NAME): those are in `.earlier` (review rv67a F11's probe asserted equality and had to be rewritten).

## 2026-11-13 — The side tables keep the flow walk's flow-insensitive view of a narrowed name

Since the cut-over the CST passes read `expr_types` and `resolutions` from the elaborator (`core_lang::tables`), which types a name an `if let` or `guard let` narrowed as its plain type; the flow walk (optional_flow.rs and its siblings) narrows names itself and judges a wait, a recheck (D-NEVER-NONE) and a field through the name from the optional. So the elaborator records the binding's optional at such a read, Unknown at a member through it, the optional at a `?.` link on it and at an unwrap clause (elab/mod.rs ▸ `Output::unnarrowed`, `record`); a new elaborator form that reads a narrowed name and has a CST counterpart must do the same, or the flow walk goes silent there (leaf `kVipam` lost about twenty flow tests before these). The elaborator runs twice per `check`: once with no effect facts for the tables, then with them for its verdict (part 12 Revision 61).

## 2026-11-13 — The plat traces' `at`, `wrote` and `anim` carry the S2 prototype's and S7's encodings

`fixtures/traces/plat-*` name statements `@L<n>` (a line of `spikes/s4/platformer.ldh` as it stood at the freeze) and `@K<n>` (a line of `project/design/05-runtime-kernels.md` then), not lines of `fixtures/programs/plat.ldh` or `crates/ldh-std/std/platformer.ldh`, so no interpreter of those sources gives `at` or `wrote` byte for byte; 06 ▸ Trace format compares neither. Pong's and the order cases' `at` are statement kinds (stmts.rs ▸ `stmt_label`). An actor's `anim` field is traced as S7's encoding, the animation's first frame + 1 (`plat_program.py`: `hero.run` is 2), and the traced map cells are the layout's list (`layout.json` ▸ `maps.level.r…c…`), not something the program declares (leaf `qNbiK8`). Since leaf `JOXGM2` crates/ldh-interp/tests/it/plat_lines.rs maps each tag to the statement it stands for and compares the rest byte for byte, with the traced cells from the case's layout; an actor's `frame` while it animates differs by the ruled animation counter (question 436), and S2 tags both assignments in the walker's turn `@L124`.

## 2026-11-13 — The flow walk reads a chain through a narrowed name only through marked links

Since leaf `nGXwvM`, unwrapped_chain.rs ▸ unwrapped_chain (the flow walk's, through optional_judge.rs) descends from a field read to its root only through the links the elaborator marked as read through a narrowed name (`Output::narrowed_links`, written by side_tables.rs ▸ member_through beside the link's Unknown entry); any other Unknown link stops it, since it is poison (a chain past the depth limit was walked to its root at every link, quadratic). A new elaborator form that reads a member through a narrowed name must mark it there too, or the flow walk stops short and D-OPTIONAL-UNCHECKED goes silent past it. The walk's own typing (optional_escapes.rs) still descends through every untyped link (`Links::Untyped`).

## 2026-11-13 — A test's "clean" may filter D-CHECKER-GAP; the probe's `program` is None when the tree holds an Error

Since part 12 Revision 65 every program has a typed AST (`Checked::typed`, with a `verdict`; `Checked::runnable()` is the old `Option`), and an elaborator defect nothing else refuses is D-CHECKER-GAP. Leaf `48599m` made the diagnostic helpers of about twenty-five ldh-check test files drop D-CHECKER-GAP (`grep -rln CheckerGap crates/ldh-check/tests`), since their programs use a form the elaborator cannot type yet (an unembedded std module, question 432's list) and they ask about other codes: such a test's "clean" means clean but for checker gaps, and a gap fixed there shows in no failure. Since leaf `ehuf65` fifteen files keep the filter, each with a comment naming the test and the form that needs it (an unembedded std module, or a form no design part gives a meaning, which question 432 lists); the rest dropped it. `core_lang::debug::elaborated(..).program` is printed only when the elaborator's tree holds no Error and lost no part, and its `old_clean` leaves D-CHECKER-GAP out, as it leaves the elaborator's own diagnostics out.

## 2026-11-14 — `git merge --squash` refuses while the job log is modified; leave `.jobs` out of the snapshot

`job add`, `note`, `claim` and `done` write the tracked `.jobs/log/*.jsonl`, and running agents write it continually, so it is almost never clean on main. A squash of an agent's branch that also touches the log then fails ("Merge with strategy ort failed", or "Your local changes … would be overwritten"), and a `git commit` chained after it commits only the log under the merge's message. Integrate as delegation.md step 7 says, with one addition: snapshot the worktree without the log, `git -C <worktree> add -A -- . ':!.jobs'`, then `write-tree`, `commit-tree <tree> -p HEAD -m wip`, and `git merge --squash <commit>` on main; brief agents to pass the shared `--db` so their job writes land in the live log, and not to commit (step 5). Don't work around it with `git stash` and `git checkout HEAD -- .jobs` (it discards the events agents write meanwhile: a fixer's two claims, 2026-11-14) or with `git apply -3` (delegation.md forbids it: a partial apply leaves a half-applied tree). Check `git diff --cached --stat` names the agent's files, and remove the worktree and its branch only after the commit's exit status is 0. A branch deleted too early is recoverable: `git fsck --no-reflogs --lost-found` lists its dangling head.

rule: delegation.md's integration steps don't say the tracked job log is written by running agents, so the squash collides with it; it cost three slips on 2026-11-14 (a log-only commit under a merge's message, lost claim events, a worktree removed before its merge committed). The snapshot step could leave `.jobs` out.

## 2026-11-14 — The walk-diff instrument does not revert after `cargo fmt`; its run must not stop at the first failing binary

scripts/patches/walk_diff_instrument.patch is unformatted, so a `cargo fmt --all` while it is applied rewrites it in crates/ldh-check/src/lib.rs and `git apply -R` then fails (leaf `n3OK3g`): restore lib.rs from HEAD instead, after checking `git diff` shows only the instrument's additions. Run the suite under it with `--no-fail-fast`: its env and fs reads fail ldh's core-crates test, and without the flag cargo stops there, before ldh-check's suite, leaving an empty log. Under worktree isolation a command that names the scratchpad path (it holds `-Users-ben-git-loadhigh`) beside a second command is refused as naming git; a script in the scratchpad that does the `cd`, the run and the summary is not. With every code in `LDH_KEEP`, D-CHECKER-GAP shows about 60 MISSING: its `with` side runs `core_typing`, which adds the gap, and its `without` side does not, so ignore that code (leaf `n3OK3g`, walk-mover-3). The isolation check also refused a `cd` followed by a heredoc and a second command, all inside the worktree ("too complex to verify"): write the script with the Write tool and run it alone.

## 2026-11-14 — The elaborator reaches a used std module's bodies with the module as file 0

A hook inside the elaborator that keys what it sees by an origin's file id (leaf `qX7i8t`'s `core_lang::debug::literal_locals`) also records a used std module's locals, under file 0 with the module's spans, so a filter on `file == 0` credits `var hit = false` in std.racer to the program that `use`s it, at whatever line that offset lands on. Key by the parse's `file_name()` (`Elab::files`) instead.

## 2026-11-14 — Under worktree isolation the gate script and scratchpad redirects can be refused as git commands

A worktree-isolated agent's harness refused `scripts/hooks/pre-commit` (also with `sh`). It also refused some commands that send output to a scratchpad path, since the path holds `-Users-ben-git-loadhigh`. Each was turned away with "names git in a form too complex to verify". Run the hook's steps by hand (`agents check`, `cargo fmt --all --check`, the clippy line, `cargo test --quiet --workspace`, and the three Python suites), and send long output to `target/`, which is gitignored.

## 2026-11-14 — The size of the elaborator's `Want` is its stack budget

A `Want` (core_lang/elab/want.rs) lives in every frame of `Elab::check`'s recursion, so a field added to `Site` grows every level: leaf `MKs7o6` turned `EmitSite::line: u32` into `at: String`, and with two hooks literal_fix.rs had added to `check`, `rv31_probes::rv31_long_chains_and_defaults_check_at_the_parsers_limit` needed just over the test thread's 2 MiB (it passed at `RUST_MIN_STACK=2200000`). Neither branch overflowed alone; the combined tree did. `Site::emit` is now boxed. Keep `Site` and `Want` small (box rare payloads), keep `check`'s body to calls, and run `cargo test -p ldh-check --test it rv31_probes:: depth::` after touching either.

## 2026-11-14 — A lookup from a Core origin to its CST node must not descend from the root

`moved_checks.rs ▸ cst_node` found a moved check's CST node by descending from the file's root, scanning each level's children for the one holding the span: every item at the top, every statement of a body below. Leaf `n3OK3g`'s moved checks look one up per form, so the checker went quadratic in items and statements; nothing in the warm suite noticed, and the pre-release linearity probes failed at the session's end (review_probes3's many pure and impure fns 10x for 2x, rv21's stepped locals, rv69's alias chain; ldh-check's pre-release run took 491 s, 101 s the session before). It now reads a per-file index of every node by (start, end, kind), built in one walk on first use (`Elab::cst_index`). Any new lookup from an origin to the CST goes through it. Since the gate no longer runs the linearity probes, run `scripts/pre-release.sh` before handing off a leaf that adds a per-form lookup or scan, not only at the session's end.

## 2026-11-14 — An elaborator diagnostic of a code no judge owns vanishes beside any error of the walk

`owners.rs ▸ merge` keeps the elaborator's diagnostics of the judges' codes (D-TYPE-MISMATCH, D-NARROWING, …) and of `elaborator_only` codes always, but every other one (D-ARG-COUNT, D-NEVER-NONE, D-ANNOTATION-NEEDED, …) only where the walk reported no error at all, so a new elaborator report of such a code passes its own test and disappears beside an unrelated walk error (leaf `m8SnsW`: `if let b = B`'s D-NEVER-NONE vanished beside D-SINGLE-KIND-UNGUARDED). A refusal no check of the walk gives goes through `Elab::report_moved` (moved_checks.rs), which keeps it whatever else is reported; test it beside another error.

## 2026-11-14 — The checker's final dedup removes only adjacent twins

`finish` (crates/ldh-check/src/lib.rs) sorts the diagnostics by (file, start), a stable sort, and then `dedup()`s, so two identical diagnostics with a third at the same start between them both survive (the 2026-11-11 entry's "drops identical diagnostics" holds only when nothing else starts there). Leaf `n3OK3g` hit it moving L-SHADOWS-FRAME into the Core resolver: a resolver diagnostic kept beside other errors (`Resolved::kept`) is also in `earlier`, and with its code in owners.rs ▸ elaborator_only the merge added it twice; at `walk + top + ticks` the D-MIXED-TYPES at `walk`'s start sat between the copies. owners.rs ▸ merge now drops from `earlier` what `kept` holds, as it already did from the elaborator's list. A test of "reported once" needs another diagnostic at the same start to see a double report.

## 2026-11-14 — The walk-diff instrument cannot see a moved check once the walk's copy is deleted

scripts/patches/walk_diff_instrument.patch compares the checker's diagnostics with the walk's and without them, and every post-pass sits on both sides, so a code whose walk copy is deleted shows nothing missing whatever the move did (leaf `n3OK3g` moved D-SINGLE-KIND-UNGUARDED and D-EXCLUSIVITY into CST post-passes and saw 0 at once). Measure a code before deleting its walk copy, with the new pass in place, and trust the tests after. Separately, the walk's item label inside a handler is `actor Hero, handler every frame`, not `actor Hero`: tile_handles.rs ▸ label gives it from a position.

## 2026-11-14 — An `ldh test` of std.sound cannot call it directly

The interpreter stops at a scene with a `voices` setting ("does not run a scene setting (part 2) yet"), and without one the checker refuses any direct `sound.*` call in the program (D-VOICES-UNDECLARED). Calls made inside `std.sequencer` do not count, so a test reaches the sound image through the sequencer's procs and reads or `set`s `sound.image` and `sound.pending` directly (`crates/ldh-std/tests/sequencer_sound.ldh`, leaf `ynf9wH`). A test driving `sequencer.step` itself publishes no frame, so every mark stays readable. Separately, `ticks` is a built-in name, refused as a parameter (D-SHADOWS-BUILTIN).

## 2026-11-14 — single_kind.rs's `visit` frame is on the deepest-blocks stack budget; the walk-diff patch went stale

single_kind.rs ▸ `visit` recurses once per nesting level and counts toward no depth limit, so its frame is part of the stack `effects_fixes::the_effect_rules_survive_the_deepest_accepted_blocks` measures (its `small_stack`): two inline `for` loops added to its spawn arms overflowed it (leaf `n3OK3g`, review rv86a F1); the loops went out of line (`Pass::spawn`). Keep `visit`'s arms to calls. The failure shows in the full suite only as `thread '<unknown>' has overflowed its stack` with no test named: list the tests (`-- --list`) and compare with those that finished. Separately, scripts/patches/walk_diff_instrument.patch stopped applying after call_facts.rs changed lib.rs; it is refreshed, and now takes `LDH_FORCE=<codes>` (the elaborator's diagnostics forced kept, as `elaborator_only` would keep them) apart from `LDH_KEEP=<codes>` (those compared), so a run with every code in `LDH_KEEP` and the walk's codes in `LDH_FORCE` shows what deleting the walk would change.
