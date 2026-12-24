# Gotchas

Project-specific traps that cost real time and that no general rule predicts. Read at session start; append when you hit one.

- **Fix at the source when you can.** A gotcha is a bug report on our tooling, not a permanent fact — if it can be fixed in code, file it in `job` and fix it instead of recording it here.
- **Delete anything that becomes obvious, gets fixed, or stops recurring.** Keep this list short; a long list is one nobody reads.
- **Feedback about `AGENTS.md` itself** — a rule that was wrong, misread, or cost time — goes here too, prefixed `rule:`. It is harvested when the shared rules are reviewed.

Format: one dated H2 headline, then one paragraph. If an entry needs more than that, it's a finding — write it as a dated doc under `project/` and link it from the paragraph.

---

## 2026-11-07 — rule: a restored mutation can keep running stale

Python's `__pycache__` checks source mtime (1 s) and size, so a size-preserving mutant reverted within the same second leaves its `.pyc` valid, and `python3 -I` ignores `PYTHONDONTWRITEBYTECODE`: pass `-B`. A Rust mutant restored with `mv x.rs.bak x.rs` or `cp -p` has an mtime older than the mutant's build, so cargo keeps the mutant binary; `touch` restored files before testing again.

## 2026-11-07 — rule: a heredoc whose last line is a code fence loses that line

`cat > file <<'EOF'` drops a closing triple-backtick that is the heredoc's final line, so `job import` reports "no importable tasks found". Write plan docs with the Write tool.

## 2026-11-07 — `uv` needs `--no-cache` in the sandbox

`uv run` fails sandboxed because its cache is under the home folder. `uv run --no-cache --with <pkg>` works when the call's `allowed_domains` names `pypi.org` and `files.pythonhosted.org`. If `command -v uv` is empty, `brew install uv`.

## 2026-11-07 — rule: the auto-mode classifier refuses an unsandboxed re-run

`harness.md` says a sandbox denial's fix is to re-run with the sandbox disabled; in auto mode the classifier refused exactly that for `uv run` ("Safety Bypass Flag"). A tool's own temp-state flag (`uv --no-cache`) was the way through, so "never invent cache redirects" may be too strong where the tool offers one.

## 2026-11-07 — rule: harness worktrees branch from the remote default branch unless `worktree.baseRef` is `"head"`

`delegation.md` and `harness.md` say a harness-made worktree branches from local HEAD. Claude Code's default `worktree.baseRef` is `"fresh"` (the remote default branch), so on 2026-11-07 three agents dispatched after four unpushed commits read pre-fix text. Ben set `"worktree": { "baseRef": "head" }` in his user settings; on another machine, push first or set the same. The shared rule should name the setting.

## 2026-11-07 — gbcli build and naming quirks

gbcli session and project names allow only `[a-z0-9-]`; `gbcli build --out` still writes objects under the project's `build/obj/` (and `build/music/` for songs in `assets/music`); SameBoy gives line 153 no start, so `run --raster` reports `ticks_into_line` null there; a ROM ending in `halt` stops with `halt_forever` and refuses a `shot`, so test ROMs end in `jr @`. gbcli finds its session store by walking up to the nearest `.gbcli/`, so a workdir inside the shared scratchpad uses the store where parallel agents' sessions live (same-named sessions collide).

## 2026-11-07 — gbcli input, session and symbol quirks

A `--keys` release after a `--until` stop is dropped, so the button stays held, and a press at `@0` can be missed: script presses after tick 0 and re-send releases. gbcli never reports Up with Down or Right with Left, so a key script pressing both diverges from an interpreter that takes the set as given. `gbcli sessions rm` fails with no JSON when the directory has no `.gbcli/`, and refuses a session with checkpoints without `--with-checkpoints`; session-less `gbcli batch` needs `--dir WORKDIR`. The linker can place code in `$0000–$00FF` without error, where a resume label reads as a null trail: reserve it with guard sections. Constants `EXPORT`ed on an `EQU` are missing from the `.sym`; reserve data a tool must read with a labeled `ds`.

## 2026-11-07 — rule: "commit all uncommitted files together" sweeps in agents' half-written files

With several agents writing new files in the main checkout, `git add -A project` in an unrelated commit (`87d90d6`) committed two docs mid-draft. While agents write in the main checkout, stage by path; the shared rule should say so.

## 2026-11-07 — Under worktree isolation many plain commands are refused as "too complex" or as naming git

A command naming a path under `/Users/ben/git/` (or the scratchpad, whose path holds `-Users-ben-git-loadhigh`) is refused ("names git in a form too complex to verify") when it also has `;`, `&&`, a redirect plus a pipe, `$?`, or a second command after a redirect; a Bash `for` loop, some heredocs, and `scripts/hooks/pre-commit` itself were refused too. Run gbcli and each gating command as one plain call and read its output file in a second; write scripts with the Write tool and run `python3 /path/script.py ARGS`; send long output to `target/`; run the hook's steps by hand (`agents check`, `cargo fmt --all --check`, the clippy line, `cargo test --quiet --workspace`, the three Python suites). For an `LDH_GBCLI=/Users/ben/git/gbcli/…` sequence, put it in a scratch script and run `zsh <script>`.

## 2026-11-08 — rule: `python -I -m unittest <module>` cannot find `scripts/` tests

Under `-I` the current directory is not on `sys.path`. Run one class with `python -I -m unittest discover -s scripts -k WriteSyntax`. A probe file must be named `test_*.py` or the gate's `discover` never runs it.

## 2026-11-09 — rule: the Write tool can turn a `\u` escape into its character

Writing `r#"♥"#` (a literal escape) through the Write tool put the heart character itself in the file, so a test meant to hold a bad escape failed for the wrong reason; the braced form `\u{2665}` survived. After writing escape-heavy text, grep the file for the escape before trusting a red or green.

## 2026-11-09 — rule: parallel agents collide on numbers

Two agents appending to `design/11-open-questions.md` both took questions 30–32; agents editing design parts took duplicate "Revision N"s (again 2026-11-13, and session 84: kern84's 1464 collided with 08's, help84's 07 Revision 1367); two agents adding a help code page bumped `examples_check`'s count to the same number. A Revision number is one counter across all of project/design/*.md, not per part: find the next with `grep -rhoE 'Revision [0-9]+' project/design | sort -t' ' -k2 -n | tail -1`. Give each parallel agent its own number range per file in the brief, or renumber at integration, and grep for duplicates after every squash.

## 2026-11-09 — rule: a brief that names a design part must also name the guide that part calls binding

`design/07-toolchain-cli.md` names `agents-md/modules/cli-design.md` as its binding guide; a brief pointing at 07 alone produced a CLI that differed from gbcli in twenty places (`project/2026-11-09-cli-conformance-audit.md`). delegation.md's "restate anything the agent cannot proceed without" did not predict it, because the agent could proceed. Put a surface's house guide in the brief's reading list by path.

## 2026-11-09 — `job issue` has no issue-tree root here, and fixtures are named by design-doc line

`job issue` fails with "no issue-tree root in this database": file found work as an ordinary leaf (`job add <parent> … --found-in <id>`). `fixtures/parse/design/*.L<line>.ldh` are named by their block's line, so any design edit renames fixtures: after integrating design edits, and only after the agents report, re-run `python3 -B -I scripts/freeze_fixtures.py syntax` on main (`DesignFixturesAreCurrent` fails the gate while stale). The pre-commit hook prints about 400 lines: send a commit's output to a scratch file.

## 2026-11-09 — A ruling can be ruled and not yet in the design parts

Rulings can sit in the rulings log for a day before a leaf applies them to the design parts, and a design written from the parts in that gap duplicates them (the shmup kernel proposed three built-ins the Twenty-sixth round had ruled; on 2026-11-20 an evaluation order was ruled from 04 alone and reversed on question 743, ruled the day before). Before proposing a name, filing a question or deciding, grep the rulings log, `11-answered-questions.md` and `job ls` for the gap's id, not only the parts.

## 2026-11-10 — A local array `var` needs an initializer

A top-level one does not (what it starts as is unstated, TG-2). The reserved words, built-in names and the multi-file rule that used to be here are in `ldh help scripts` and `ldh help scenes` (2026-11-24; a sibling file in a folder is one program, and each file needs its own `use std.X`).

## 2026-11-10 — The pre-commit gate can pass two minutes after a crate changes

A commit after a one-line change in `crates/ldh-diag` ran past the Bash tool's default 120 s and went to the background. Give a commit after any Rust change `timeout: 300000`, and do not start a second commit while one runs. Separately, `job split` refuses a leaf with pending criteria: mark them `skipped` first and put them on the children.

## 2026-11-10 — ldh-help: a new page touches several files, and renders examples after the prose

A code page under `crates/ldh-help/text/codes/` is exactly one `ldh failing L:C` block and one `ldh fixed` block and no prose, must be listed in `code_page.rs` ▸ `EXAMPLES` and counted in `tests/it/examples_check.rs`; any new code adds a row to `tests/golden/codes.txt` (`ldh help codes > crates/ldh-help/tests/golden/codes.txt`); `every_page_fits_its_layer_line_budget` allows about 13 code lines across both blocks and caps a topic at 80 rendered lines. New recipes touch `src/recipe.rs`, `tests/it/routing.rs` and four goldens; give one agent all of `crates/ldh-help` or name these files in both briefs. A topic or recipe renders as title, prose, then every code block, then `Run:`/`Codes:`/`See also:`, wherever the block sits in the `.md`.

## 2026-11-10 — `Ty::Ring`'s length 0 still means "unknown"

`Ty::Array(_, 0)` once stood for "unknown length" and a new length comparison refused a table passed as an array until the length became optional. `Ty::Ring` still uses `len.unwrap_or(0)` (symbols/resolve.rs ▸ resolve_type): before comparing a type's field, grep for every place it is built with a placeholder.

## 2026-11-10 — The Rust parser's `nth` sees past a pending TERM, `at` and `eat` do not

In crates/ldh-syntax, `Parser::nth(0)` ignores TERMs while `kind()`, `at()` and `eat()` return None for a newline not yet eaten, so a recovery that skips by `nth` to a `}` on the next line then `eat(RBrace)` eats nothing and closes the enclosing `match` there. Call `eat_term()` first. Separately, an owner's field is written `hp: u8 = 1`; `var hp: u8` in an actor or scene body is a local of its script.

## 2026-11-10 — A scan per form passes the warm suite and goes quadratic

The linearity probes are in the pre-release suite, so a rule that scans a scope at every `let`, or a lookup descending from the root per form (`moved_checks.rs ▸ cst_node`: ldh-check's pre-release run took 491 s), passes the gate and fails at the session's end. Index, never scan: an origin-to-CST lookup goes through `Elab::cst_index`. Run `scripts/pre-release.sh` before handing off a leaf that adds a per-form lookup.

## 2026-11-10 — The checker's recursions have a stack budget measured in bytes

ldh-check's deep recursions run within bytes of the test thread's 2 MiB in debug builds (every `match` arm's temporaries get their own slots; `#[inline(never)]` doesn't help the caller's frame): `Elab::check` (and the `Want` in every frame: box rare `Site` payloads), optional_flow.rs and single_kind.rs ▸ `visit`, optional_finally.rs ▸ `finally_block`, ldh-ir's `Printer::write_expr` and `Printer::call`, and anything live in `ldh_check::check`'s own frame (a `HashMap` field once overflowed). Keep each arm one helper call. Guards: `depth.rs` tests, `review_probes2::deep_expression_beyond_the_guard_gives_no_false_error`, `rv31_probes::`, `effects_fixes::the_effect_rules_survive_the_deepest_accepted_blocks`, `core_elab_members::…nested_to_the_depth_limit…`, and ldh-interp's `rv25::stack::`. Two branches that each pass can overflow merged. An overflow aborts with no `FAILED` line: grep for `has overflowed`, compare `-- --list` with the tests that finished; `RUST_MIN_STACK=2200000` passing confirms it.

## 2026-11-11 — rule: a reviewer's SUSPECTED items reach nobody unless the integrator files them

A fix brief pointing at "the reviewer's note" for suspected items gave the fixer nothing, since the note held only confirmed findings: paste suspected items into the fix leaf.

## 2026-11-11 — The effects pass types binders itself

`crates/ldh-check/src/effects/binders.rs` re-derives every `let`, `var`, `for` and `match` binder's type from the recorded expression types, with its own rules (a pair `for (i, f)` binds both Unknown). Typing a binder in the elaborator does not reach the effects pass; change binders.rs too.

## 2026-11-11 — The checker's final dedup removes only adjacent twins

`finish` (crates/ldh-check/src/lib.rs) stable-sorts diagnostics by (file, start) and `dedup()`s, so a rule that reports twice passes its test unless a third diagnostic starts at the same place between the copies. Prove a "reported once" guard by mutation with another diagnostic at the same start. The resolver's and desugarer's own diagnostics are undeduplicated in `core_lang::debug::elaborated(..).earlier`.

## 2026-11-11 — A `Pattern` has no words of its own

A `let`/`for` pattern's name is in a `Path` child, so `pattern.0.words()` is empty and reads as "no binder". Read a binder with `Pattern::shape()` (`crates/ldh-syntax/src/ast/forms.rs`).

## 2026-11-11 — ldh-interp's stack is budgeted by weights in `src/depth.rs`

A frame on `eval`, `binary`, the call path or `race_turn` that grows past its weight in `crates/ldh-interp/src/depth.rs` overflows `rv22::limits::the_deepest_*` or `rv25::stack::` (an abort with no `FAILED` line). The weights were measured in one debug build; re-measure as depth.rs says. `exec.rs ▸ run`/`step` and `stmts.rs ▸ stmt`/`other_stmt` are on every statement-level recursion: keep each arm one helper call, and give a new recursion path its own `deeper` charge. `Fault` sizes every `R<Val>`, so a bigger `DebugCheck` variant grows every frame: keep a payload within `Narrowing`'s or box it. Run all of `cargo test -p ldh-interp` after such a change; `rv28::stack::measure` (`RV28_CASE`, `RV28_STACK`) bisects a case's smallest stack.

## 2026-11-11 — ldh-interp's tests run only programs ldh-check accepts

`crates/ldh-interp/tests/it/support.rs` ▸ `run` asserts the checker gives no error, so a new refusal in ldh-check fails every interpreter probe that ran the refused program (nine rv22 probes, each a panic that looked like an interpreter bug); such a probe keeps its refusal through `not_run`. A checker leaf runs `cargo test -p ldh-interp` too.

## 2026-11-11 — std/sound.ldh and 05-kernel-sequencer.md's module blocks are tied byte for byte

`crates/ldh-std/tests/it/design_blocks.rs` fails unless each std module's source equals its block in the design part, so a checker refusal that touches std means editing both, then re-freezing `fixtures/parse/design` on main. A brief that says "do not edit design blocks" must except these. `fixtures/parse/s4/{pong,platformer,sokoban,scroller}.ldh` are exact copies of `examples/<game>/<game>.ldh` the same way (`python3 -B -I scripts/freeze_fixtures.py syntax` copies them).

## 2026-11-12 — 08's code rows are byte-tied to the catalog; fixtures/programs are hand-written

`crates/ldh-diag/tests/it/catalog_matches_08.rs` holds 08's code column, example message and remedy to `crates/ldh-diag/src/catalog.rs` both ways, so a design leaf cannot rename or reword a code's row in prose alone. `fixtures/programs/*.ldh` are hand-written transcriptions of S2's Python ASTs and `fixtures/traces/` is static since S2 was retired: an edit that changes a program's trace fails ldh-interp's traces.rs and ldh's cli_trace_fixtures.rs, and there is no re-freeze.

## 2026-11-12 — rule: worktree builds fill the disk

Each worktree gets its own `target/` (1 to 5 GB), and main's `target/debug` had grown to 19 GB; with two agents building, the volume hit 162 MB free and review rv47 lost every probe run to ENOSPC, which reads as a cargo exit with no output. Delete an integrated agent's worktree `target/` with the worktree; check `df -h /Users/ben` before dispatching builders; `target/debug/incremental` is safe to delete.

## 2026-11-12 — Tests stand an unembedded std module in for an opaque one

Many ldh-check tests write `use std.<m>` and call made-up members to test an unknown callee; embedding that module breaks about eight of them (leaf `1Kvtb8`). Before embedding, `grep -rn "std.<m>" crates/*/tests` and move those tests to a module still in `ldh_std::UNEMBEDDED`.

## 2026-11-13 — An elaborator probe's `program` is None more often than "refused"; a test's "clean" may filter D-CHECKER-GAP

`core_lang::debug::elaborated(..).program` is printed only when the tree holds no Error and lost no part, so None is not "refused"; the result is in `diags` and `defects`. The elaborator runs no arm of a `match` whose scrutinee is Unknown, so an `emit` there is never captured by the event inference. About fifteen ldh-check test files filter D-CHECKER-GAP (`grep -rln CheckerGap crates/ldh-check/tests`): there "clean" means clean but for checker gaps, and a gap fixed shows in no failure.

## 2026-11-13 — The elaborator sees no effect facts unless it is handed them

D-EXCLUSIVITY's half against a callee's own writes lives only in the effect pass (effects/by_value.rs). `core_lang::elaborate` takes `&EffectFacts` and reads the verdict by source range (`EffectFacts::lent_overlaps`); a new rule needing a callee's writes should do the same. The elaborator runs twice per `check`: once with no effect facts for the tables, then with them for its verdict.

## 2026-11-13 — An `animtiles` is `Def::Asset(AssetKind::Tiles)`

Symbols gives `tiles` and `animtiles` one `Def`, so counting tilesets by `Def::Asset(AssetKind::Tiles)` counts every `animtiles` too. `Symbols::tilesets` lists the `tiles` declarations alone.

## 2026-11-13 — The typed AST's lists are in name order, not declaration order

`ldh_ir::ast::Program`'s kinds, pools, globals and the rest are indexed by id, and the elaborator numbers ids by sorted name (core_lang/elab/decls.rs ▸ `Ids`), so `typed.kinds` puts `actor P` before an earlier `actor Q` (a walk built on that order broke eight frozen traces). Read declaration order from each declaration's origin `(origin.file, origin.span.start)`, as model.rs does.

## 2026-11-13 — The typed AST holds no `asm` item; implied declarations sit at file 0, byte 0; std bodies elaborate as file 0

An `asm proc` is in none of `Program`'s lists, so a program that calls one is refused with D-CHECKER-GAP. Declarations the language implies (the built-in records) are at `FileId(0)`, span 0..0, `Link::Hidden(Implied)`: filter on `Link::Cst(_)` first. While the elaborator walks a used std module's bodies the module is file 0, so a hook keyed on `file == 0` credits std's locals to the program; key by the parse's `file_name()`, as moved_checks.rs does.

## 2026-11-13 — An actor's or scene's script has no `Block` node

An actor's or scene's script statements are children of the item node itself, so a helper finding "the block around" a statement by its innermost `Block` ancestor finds none there (early_exit.rs ▸ guard_holds dropped the `guard let` remedy in every scene script until it took the statement's parent).

## 2026-11-13 — rule: a bisect build sharing the main `target/` leaves stale artifacts there

Bisecting with `CARGO_TARGET_DIR=<main>/target` built an older ldh-std into main's directory, and the next gate run failed to compile: the bisect's files were newer than main's, so cargo kept the old artifacts. Bisect with its own `target/`, or `find crates -name '*.rs' -path '*/src/*' -exec touch {} +` (and the `.ldh` files) after.

## 2026-11-13 — A qualified std call's callee node carries the member's resolution; typing a base only to pass on its Unknown can report it

`shmup.nearest(…)` records `Resolution::Item(Def::Fn)` at the callee node itself (the `FieldExpr`, or the call statement's `Place`) and `Def::Module` at the `shmup` NameRef, so an analysis that finds a callee only as a bare `NameRef` misses every qualified call. In the elaborator, `synth`ing a method call's base just to forward its Unknown reports any base that is no value anew (`oam.drawn_within(…)` became D-TYPE-AS-VALUE); method_calls.rs ▸ no_ring_method reads only a local or a parameter.

## 2026-11-13 — The side tables keep the flow walk's flow-insensitive view of a narrowed name

The CST passes read `expr_types` and `resolutions` from the elaborator (`core_lang::tables`), which types a name an `if let` or `guard let` narrowed as its plain type; the flow walk (optional_flow.rs and siblings) narrows itself. So the elaborator records the binding's optional at such a read, Unknown at a member through it, the optional at a `?.` link and an unwrap clause (side_tables.rs ▸ `unnarrowed`), and marks each link read through a narrowed name in `Output::narrowed_links`, the only links unwrapped_chain.rs descends through. A new elaborator form that reads a narrowed name must do both, or the flow walk goes silent there (about twenty flow tests lost).

## 2026-11-13 — The plat traces' `at`, `wrote` and `anim` carry the S2 prototype's and S7's encodings

`fixtures/traces/plat-*` name statements `@L<n>` (a line of `examples/platformer/platformer.ldh` at the freeze) and `@K<n>` (a line of `05-runtime-kernels.md` then), so no interpreter of today's sources gives `at` or `wrote` byte for byte. An actor's `anim` is S7's encoding (first frame + 1), and the traced map cells are the layout's list. crates/ldh-interp/tests/it/plat_lines.rs maps each tag to its statement and compares the rest; an animating actor's `frame` differs by the ruled animation counter (question 436).

## 2026-11-14 — rule: `git merge --squash` refuses while the job log is modified; leave `.jobs` out of the snapshot

`job` writes the tracked `.jobs/log/*.jsonl` continually, so a squash of an agent's branch that touches the log fails, and a `git commit` chained after it commits only the log under the merge's message. Snapshot the worktree without the log (`git -C <worktree> add -A -- . ':!.jobs'`, `write-tree`, `commit-tree <tree> -p HEAD -m wip`), `git merge --squash <commit>`, check `git diff --cached --stat` names the agent's files, and remove the worktree and branch only after the commit exits 0. Brief agents to pass the shared `--db`. No `git stash` plus `git checkout HEAD -- .jobs` (discards agents' events), no `git apply -3`. rule: delegation.md's snapshot step (step 7) should leave `.jobs` out; it cost three slips. The same refusal comes when an uncommitted main-checkout file is one the branch changes, and piped through `grep -i conflict` it prints nothing, so the next commit carried only the integrator's files under the agent's message (23eecb48; recovered with `git fsck --unreachable`): keep main clean before a squash and check the merge's exit status.

## 2026-11-14 — An elaborator diagnostic of a code no judge owns vanishes beside any CST pass's error

`owners.rs ▸ merge` keeps the elaborator's diagnostics of the judges' codes and of `elaborator_only` codes always, but any other only where the CST passes reported no error, so a new elaborator report of such a code passes its own test and disappears beside an unrelated error. Route it through `Elab::report_moved` (moved_checks.rs) and test it beside another error. A code both the elaborator and a CST pass give is reported twice unless worded the same.

## 2026-11-14 — An `ldh test` of std.sound cannot call it directly

The interpreter stops at a scene with a `voices` setting, and without one the checker refuses any direct `sound.*` call (D-VOICES-UNDECLARED), so a test reaches the sound image through `std.sequencer`'s procs and reads or `set`s `sound.image` and `sound.pending` directly (`crates/ldh-std/tests/sequencer_sound.ldh`).

## 2026-11-14 — Comments in ldh-check cite files deleted with the walk

Commit 71b66752 (leaf `n3OK3g`) deleted the walk's typing (check.rs and 22 whole files such as tuples.rs and members.rs); many comments still cite them, and `crates/ldh-check/src/members.rs` is not `core_lang/elab/members.rs`. Read a cited one at `git show 978e8716:crates/ldh-check/src/<file>`.

## 2026-11-14 — gbcli serve reads a manifest's relative paths from its --dir; assets keeps tiles, not the wire

`assets` over `serve` resolves relative manifest paths against the `--dir` folder, not the process's working directory, so send absolute paths (crates/ldh/src/shot.rs ▸ art). The answer's `ImageAsset` carries the tile map but no tile bytes: pass `keep` and read `<keep>/<kind>/<stem>.2bpp`.

## 2026-11-14 — Parallel agents' appends to 11-open-questions.md conflict on every squash

Each agent files questions at the end of `project/design/11-open-questions.md`, so the second squash of a session conflicts there. Keep both hunks, a blank line between, sections in number order, and run `python3 -B -I scripts/question_refs.py`. A finished agent's worktree can stay locked by its pid: `git worktree remove -f -f` once its report is in.

## 2026-11-15 — Back-to-back `press b` in a test is one held press

A test's `press b` holds b for one tick, so `press b` twice with no tick between keeps b held across both: the second is no edge and `on press b` runs once (Sokoban's S4 undid one move of four). Put `tick 1` between presses that must each count.

## 2026-11-15 — Building a verb changes two help goldens, and needs a page golden

Marking a verb built (`Verb::is_built`, crates/ldh-help/src/verb.rs) changes `tests/golden/primer.txt` and `error-not-built-verb.txt`, and the verb needs a page (`Verb::page`) with its own golden: `ldh <verb> --help > crates/ldh-help/tests/golden/verb-<verb>.txt`.

## 2026-11-15 — The effect pass's bodies include every default, and a call's name may be empty

The effect pass appends a `BodyKind::Default` body per field and parameter default (effects/starts.rs), and a construction records a `Callee::Default(j)` call named `""`, so a rule looping over `bodies` reports inside defaults unless it skips them, and one reading a callee's facts by `ctx.callable(c.name)` misses a default's: use `ctx.effects_of(c)` and `ctx.callee_body(c)`. D-RECURSION's cycles are the callables' alone (closure.rs); a cycle through a default is default_cycles.rs's.

## 2026-11-15 — A new LIR operand class must join ldh-gb's `wide.rs ▸ addressed`

ldh-gb's multi-byte rows walk a value's bytes in a carry chain, reaching the next byte with `inc l` from `addressed`; a class `addressed` does not list falls back to `load_byte` per byte, whose addressing `add` clears the carry (`Operand::Ind` lost a 2-byte `fx` sum's carry, `vel.x` stuck at 0 on the ROM). List the class in `addressed` too, and test a sum that carries.

## 2026-11-15 — Two Pongs: the frozen traces' twin is silent, 01's plays tones

`fixtures/programs/pong.ldh` is spike S2's silent twin: the five frozen `fixtures/traces/pong-*` cases reproduce from it byte for byte and every built-ROM Pong test builds it. 01's Pong (`examples/pong/pong.ldh`, `fixtures/parse/s4/pong.ldh`) declares inline tones, so its trace gains `sound` writes. Giving the twin tones breaks all five traces, so the ROM's sound is tested on 01's Pong (crates/ldh-oracle/tests/it/pong_tones.rs).

## 2026-11-15 — A lowering error in a std body prints `<std>:0`

`Model::position` knows no std file; to find the statement, panic with the origin's span and read the module's source at that offset.

## 2026-11-16 — Any change to the hardware layer's asm moves `measure_display_off`'s goldens

`crates/ldh/tests/it/measure_display_off.rs` holds `ldh measure`'s exact output for `fixtures/programs/plat.ldh` with `--passes none`, so any change to `crates/ldh-gb/src/*.asm` (even a cheaper one), to std.platformer's bodies, or to `plat.ldh` fails the warm suite there; re-run `ldh measure` and update both the JSON asserts and the text golden. Lines behind an `IF DEF` the platformer does not define (`CAMERA`, `EDITS`) do not move them.

## 2026-11-16 — The scroller's tests run on a jump schedule pinned to the level

`examples/scroller/scroller.ldh`'s X2, X4 and X7 jump at hero positions found by search, so any change to level 1, the hero's body, the walkers (columns 12, 84, 115) or the streamer's spawn band can break them; X2 and X7 wait for the column-84 walker to walk back, and the column-115 walker despawns if the hero waits. To explore a schedule, run `ldh trace` with `--keys 'RIGHT@0 A@58 -A@78 …'` (record k is the state before tick k); test statements are allowed only at a test body's top level, and a failing `expect (e) == -12345` prints e. X1 passes only because the hero dies at the first walker. To exercise the streamer on the real level without the schedule, make its hazards solid and walkers harmless (crates/ldh-interp/tests/it/streamer_corpus.rs). The ROM oracle (crates/ldh-oracle/tests/it/scroller_rom.rs) replays the tests' statements each run, but scripts/r7_figures.py's `SCROLL_SCENARIOS` are frozen: after a level change, re-record them (print `Script::input` in scroller_rom.rs).

## 2026-11-19 — ldh-oracle's must_agree shares its work folder by program name across modules

`rv114_probes::must_agree(name, …)` builds in `target/tmp/ldh-oracle/rv114/<name>`, whichever module calls it, so two tests in different modules with the same name race on one folder under the parallel suite and fail at random with `rgblink exited 0 but didn't write …/chosen.gb`. Give each module's names a prefix (streamer.rs uses `stream-`).

## 2026-11-19 — A long cut body fails ldh-oracle's boundary as a hang

> **Corrected 2026-11-24 (leaf `ld7Mtd`):** the boundary is 120 frames now (it was 10), and the failure reads `tick N took more than 120 frames on the ROM`, not `budget_exhausted … never held`. The cause below was incomplete: the length of the body is not the whole story, since a cut's wait lands in the same boundary as the new scene's first tick, where a `goto` splits them over two (the rogue's `cut fade 16` into World needed 13 to 15 frames in one boundary). A cut body is no longer a reason to keep a test small unless a boundary nears 120 frames.

ldh-oracle gave each tick boundary 10 frames (`gbcli/plan.rs ▸ BOUNDARY_FRAMES`), and a `cut` keeps the LCD off as long as its body takes, so a long body fails as `budget_exhausted … never held`, which reads like a hang (the ROM was in MainSleep, running). Read `wTicks` and LCDC frame by frame with `gbcli run --frames 1` before hunting a loop, and keep a cut test's body small. Since 06 Revision 1450 a display-off tick's camera catch-up no longer costs this; a cut body's own work is still unbounded.

## 2026-11-19 — gbcli counts two frames for the tick after a display-off tick

At `ldh test --on rom`'s tick stops, gbcli's frame count steps by 2 for the tick after a display-off tick (power-on's first, a scene's first): the LCD comes on mid-frame and the tick waits for its first VBlank, so counting frames past one per tick as `lag` read 1 on the scroller's X7. Separately, a mutant ROM meant to diverge at a `tile_at` read diverges at `maps.<m>.r<r>c<c>` first when the map is `ram`: the layout traces a `ram` map's cells.

## 2026-11-19 — `job import` dropped a plan's last task

Importing a plan created nine of its ten tasks; the missing one was the only task with `labels: [decision]` placed after its `blockedBy`. Compare the created count with the dry run's, and add a dropped task by hand (`job add`, `job label add`, `job block add`).

## 2026-11-19 — gbcli's binary: find it, and match its protocol

crates/ldh/tests/it/cli_budget.rs finds gbcli beside the repo, but test_on_rom_reads.rs only through `LDH_GBCLI` or PATH, so in a worktree with neither its tests fail with ToolchainMissing (exit 5). A gbcli that speaks another protocol than ldh pins fails with "gbcli speaks protocol N", so a before/after comparison made with it compares two identical errors. A shell `export` does not survive between Bash calls: prefix each command with `LDH_GBCLI=$(command -v gbcli)` (`/opt/homebrew/bin/gbcli` since 2026-11-27). That shared binary can itself speak another protocol than ldh pins (gbcli's pre-commit gate builds into the same `target/`, so committing a protocol-moving gbcli branch in its main checkout rebuilds it): commit such a branch from its own worktree, or build the pinned rev from cargo's copy without touching gbcli's checkout, `cargo build --locked --manifest-path ~/.cargo/git/checkouts/gbcli-*/<rev>/Cargo.toml -p gbcli --bin gbcli --target-dir <worktree>/target/<name>-gbcli`, and point `LDH_GBCLI` at it. cli_budget also pins Pong's bank-1 byte count, which any lowering change moves.

## 2026-11-20 — The pre-commit hook's `agents check` fails in an agent's worktree

In a harness worktree `scripts/hooks/pre-commit` stops at `agents check` ("source is not in the cache … run `agents sync`") while the same hook passes on main. Brief agents to run the hook's later steps by hand (from `cargo fmt` on, with `LDH_GBCLI` set) rather than `agents sync` in a worktree.

## 2026-11-20 — A new expression position must reach `stmt_roots` and `expr_children`, or the spawn index misses it

The spawn index (ldh-ir spawns.rs) and the lowering's walks read a statement's expressions only through ldh-ir reach.rs ▸ `stmt_roots` and an expression's operands only through `expr_children`; a position they omit (a `for` source, an index inside an assigned or `&` place, a `kill` or `await say/fade/menu/dialog` operand, a `text` speed) hides every default and spawn in it. A handler's `when` and a scene's `map` index stand outside any block: spawns_build.rs ▸ `owner` reads them. `stmt_roots` matches every `StmtKind` without a wildcard, so a new statement form is a compile error there.

## 2026-11-20 — text_waits.rs's box readers take the window map's first row as the scene's box top

`box_differences` and `box_series` (crates/ldh-oracle/tests/it/text_waits.rs) read the window map from `$9C00` and match its row 0 to screen row `top`, so a sample after a `goto` into a scene whose `messages … at row` differs reports every box cell as different. Sample each scene with its own top.

## 2026-11-20 — A program of about 40 stored templates fills ROM0

Each stored template adds literals and a descriptor to ROM0, and past about 40 the build fails with `Unable to place "hud.asm:37:hud" (ROM0 section) anywhere (rgblink)`, naming a section unrelated to text. Split a corpus across ROMs. Mutating `textwait.asm` with a `sed` of a bare `cp 2` rewrote another routine's `cp 2` too: target a line number and diff after.

## 2026-11-20 — An executor guard the checker pre-empts is tested on a forced verdict

When a checker rule makes an interpreter stop or lowering refusal unreachable, the guard stays as defense in depth; its test sets `checked.typed.verdict = ldh_ir::ast::Verdict::Accepted` on the refused program and asserts the guard (rv27/expr_stop.rs, ldh-oracle default_stops.rs). A drawn-frame compare from gbcli's raster timeline must skip the first frame after LCD-on, which gbcli lists with stale registers.

## 2026-11-20 — SM83 `jr` range breaks silently as hand-written asm grows

Adding code to textstore.asm and saves.asm pushed `jr` targets past ±127 bytes; the error names a line only in the generated main.asm. Prefer `jp` in a routine's dispatch and in branches over growing blocks. The measuring (banked) build, the only one that showed an HRAM overflow, prints with `cargo run -q -p ldh --example emit_asm -- PATH all --measuring`.

## 2026-11-20 — rule: `agents update --all` and `make sync` do nothing, silently, with an empty registry

On a new machine `~/.config/agents/repos` did not exist, so `--all` visited no repo and exited 0 with no output. `agents init` in an already-managed repo only registers it; `agents status --all` printing nothing is the tell. The tool could warn when the registry is empty or missing.

## 2026-11-20 — After a tick stop, the next whole frame may show the tick before

ldh-oracle stops a run at the `wTicks` write, but a short tick ends in VBlank after line 144 has taken the previous tick's frame, so the next whole frame gbcli draws shows that one, and a per-line compare after `wTicks` ticks is off by a tick where the picture changes. raster_rom.rs ▸ `lines_differ` reads STAT's mode at the stop and takes the frame after the next VBlank. LY reads 0 at both line 153 and line 0, and gbcli refuses a STAT read late in a mode 3 (`unsupported (SideEffectFreeIo)`).

## 2026-11-20 — gbcli's raster ticks are 8 to an M-cycle, and a write at a line's very start reads as HBlank

`ticks_into_line` counts 2^23 Hz ticks, 912 to a line: 2 a dot, 8 an M-cycle, not 4. STAT reads mode 0 for the first few dots of every line, so a write just after a line begins reports `hblank` on the new line though that line is drawn with it; drawn_frames.rs keys a write to its own line when `ticks_into_line` is under 160, else to the next. An entry whose wait for mode 0 starts late in its line can exit on that quirk at the next line's start.

## 2026-11-20 — The plan's Pong has no tests; the gate's Pong is examples/pong/pong.ldh

The edition-1 plan names `fixtures/programs/pong.ldh`, which has no `test` blocks, so `ldh test --on both` on it passes with "0 tests" (exit 0, a warning); the copy with tests is `examples/pong/pong.ldh`. The music app is frozen in `fixtures/band/`, not under `examples/` (the game is in the stuffieshuffle repo). `scripts/r7_figures.py` takes a WORKDIR argument and LDH_GBCLI; given `--help` it treats it as the WORKDIR and writes a `--help/` folder into the repo root.

## 2026-11-21 — gbcli's CLI `power-cycle` hangs the boot ROM; the oracle's `Op::PowerCycle` does not

After `gbcli power-cycle` from the CLI, a `run` never leaves the DMG boot ROM (pc loops at `$00BE`–`00C0`), so every read says uninitialized, which reads like a broken ROM boot. The same power cycle through the JSON protocol (`Op::PowerCycle` over `Serve`, what ldh-oracle's `run_rom` drives) boots fine. Debug a ROM's reboot through the oracle's `Serve`, never the CLI.

## 2026-11-20 — Reformatting an example game reaches design blocks and frozen copies; a few parses read spaces

`ldh fmt` on `music.ldh` or `scenes.ldh` means the same edit to 05-kernel-sequencer's two blocks, one a file (`music_app.rs ▸ the_program_is_05s_block`; edit the blocks by hand), then `python3 -B -I scripts/freeze_fixtures.py syntax`, which renames every later `05-kernel-sequencer.L<line>` fixture and copies a reformatted example to `fixtures/parse/s4/`; std modules are tied to 05's blocks the same way. Spaces are not always trivia: `pos . x` is D-SYNTAX, and `b ?.x` before a `:` reads as a C conditional, so ldh-fmt reparses its output and refuses (exit 5) if the tree or tokens differ.

## 2026-11-20 — A top-level constant's use is not in the typed AST, and a template's holes are not Ident tokens

An untyped top-level `let K` is folded to its literal at each use (`Sugar::Constant`, the use's origin), a typed one reads as `Name::Global`, and `ldh_syntax::lex` keeps a string's holes inside its string tokens, so `"{SPEED}"` spells no `SPEED` token. A pass asking whether a top-level name is used needs all three (ldh-lint unused.rs). And 08's remedies repeat between codes: edit a row of `catalog.rs` by its variant, never by a `sed` over its text.

## 2026-11-20 — `git reset --hard` on main reverts the job log, which is the record, not a cache

`.jobs/log/<rep>.jsonl` is tracked, and the main thread's `job` writes sit uncommitted in it between commits. `git reset --hard HEAD` on a staged squash reverted 13 events, and `.jobs.db` is only a cache rebuilt from the log. Drop a squash with `git restore --staged --worktree -- <the squash's paths>` (and delete its new files). Recovery: re-serialize the `events` rows past the log's last `seq` from `.jobs.db` as `{"v":1,"rep","seq","ts","actor","type","task","data"}` lines; the byte count must match `log_watermarks.offset` exactly. `git reset --merge` and `git checkout -- .` after a conflicted squash do the same (2026-11-27: the closes, labels and agents' notes since the last commit carrying `.jobs` were lost and re-entered by hand, the recovery above not tried in time); back out with `git restore --staged --worktree -- crates project scripts AGENTS.md` instead.
## 2026-11-20 — In a game with a variable-font box, a fixed-font box costs about 2 KB of ROM0, and game-font text is blank

Each kind of box links its own typer: a scene with a game-font box beside Misaki boxes cost about 2 KB of ROM0, a picked `dialog … choice` there about 3.7 KB, each `cut { clear(bg) }` about 280 B (measured with `ldh budget` per variant). Give every box one font. ldh-std ships no glyphs for the built-in game font, so `menu`, `center` and plain `text` draw blank cells on both executors unless `game { font: NAME }` names a declared fixed font. In a scene with a `messages` box, a `text` without `on` draws on the fixed layer, so one outside the box's rows is D-FIXED-ROW-UNDECLARED, in a proc the scene calls too: write `on bg`.

## 2026-11-21 — Giving a code a fix changes the tests that print diagnostics with their fixes

The elaborator probe prints a diagnostic as `CODE [at] message | remedy fix: …`, and several ldh-check tests compare those lines whole or read the remedy out of them (core_elab_operands.rs, core_elab_rv45.rs, compound_core_code.rs, rv60_probes.rs), while others assert `d.fixes.is_empty()` or use a code as never-fixable (ldh-diag fix_line.rs and suggestions.rs, ldh cli_fix.rs `--only`); the code page golden prints fixability too. Run `cargo test --workspace --no-fail-fast` after flipping a row.

## 2026-11-21 — Two branches on one machine append to the same job replica, and their merge will not load

`.jobs/log/<rep>.jsonl` is one append-only file per replica, each event numbered in sequence; `job` rebuilds its database from every file in the folder. Two machines never collide because each writes only its own file. Two branches on one machine share the machine's replica (`.jobs/local.json`, untracked), so each appends seq N+1 with different content, and merging them conflicts at the end of the file. Keeping both sides does not help: `job` refuses the result with "seq 160 where 162 was expected; the log file is missing events" (scratch repo, 2026-11-21, `job note` and `job add` on branches `a` and `b`). **What works** (same scratch test): in the second branch's checkout, with no `.jobs/local.json` (a fresh worktree has none), run `job init --as <name>`; it makes a new replica, rebuilds the database from the existing logs with the history intact, and appends to its own new file, and merging that branch with the other showed both branches' tasks and notes. The branch must start from a commit that already holds the events it should see. This overrides the warning in `project/agents/jobs.md` that `job init` in a worktree "creates a second, empty database": in a fresh checkout it built the full tree from the log; the warning is right that a subagent should not do it mid-session against the main checkout's database.

## 2026-11-21 — gbcli's audio log cannot say whether a wave RAM write landed

`gbcli run --audio-log` marks every write to wave RAM while the wave channel is playing `wave_ram_while_playing`, with the text "it may land on the byte being read, or nowhere", and no field says which happened (S17's 8,192-write sweep logged all of them that way). Stop the DAC and read `$FF30`–`$FF3F` back (a ROM can copy them to WRAM) as the evidence. Relatedly, a wave length of 1/256 s is NR31 = 255, not 1, and enabling the length in the same write as the trigger can reload the counter to 255/256 s (S16 ▸ The account), so enable it with a separate NR34 write and reload NR31 before each retrigger.

## 2026-11-21 — gbcli `--from boot` after a power-cycle starts with a blank cart, and a session's patches persist

Tested 2026-11-21 (S20, leaf `c4jS19`). After `gbcli power-cycle --sav PATH`, a run with `--from boot` rebuilds the machine from power-on and starts with a **blank cart** — S20's arena magic was gone and the boot validator formatted a fresh one (`fresh=1`), twice. Run from the head (the power-cycle state) through the boot ROM instead, or stop at the program's entry with `--to Start --checkpoint entry` and resume `--at entry`; that keeps the battery and skips the boot ROM's ~84-frame logo animation. Separately, a session's `--patch` bytes persist into a later `power-cycle`, so the boot re-runs the patched mode unless the run passes `--patch` again (S20's torn-write test baked two extra slots this way).

## 2026-11-22 — `gbcli run --frame-budget` stops at its 60 s wall guard

A long run with `--frame-budget` (a 4-minute bake is 17,797 frames) ends at frame about 19,800 with `wall_guard` and no error exit, and a script reading the stop line as "finished" compares an unfinished SRAM image. Pass `--wall-guard 900`, and have the script require `stop until` (`spikes/s22/bake.py` does).

## 2026-11-22 — `gbcli run --patch` with an unknown symbol fails and the next run quietly uses the ROM's defaults

A `--patch Foo=$01` naming a symbol the ROM lacks exits non-zero (`unknown_symbol`), but a script that ignores the first run's exit status then runs the session's follow-up command on the ROM's defaults, so a "red" was a different, passing run (S22, `RunStride`). `spikes/s22/bake.py` now checks the boot run's return code and exits 3. Related: `gbcli build DIR` names the ROM after the directory (`build/DIR.gb`), not `s22.gb`, so a project copy under another name has another ROM name.

## 2026-11-22 — `Div16` clobbers B and C; a `jr` over a big routine runs out of range

In `spikes/s22`'s hand-written asm, `Div16` uses B and C as scratch, so a sign or counter kept there across a `call Div16` is lost (found when `ScaleFill`'s negative thresholds came out wrong: `push bc` / `pop bc` around it). And a routine that grew past about 127 bytes between a `jr` and its target fails to assemble (`jr .level` over `ScaleFill`'s body): use `jp`. On macOS, `sed -i` needs an explicit empty suffix (`sed -i ''`), or the next argument is taken as the suffix and the command fails with an odd error.

## 2026-11-22 — SRAM packing lost the last partial block until a payload that was not a whole number of 16-byte blocks was baked

`PackFlush` wrote only whole 16-byte blocks. The pad's 17,792 samples are exactly 556 of them, so the bug was invisible until the pluck chord (5,560 bytes, 347.5 blocks) came back with its last 8 bytes erased (level 15). Test a new chord whose length is not a round number, not only the shipped one; fixed in `.packDone` (S22, `project/2026-11-22-spike-s22-bake-speed.md` ▸ Seventh pass).

## 2026-11-22 — A recording from `--from boot` carries the boot ROM's chime on square 1 as a steady tone

The DMG boot ROM's "ding" is square 1, and a ROM that rewrites NR12 on the running channel (S22's init, `$A2`) leaves it sounding at a constant volume forever: every WAV from S22's ROM had a steady 1 kHz-ish tone under it (the audition clips, until Ben heard it; a per-channel `gbcli run --wav PATH --channels each` showed it on square1 with a constant RMS 530 in what should be silence). Write NR12 = 0 (DAC off) when the pulse has no job, and split a suspicious WAV by channel before judging it. Related: `RunSong` defaults to 1, which plays S21's pulse and noise melody; an audio test sets `RunSong=$00`.

## 2026-11-22 — A bank switch has to be made from ROM0 (and ROM0 fills up)

S22's ROM0 is full: a 100-byte addition made the linker fail on the smallest section (`Unable to place "Tiles" (ROM0 section) anywhere`). Code that writes the MBC5 bank register while running in a switchable bank vanishes from under itself on the next instruction, so a routine in bank 15 cannot `ld [ROMB],a` to bank 1 and carry on; it jumps through a ROM0 trampoline (`ToBank1`/`ToBank15` in `include/ui.asm`: `ld a,N; ld [ROMB],a; jp hl`). The builder's test modes, `UiRun` and the geometry routine live in bank 15 for that reason. Also: a test mode that boots straight into a flow meant to end in the UI must not return there (`ResumeOrIdle`), since the UI's state was never initialized and the jump runs off into the `rst $38` filler, pushing return addresses over WRAM (a `wLate` of 57 read like late stream slices).

## 2026-11-23 — A DIV reset with the timer still on can tick it early: a replay's stream started 16 T off and played silence

`include/halt.asm`'s stream starts its timer with `xor a; ldh [rDIV], a`. If TAC is still enabled from the previous play, that reset can fire an extra TIMA tick (when the divider's selected bit is high), so the first overflow, and so every write, came 16 T (128 gbcli ticks) early: the first play after a bake (TAC off) sounded and every replay was silent, with the same data written. It looked like a trigger-parity problem (NR34's tick mod 16 was 8 for the plays that sounded and 0 for the silent ones), and a HALT sync on the timer, extra `nop`s and a VBlank HALT all failed to separate them: the parity only tracked which code path ran. What found it: diffing the two plays' write logs from `--audio-log --json` (the replay's first write was 2944 ticks after the trigger, the bake's play 3072). Fix: `PROLOGUE` turns TAC off before the trigger. Check: `ui_check.py` step 9. rule: when two runs of the same stream sound different, diff their write timestamps relative to the trigger before theorizing about phase.

## 2026-11-21 — A test sees a text's glyphs through `shown`; a run only through `--shot`

`shown(t)` is test-only (`ldh-check builtins.rs ▸ TEST_ONLY`) and compares the screen's cells to `t`'s glyphs: the one way to assert a restored text's glyph without gbcli (crates/ldh/tests/it/save_glyphs.rs; name the scene `in S` to read its fields, else D-UNKNOWN-NAME). `ldh run` has no such read; its `frame` is drawn only with `--shot`, through art gbcli converts, so a game with no declared font has no glyph art. A trace record carries no text.

## 2026-11-21 — A proc's blocks are in `Program::routines`, not `Program::scripts`

A lowering test scanning `lir::Program::scripts` for an op misses every store in a `proc` or `fn`: chain `p.scripts.iter().map(|s| &s.blocks).chain(p.routines.iter().map(|r| &r.blocks))`.

## 2026-11-21 — Some blocks have no LIR edge: a fork's entries, a trail's abort entry, a `when` handler's track block

`Lower`'s reachability (code.rs ▸ `live`, `reached`) learns edges from `finish` and jumps from `op`, so a block the runtime enters from a table (`Op::Fork`'s branch entries, `lower_trail`'s `abort`, a busy `when` handler's `track` block) reads as dead and keeps its default `Term::Return`. Missing one is silent in the LIR; only a ROM-versus-interpreter test shows it (53 race and task `finally` probes failed).

## 2026-11-21 — `ldh build`'s default passes inline a routine of up to 16 ops

A `proc` with a parameter and no `goto`/`spawn`/`emit`/`kill`/`suspend` is a K1 routine (`lir::Program::routines`), but `ldh_opt::optimize`'s inline pass expands one of at most `INLINE_OPS` (16) into every caller and drops it (`ldh-opt/src/inline.rs`). A test needing an op in `Program::routines` must build with `--passes none` (or write a proc over 16 ops) and assert the op's place in the LIR it just lowered; a probe stayed green under a mutant that ignored routines because the write had been inlined (review rv241).

## 2026-11-22 — rule: removing a reviewer's worktree loses the probes not yet copied out

`git worktree remove --force` deletes untracked files, and a reviewer's probes are all untracked (it lost rv246's two and rv251's eleven). Before removing a reviewer's worktree, copy every probe into main (or the fixer's worktree) and check the copies exist; delegation.md's step 8 should say so.

## 2026-11-22 — Any change to a std module moves the `ldh help std` goldens

`ldh help std <module>` is generated from `crates/ldh-std/std/*.ldh`, so adding a member, editing a trailing comment, or adding a module (which also needs `crates/ldh-help/text/std/<name>.md`: a title line, prose and exactly one checked example) fails `crates/ldh-help/tests/it/std_pages.rs` until `scripts/help_std_goldens.sh` is run and its diff read.

## 2026-11-22 — A tick boundary's hardware map is not the interpreter's after that many ticks

ldh-oracle's boundary k stops at tick k's `wTicks` write, but the ROM writes VRAM directly between that stop and the one before: a cut's body (CutBetween) and a display-off tick's streamed lines (StreamDirect), which the interpreter lands a tick later. Read VRAM through streamer.rs ▸ `hardware_maps`, which stops past tick k - 1 at `MainLoop.begin` or `CutBetween.body`; not at `QTickBegin`, which CutBetween calls before it lands the armed tick's due lines.

## 2026-11-23 — A gbcli worktree under loadhigh's `.claude/worktrees/` lints with loadhigh's clippy.toml

clippy walks up to find its configuration and gbcli has none, so `cargo clippy` in a gbcli worktree under this repo applies loadhigh's `disallowed_methods` and fails on gbcli's build scripts. Lint with `CLIPPY_CONF_DIR` pointing at a directory holding an empty `clippy.toml`. Such a worktree also lacks gbcli's fetched corpus: symlink `tests/corpus/fetched` to the main checkout's (gitignored).

## 2026-11-23 — A line inserted in a design part moves its frozen fixtures

`scripts/test_freeze_fixtures.py` names each frozen design block by its line (`05-kernel-rogue.L186`), so a new line above one fails it ("re-run `python3 -B -I scripts/freeze_fixtures.py syntax`") though no block changed. Put a correction on the end of an existing revision's line, as a quote's continuation, rather than on new lines, or re-freeze and read the fixture diff.

## 2026-11-23 — A test of a map handle's `settile` passes while testing the constant path

A `proc` that takes a `map` and is called with one map, or the same one at every site, is specialized: the optimizer makes the handle a constant, so the ROM calls `MapSetTile` and a test meant for `MapSetTileAny` (ldh-gb map_settile.rs) never reaches it. Keep the proc a routine with a loop in it (`repeat 1 { … }`), give the program a second map the proc is also called with, and assert the optimized LIR still has a `SetTile` whose map is not an `Imm` (crates/ldh-oracle/tests/it/handle_maps.rs ▸ `handle_settiles`). A banked or unoptimized lowering (`lowered(…, false)`) keeps the value too. Separately, `Asm::label` appends its own colon: `a.label("X:")` writes the exported `X::`, and `"X::"` writes `X:::`, a syntax error that shows only in a program that emits the routine.

## 2026-11-23 — A ROM looks blank to `gbcli view` until about 150 frames from boot

`gbcli run g.gb --frames 3` stops inside the DMG boot ROM, so `view tiles` and `view memory $8010` show the Nintendo logo's tiles (`f0 00 f0 00 fc 00 …`) whatever the cartridge does; give a run 150 frames or more before reading video memory. Past that every program's video memory starts blank (a program with no write queue cleared nothing until 2026-11-24, job nAfYnz). Separately, a tileset's tile data is loaded at power-on (ldh-gb tilesets.rs), so a map whose cells name tiles `view map` shows correctly but `view tiles` shows blank is the bug this fixed: look at the data, not the cells.

## 2026-11-24 — `ldh measure` has its own 10-frame tick bound, and a test for a long tick must make it LCD-on work

ldh-oracle's boundary is 120 frames (leaf `ld7Mtd`; 07 Revision 1781), but `ldh measure` keeps `TICK_FRAMES` = 10 and a long tick there is still `budget_exhausted … did not end within 10 frames`, as `ldh help measure` says. Do not edit that page's 10 when changing the oracle's. A game that measures fine under `ldh test --on rom` can still fail `ldh measure` on a tick over 10 frames. Separately, a program whose long work is LCD-off (a first tick, a cut body) passed even a 10-frame boundary in the experiments here, so a test of the bound needs a later tick of counted-loop work (about 74 M-cycles a spin of `spin +%= i`, 6,000 spins about 25 frames; test_tick_frames.rs). `ldh help` pages are capped at 80 rendered lines (routing.rs ▸ `every_page_fits_its_layer_line_budget`); `tests` was at 79.

## 2026-11-24 — A `cut` in a `race` branch is no stand-in for "the interpreter refuses this mid-tick"

rv75b_fixes and rv76_fixes (crates/ldh/tests/it) need a construct `ldh check` accepts and the interpreter stops on in the middle of a tick, with the tick's earlier writes not shown. A `cut` in a `race` branch stops at its tick's end, after the tick ran (state shows the whole tick); `await say` in a scene with no `messages` box stops mid-tick (question 495), and is what they use. When the checker refuses that or the interpreter runs it, find another that stops mid-tick (`Unsupported::new` in crates/ldh-interp/src).

## 2026-11-24 — A screen probe that draws its own glyphs must declare them as the game font

ldh-oracle's `coded_font` probes (window_screens, text_cells, text_waits, rv163, rv204, rv226, rv234) poke made-up glyph tiles into the ROM and hand the interpreter the same as art named `coded`. Since ldh-std ships the built-in font, a program with no `font:` draws that, and the interpreter ignores `coded` (the old "one declared font is the game font" fallback is gone), so every such probe read 0 against the ROM's ink. Parse the source through `support::coded_game`, which names `coded` the game font; a probe of the real built-in font hands neither side anything (oracle builtin_font.rs).

## 2026-11-24 — A raster compare that passes a ROM which never does the thing

ldh-oracle's `every_frame_with` asks only that each frame be *some* tick's picture, so a ROM that never blanks a line passes beside an interpreter whose veil is open at some tick (show_rom.rs needs a band that is blank at every tick), and a still pixel compare on the `coded` font sees ink in only the top three lines of each tile row, so a pattern by line has to blank one of those and show another to tell a stuck handler from a working one. Mutate the code under test (drop the write) and see each test go red before trusting it. Separately, a raster entry has to finish its writes before the line it is for begins and its arming before that line's HBlank: a few M-cycles added to an entry (a second load, a convert) moved the next handler's SCY write into the drawing only beside a HUD split, a full drain and ten objects, which no plain margin test shows.

## 2026-11-24 — A kernel measure after editing an .asm needs `cargo build -p ldh` and a fresh gbcli session

ldh-gb embeds each kernel with `include_str!`, so `ldh build` run from `target/debug/ldh` after an edit to canvas_stamp.asm still builds the old kernel until `cargo build -p ldh` (the suite rebuilds it, a bare `ldh` call does not); and `gbcli measure --rom` on an existing session keeps the ROM it was created with, so `rm -rf` the scratch `.gbcli` before re-measuring. Both gave an unchanged figure after a change (leaf bclJUH).

## 2026-11-24 — gbcli's `drawn.frame` counts from the run's start, and a tick's picture is two frames after its stop

`RasterFrameScroll.frame` is relative to the `run --raster` call (0 at its first line), not the absolute VBlank count, and a stop splits a frame into two entries (one ending a run, `first_line` past 0 at the next). A tick's picture is the second visible frame to complete after its stop, so a test's line read (`show_at`, `scroll_x_at`) is answered two ticks later (crates/ldh/src/test_rom_lines.rs, 07 Revision 1922); matching "the frame after the stop" by index reads the previous tick's picture. Separately, `ldh test --on rom` of a file whose program has no scene (`ldh test examples/rogue/rogue.ldh --on both`, a lone module file) panics at test_rom.rs `machine` (`lir.scenes[lir.start]`): pass the folder.

## 2026-11-26 — A background tile id's data is not at `$8000 + 16 × id`

Since leaf `Nl77o3` the ROM runs LCDC bit 4 clear: background ids 0 to 127 lie at `$9000`, 128 to 255 at `$8800`, and objects keep `$8000–$87FF` (06 Revision 1927). A test or tool that pokes or reads a glyph, tileset or canvas tile at `0x8000 + 16 × id` reads an object's tile or nothing, and reads as "the ROM draws blank" (window_screens.rs, banks.rs and five more did). Use `ldh_ir::lir::background_address` (`background_runs` for a range, which splits at 127|128) or ldh-oracle's `read_background_tiles`; `object_address` is the `$8000`-based one.

## 2026-11-26 — The ROM's cost is a thousand M-cycles a drawn cell, and a Stage tileset has 230 tiles, not 256

`ldh measure` on the music app: a `put` with its cell's arithmetic costs about 1,000 M-cycles (a frame is 17,556; `*` is a 250 M-cycle call, so write `<<`; a `let` table read is a `FarRead` in a banked game; a record's `a[i].b[j]` is `MulU16` calls), and the app's own tick, with no drawing, already takes two frames (150 ticks in 300 frames: read the `ticks` word at the address `ldh build`'s `.layout.json` gives, 300 frames apart, with `gbcli run --read`). So the drawing is event-driven (fixtures/band/draw.ldh) and `ldh measure` is the way to see where a tick goes. Separately, the lowering numbers the program's glyphs with the background tiles, from tile 1: Options' `text` is 25 glyphs, so Stage's tileset can hold 230, and a 231st tile is refused with "tiles past the 256 one background map indexes". And `ldh test`, `build` and `check` take the folder when the program has sibling files (`crates/ldh/tests/it/test_on_rom.rs` passes the folder); given `music.ldh` alone they stop on `stage is not declared`.

## 2026-11-26 — rule: delegation.md's snapshot step reverts work when main moved

delegation.md ▸ Workflow step 7 (snapshot the worktree with `commit-tree … -p HEAD`, then `git merge --squash`) reverts other agents' work when main moved after the agent's worktree was cut: the snapshot's tree is the agent's old base plus its change, so parenting it on the new HEAD makes the squash look like it undoes everything committed since (2026-11-26: it reverted two hold-A commits, caught only because a later agent restored them). Parent the snapshot on the agent's own base (`git -C <worktree> merge-base HEAD main`, or the base it reports) and apply `git diff <base> <snapshot>` to main, or merge the snapshot with that base; check `git diff --stat HEAD` for files the agent never touched before committing.

## 2026-11-27 — A `settile` of a `ram` map is lowered only from code its own scene runs

`ldh build` refuses "the backend does not lower a `settile` of `ram` map `chmap` from code that can run in scene `Flair`": a proc that dispatches on a variable to three scenes' maps (`match screen { 1 => pick_cell(..), 2 => flair_cell(..) }`) is reachable from each scene's tick, so every scene needs its own paint proc (fixtures/band/screens.ldh `paint_pick`, `paint_flair`, `paint_options`), and `ldh run` and `ldh test` accept the dispatching one, so the interpreter does not find it. Also: a tileset or map named like a var is D-MEMBER-TWICE (`fl` was draw.ldh's), and once tilesets total more than 255 tiles a `goto X seamless` at power-on streams X's tileset, 33 ticks for Stage's 229, so a test that presses a button at tick 10 meets `loading` (`Begin` takes a plain `goto` now).

## 2026-11-27 — A tall Pixelify glyph that reads as another letter may be center sampling, not a decoder bug

The music app's names sheets drew B as G and H as N (leaf ShlMyH). The TrueType decoder (glyf, gvar) was right: every glyph matches woodcase's own render at 112 px to within 2 px. Pixelify at 14 and 16 px is off its own pixel grid, so sampling only a pixel's center falls inside a 0.5 px notch or bridges a 0.7 px gap; `music_fonts.py` (in the stuffieshuffle repo since 2026-11-30) now samples the names' pixel area (`AREA`). Check geometry at a large size against `woodcase shot` of a one-glyph .umbra before blaming a decoder.
## 2026-11-27 — The music app's empty default song hides most of the tick: a song with notes costs 3k to 14k more

`ldh build` of the music app plays the default song, which has no notes, so `rom_ticks.py ticks` there reads a floor of 10.5k M a tick (no drawing at all); with notes in all four rows the same ROM with drawing off runs 13k a tick, and a tick that starts two or three notes at once 22k to 25k (`sequencer.carry`/`settle`/`begin`, `singing`, a `DivU16` a tick), over the 17,556 frame before a single cell is drawn. A tempo or budget measured only on the default song is optimistic: build a copy whose `defaults()` sets notes (leaf phzzlw's scratch variants did, `steps[k].note`/`.len` for each creature) and measure that too. draw.ldh's `CALM_WRITES` is by how many `tracks[i].note` are nonzero for this reason.

## 2026-11-27 — A `while … max N` counts every pass, and a bool cast in a sum costs about 60 M

A loop that picks the next row or column and then draws its cells counts both as passes: draw.ldh's `paint_columns` first ran with `max 17` (16 cells and a pick) and stopped at tick 6 with `LoopBound`; give it room for the picks too. And `(held.a as u8) + ((held.b as u8) << 1) + …` over eight buttons cost 720 M a tick as `watch`'s first lines, where eight `if held.x { down += k }` cost 340: the compiler passes a cast through hT0 temporaries, a branch is a load and a jump.

## 2026-11-27 — music_sound_rom's mutant copied a fixed list of the app's files

`prerelease_a_rom_that_writes_another_envelope_diverges_at_the_first_such_write` copied `draw.ldh` and `ui.ldh` into its mutant folder and so failed with "solo is not declared" since the screens commit added screens.ldh, pick.ldh, flair.ldh and opts.ldh; it lists them now. A folder-wide program is built from every `.ldh` in it, so a test that copies a game's files by name goes stale with each file the game gains.

## 2026-11-27 — Tests that need gbcli skip silently in a worktree unless LDH_GBCLI is set

`support::gbcli()` walks up from the crate to find the sibling gbcli, which a worktree outside `/Users/ben/git/` never reaches, and `example_games()` then returns an empty list: the ROM tests, `measure_display_off`'s pinned figures, the oracle smokes and every example-game corpus test (`emitted_asm_hashes`, `sm83_corpus`, `opt_effects_examples`) pass having checked nothing. Every brief for an agent in a worktree sets `LDH_GBCLI=/opt/homebrew/bin/gbcli` on every `cargo test` and on `scripts/hooks/pre-commit`; an agent that changes codegen without it lands pinned figures that fail only on main.

## 2026-11-27 — Re-freezing the emitted-asm hashes needs both LDH_GBCLI and LDH_FREEZE_ASM_HASHES

`crates/ldh/tests/it/data/emitted-asm-hashes.txt` covers the example games only when gbcli is found; with `LDH_FREEZE_ASM_HASHES` set but no `LDH_GBCLI`, the re-freeze silently leaves the example games out of the file. Its value is the path it writes, not a flag: `LDH_FREEZE_ASM_HASHES=1` writes a file named `1` in `crates/ldh/` and leaves the data file as it was; pass the data file's absolute path. Any change to a runtime `.asm` an example embeds (stream.asm, maps.asm) moves their hashes, not only `measure_display_off`'s pins.

## 2026-11-27 — An ldh-opt step that moves frame stores is checked against the frame bytes private before it

effects.rs computes `Private` from the program before each step, so a step that both drops an `Addr` (making a frame's bytes private) and moves stores to those bytes reads as a dropped effect (haiku-platformer, leaf U5nNAn): run such a rewrite as a step of its own after forwarding (lib.rs ▸ `Stage::Results`). Separately, a routine every call of which `inline` expanded still sits in `Program::routines`, naming its frame and its callers' locals, until `drop_uncalled` at the very end: a whole-program check of who names a byte must skip routines no running code calls (results.rs ▸ `Graph::runs`). And `emitted_asm_hashes` stops at the first moved hash: freeze to a scratch path and diff it to see them all.

## 2026-11-27 — rule: "one fresh reviewer per surface" fans out too wide

Session 94 read review.md ▸ How as one reviewer agent per surface and dispatched five for five step-4 commits; Ben asked to gang reviews up where possible. Pack related surfaces (one crate, one pass pipeline) into one reviewer up to its context budget, as delegation.md packs builders; the shared rule could say a surface is a reviewer's scope, not a headcount.

## 2026-11-27 — A column-0 label with a comment is one word of sm83's `Kind::Label`

The runtime writes some local labels with no colon and a comment on the line (`.u8at   ; DE = the byte`, textstore.asm). sm83's parser keeps such a line Opaque, and `kind()` reads it as `Kind::Label` named by the whole trimmed line, comment and all, so a name lookup of `.u8at` misses it and a jump to it reads as a way out of the section. crates/ldh/tests/it/temps_contract/check.rs ▸ `label_name` takes the first word. The tracker leaves runtime sections alone, so only whole-text readers meet it.

## 2026-11-28 — A lag-frame test can hide two causes that meet in the middle

Pacing the kernel's part stream (a sound-tick gate and a one-tile cap in a scratch build) took
the music app's row test from 36 lag frames to 8; forcing the app's `draw_budget` to 0 with the
same stream took it to 0. The app's drawing spends the slack the sequencer leaves, and the
kernel's stream spends the same slack, so removing either alone leaves the other's frames.
Measure a lag test three ways before attributing it: stream off, drawing off, both. See
[2026-11-28-part-stream-and-the-frame.md](2026-11-28-part-stream-and-the-frame.md).

## 2026-11-27 — A shorter tick can flip which frame an oracle probe compares

ldh-oracle helpers that stop the ROM at a tick and then read "the next whole frame" decide from where the stop landed (raster_rom.rs ▸ lines_differ): a compiler change that only shortens a tick moved rv187's stop from line 0's drawing into its object scan and the probe compared the frame before, which a bisect then blamed on step 4.5's jump rewrites (leaf VTEF3Z). Before blaming a codegen commit for a raster or frame divergence, dump gbcli's raster timeline with the change on and off: identical drawn frames mean the probe, not the ROM. Timing-shift probes and the screenshot drain rule: leaf LNiXGK.

## 2026-11-28 — rule: the Write and Edit tools resolve relative paths against the session's directory, not the worktree

A subagent's shell calls reset their cwd, so every path there is absolute or `git -C <worktree>`; the file tools are the exception that bites: `Write` and `Edit` with a relative path wrote and edited files in the session's main checkout while the same paths in a `cd <worktree> &&` shell call hit the worktree. Use an absolute worktree path in every `Write`/`Edit` too, and check `git -C <main> status` after the first writes. Recovering is `git -C <main> restore -- <the files>` plus deleting the new ones, never a reset, since other agents write there.

## 2026-11-28 — The music app's CAST order is pinned by cast_s15, not only by the app

Moving a creature between families in `music.ldh`'s `CAST` fails `crates/ldh-std/tests/it/cast_s15.rs`, which zipped the fifteen `Inst`s against `fixtures/roms/s15/cast.asm` by position; the brief for the move (leaf FBe6ZI) named the roster tests in `assets_parts.rs` and `parts_banks.rs` but not this one. Match the two by creature name (the asm's trailing comment) and exempt a creature whose sound postdates S15, as Breadcat's drums kit does (05 Revision 1945); the fixture's comment still said Ketchup until the name match needed it.

## 2026-11-29 — a gbcli session name is global, so a test's fixed name collides across checkouts

`banks::a_banked_games_tileset_is_in_a_bank_and_loaded_at_power_on` names the session `banked-tiles`; after a hook run in a worktree, the same test in the main checkout fails with `bad_request: session "banked-tiles" runs <worktree>/target/tmp/...g.gb, not <main>/target/tmp/...g.gb`. The named session outlives the folder that made it. Fix: `gbcli sessions rm <name> --dir <the checkout's folder>` and rerun; a test that names a session from two checkouts needs its own per-checkout name to be safe (file it as a leaf if it recurs).

## 2026-11-29 — The music app's scene order is its ROM, so its scenes are one file

Splitting `music.ldh`'s scenes into files named for their scenes renumbers them, because a folder's sources are read sorted (`ldh-check/src/sources.rs`) and a scene's declaration order is its index in the ROM: the build still ran, but the ROM's hash moved. Keep Stage, Chooser, Flair, Options and Begin in `scenes.ldh` in that order, with each file's own `use` lines (imports are per file) (confirmed 2026-11-29, leaf `q0fn4I`).

## 2026-11-29 — The music app's Stage tileset crosses its bank at 246 tiles, not the 247 budget

The Stage scene's 256 background ids less the 9 the tileset starts at allow 247 app tiles, but a tileset of 246 crosses into a ROMX bank and puts ROM0's plan 4 bytes over 16,384: 245 links at 16,124 and 244 at 16,123, while 246 refuses with D-ROM-OVERFLOW. Read `ldh budget --rom` before spending Stage's last tiles. (confirmed 2026-11-29, leaf `0XQYsM`)

## 2026-11-29 — bank 0's plan leaves 21 bytes, not the linked figure's 261

`ldh budget --rom` prints the *linked* bank 0 (the music app: 16,123 of 16,384), but the planner refuses at a plan of 16,128: it adds a fixed 256-byte headroom (`ldh-gb banks.rs ▸ ROM0_HEADROOM`) over its estimated content and alignment. The music app's test build had 21 bytes of plan room under the headroom, so ~100 bytes of new ROM0 code (the banked save routines, ~120 here) refuse both `ldh budget` and `ldh test --on both` even though the linked ROM0 would sit at ~16,250 and fit. Before adding ROM0 code, read the *over* figure from a failing build, not the linked bytes from a passing one. (confirmed 2026-11-29, leaf `EMRlIt`)

## 2026-12-04 — woodcase draws a `connection` only at the document root

A connection nested in a frame stores and reads back fine, but the renderer skips it: `woodcase shot` shows no arrow. Add connections as root-level nodes (siblings of the artboard); they still follow the endpoints' nodes and anchors.
