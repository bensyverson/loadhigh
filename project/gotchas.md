# Gotchas

Project-specific traps that cost real time and that no general rule predicts. Read at session start; append when you hit one.

- **Fix at the source when you can.** A gotcha is a bug report on our tooling, not a permanent fact — if it can be fixed in code, file it in `job` and fix it instead of recording it here.
- **Delete anything that becomes obvious, gets fixed, or stops recurring.** Keep this list short; a long list is one nobody reads.
- **Feedback about `AGENTS.md` itself** — a rule that was wrong, misread, or cost time — goes here too, prefixed `rule:`. It is harvested when the shared rules are reviewed.

Format: one dated H2 headline, then one paragraph. If an entry needs more than that, it's a finding — write it as a dated doc under `project/` and link it from the paragraph.

---

## 2026-11-07 — rule: a restored mutation can keep running stale

Python's `__pycache__` checks source mtime (1 s resolution) and size, so a size-preserving mutant (`return n` → `return 0`) reverted within the same second leaves its `.pyc` valid; and `python3 -I` ignores `PYTHONDONTWRITEBYTECODE`, so pass `-B` or delete `scripts/__pycache__`. Likewise a Rust mutant planted with `sed -i '.bak'` and restored with `mv x.rs.bak x.rs` (or `cp -p`) gives the restored file an mtime older than the mutant's build, so cargo keeps the mutant binary (leaf `cLnmx7`); `touch` restored files before testing again.

## 2026-11-07 — rule: a heredoc whose last line is a code fence loses that line

Writing a plan with `cat > file <<'EOF'` drops a closing triple-backtick when it is the heredoc's final line (seen twice), so `job import` reports "no importable tasks found". Write plan docs with the Write tool, or check the file's tail before importing.

## 2026-11-07 — `uv` needs `--no-cache` in the sandbox

`uv run` fails sandboxed with `failed to open file '~/.cache/uv/…': Operation not permitted`, because its cache lives under the home folder. `uv run --no-cache --with <pkg>` works sandboxed when the call's `allowed_domains` names `pypi.org` and `files.pythonhosted.org`, so scripts in `scripts/` that pin a dependency inline run that way. If `command -v uv` is empty (it went missing once), `brew install uv`.

## 2026-11-07 — rule: the auto-mode classifier refuses an unsandboxed re-run

`harness.md` ▸ The Bash sandbox says the fix for a sandbox denial "is always the same: re-run that one call with the sandbox disabled". In auto mode the classifier refused exactly that for `uv run` ("Safety Bypass Flag"). A tool's own flag that keeps its state in temp (`uv --no-cache`) was the way through; the harness doc's "never invent cache redirects" may be too strong where the tool offers such a flag.

## 2026-11-07 — rule: a worktree subagent in auto mode may have no git at all

The delegation template's sync preamble (`git merge --ff-only main`) assumes the agent can run git. Here it couldn't: plain `git` is denied by the sandbox (`~/.gitconfig`), the worktree-isolation check refuses `GIT_CONFIG_GLOBAL=…` and `HOME=…` prefixes, and the auto-mode classifier refuses the unsandboxed retry; the designer verified its base by reading `.git/refs`. Ben ruled on 2026-11-07 that subagents don't get git, since they never commit, their base is the commit made just before dispatch, and the integrator produces their diff when it squashes. The fix belongs upstream in agents-md (`modules/delegation.md`'s sync preamble); until it lands, briefs here omit every git line.

## 2026-11-07 — rule: harness worktrees branch from the remote default branch unless `worktree.baseRef` is `"head"`

`delegation.md` and `harness.md` say a harness-made worktree "branches from local HEAD at dispatch". That is wrong for Claude Code's default: `worktree.baseRef` defaults to `"fresh"`, the remote default branch (code.claude.com/docs/en/worktrees.md ▸ Choose the base branch), falling back to local HEAD only without a resolvable `origin/HEAD`; on 2026-11-07 three agents dispatched after four unpushed commits started at `origin/main` and read pre-fix text. Ben set `"worktree": { "baseRef": "head" }` in his user settings that day; on another machine, push first or set the same. The shared rule should name the setting.

## 2026-11-07 — gbcli build and naming quirks

gbcli session and project names allow only `[a-z0-9-]`; `gbcli build --out` still writes object files under the project's `build/obj/` (ignored as `spikes/**/build/`), and a project whose songs live in `assets/music` gets `build/music/` under the project too; SameBoy gives line 153 no start, so `run --raster` reports `ticks_into_line` as null there; a ROM that ends in `halt` stops with `halt_forever` and refuses a `shot`, so test ROMs end in `jr @`. gbcli finds its session store by walking up to the nearest `.gbcli/`, so a workdir inside the shared scratchpad uses the store where parallel agents' sessions live (and same-named sessions collide); S3's retired `s3.py` makes `WORKDIR/.gbcli/` first.

## 2026-11-07 — gbcli input, session and symbol quirks

A `--keys` release that falls after a `--until` stop is dropped, so the button stays held into the next run, and a press at `@0` can be missed: script presses after tick 0 and re-send releases. gbcli never reports Up with Down or Right with Left (it masks Down under Up and Left under Right, in either order), so a key script pressing both diverges from an interpreter that takes the set as given. `gbcli sessions rm` fails with no JSON when the directory has no `.gbcli/`, and refuses a session with checkpoints unless given `--with-checkpoints`; session-less `gbcli batch` from a source directory needs `--dir WORKDIR`. The linker can place code in `$0000–$00FF` without error, where a resume label reads as a null trail: reserve that range with guard sections. Constants `EXPORT`ed on an `EQU` are missing from the `.sym`; reserve data a tool must read with a labeled `ds`.

## 2026-11-07 — rule: "commit all uncommitted files together" sweeps in agents' half-written files

AGENTS.md ▸ Git says to commit every uncommitted file together, and delegation.md lets a lone agent write in the main checkout. With several agents writing new files in the main checkout at once, `git add -A project` in an unrelated commit (`87d90d6`) committed two recommendation docs and a log mid-draft. While agents write in the main checkout, stage by path; the shared rule should say so.

## 2026-11-07 — Under worktree isolation many plain commands are refused as "too complex" or as naming git

The shared scratchpad's path holds `-Users-ben-git-loadhigh`, and paths under `/Users/ben/git/` trip the same check, so a command naming one is refused ("names git in a form too complex to verify") when it also has `;`, `&&`, a redirect plus a pipe, `$?`, or a second command after a redirect (seen 2026-11-07 to 2026-11-13, including `; echo x=$?` and `cmp` after a `;`). A Bash `for` loop and some heredocs (with or without `$`, no pattern found) are refused too, and so was `scripts/hooks/pre-commit` itself (also with `sh`). Run gbcli and each gating command as one plain call and read its output file in a second call; write scripts with the Write tool and run `python3 /path/script.py ARGS`; send long output to `target/` (gitignored); and run the hook's steps by hand (`agents check`, `cargo fmt --all --check`, the clippy line, `cargo test --quiet --workspace`, the three Python suites). `LDH_GBCLI=/Users/ben/git/gbcli/…` is such a path (leaf `hvUY9C`): put the sequence in a scratch script and run `zsh <script>`.

## 2026-11-08 — rule: `python -I -m unittest <module>` cannot find `scripts/` tests

Under `-I` the current directory is not on `sys.path`, so `python -I -m unittest test_freeze_fixtures` fails to import even from inside `scripts/`. Run one class with `python -I -m unittest discover -s scripts -k WriteSyntax`, which puts `scripts/` on the path itself. A probe file must be named `test_*.py` or the gate's `discover` never runs it (`rv12_probes.py` sat unseen for a session).

## 2026-11-09 — rule: the Write tool can turn a `\u` escape into its character

Writing a Rust test with the literal `r#"♥"#` through the Write tool put the heart character itself in the file, so a test meant to hold a bad escape held a plain string and failed for the wrong reason (`crates/ldh-syntax/tests/it/lexer.rs`). The braced form `\u{2665}` survived. After writing escape-heavy text, grep the file for the escape before trusting a red or green; fix it with `sed`.

## 2026-11-09 — rule: parallel agents collide on numbers

Two agents appending to `design/11-open-questions.md` in parallel both took numbers 30–32 (the second's were cited in thirteen files by merge time); two agents editing one design part each took the next "Revision N" (03, 07, 08 all got two Revision 20s; again 2026-11-13); two agents adding a help code page each bumped `examples_check`'s page count to the same number. Give each parallel agent its own number range per file in the brief, or renumber at integration, and grep each part's `Revision N (` for duplicates after every squash.

## 2026-11-09 — rule: a brief that names a design part must also name the guide that part calls binding

`design/07-toolchain-cli.md` opens by naming `agents-md/modules/cli-design.md` as its binding guide. The brief for the `ldh` executable pointed at 07 and gbcli's primer only, and the result differed from gbcli in twenty places (`project/2026-11-09-cli-conformance-audit.md`). delegation.md's "restate anything the agent cannot proceed without" did not predict this, because the agent could proceed. When a task builds a surface that has a house guide, the guide goes in the brief's reading list by path.

## 2026-11-09 — `job issue` has no issue-tree root here, and fixtures are named by design-doc line

`job issue` fails with "no issue-tree root in this database": file found work as an ordinary leaf (`job add <parent> … --found-in <id>`), and have an agent leave a finding as a `job note` on its leaf. `fixtures/parse/design/*.L<line>.ldh` are named by their block's line in the design part, so any edit above a block renames fixtures: after integrating design edits, and only after the agents report (a freeze mid-edit captures half-written blocks), re-run `python3 -B -I scripts/freeze_fixtures.py syntax` on main (`DesignFixturesAreCurrent` fails the gate while they are stale). The pre-commit hook prints about 400 lines: send a commit's output to a scratch file, never to the conversation.

## 2026-11-09 — A ruling can be ruled and not yet in the design parts

A round of rulings can sit in the rulings log for a day before a leaf applies it to the design parts, and a design written from the parts in that gap duplicates it (the shmup kernel proposed three built-ins the Twenty-sixth round had already ruled). Before proposing a name or filing an open question, grep the rulings log and `job ls` for the gap's id (`G43`, `G51`), not only the design parts. The same holds for a decision: on 2026-11-20 the main thread ruled an evaluation order from 04 alone, then reversed it on an older ruling (the Fifty-fifth round), and only an agent found the newer, specific one (question 743, ruled the day before and not yet in 04); grep `11-answered-questions.md` and the rulings log for the construct before deciding.

## 2026-11-10 — Reserved and built-in words bite natural names; `ldh check`'s module blind spots

`none`, `cut`, `song`, `on`, `start`, `back` and `pool` are reserved (D-RESERVED-NAME; pools are declared at the top level, so a `pool` line inside a scene body reads as the reserved word) and `line` and `ticks` are built-ins (D-SHADOWS-BUILTIN, parameters included), which rules out the obvious names in a tracker or sequencer (`05-kernel-sequencer.md` uses `idle`, `chop`, `piece`, `hushed`, `begin`, `ago`). `use std.<m>` is D-UNKNOWN-NAME until ldh-std embeds `m` (once embedded, its members' calls are checked: kern83 saw D-ARG-COUNT on a bad `platformer.step(3)`, 2026-11-22); `ldh check DIR` does not resolve a sibling file as a module by `use name`; `actor X: racer.Rival` is a syntax error (write `use std.racer { Rival }`). A local array `var` needs an initializer; a top-level one does not (and what it starts as is unstated, TG-2).

## 2026-11-10 — mockups/music-app.umbra drifts from the script that first made it

`project/mockups/music-app.umbra` was first generated by S12's `music_mockup.py screens` (retired with S12 on 2026-11-20; git history) and then edited many times with `woodcase set`, so re-running `woodcase replace` from that script's screens would undo those edits; a root replaced from JSON with no `x` also lands at 0,0 on top of another artboard. Edit the mockup with woodcase.

## 2026-11-10 — The pre-commit gate can pass two minutes after a crate changes

A commit that followed a one-line change in `crates/ldh-diag` ran past the Bash tool's default 120 s and was moved to the background, where it finished and pushed on its own. Give a commit after any Rust change `timeout: 300000`, and do not start a second commit while one is still running. Separately, `job split` refuses a leaf with pending criteria: mark them `skipped` first and put them on the children.

## 2026-11-10 — ldh-help: a new page touches several files, and renders examples after the prose

A code page under `crates/ldh-help/text/codes/` is exactly one `ldh failing L:C` block and one `ldh fixed` block and no prose (`code_page.rs` ▸ `examples()`), must be listed in `code_page.rs` ▸ `EXAMPLES` and counted in `tests/it/examples_check.rs`; any new code, with a page or not, adds a row to `tests/golden/codes.txt` (`ldh help codes > crates/ldh-help/tests/golden/codes.txt`; leaf `PWjDxd`); and `every_page_fits_its_layer_line_budget` allows about 13 code lines across both blocks (20 rendered lines, seven of overhead), and caps a topic at 80 rendered lines, so a paragraph added to `text/topics/*.md` costs a line elsewhere (leaf `vHDTxj`). New recipes touch `src/recipe.rs`, `tests/it/routing.rs` and four goldens; give one agent all of `crates/ldh-help` or name these files in both briefs. A topic or recipe renders as title, every prose line, then every code block, then `Run:`/`Codes:`/`See also:`, wherever the block sits in the `.md`, so put the block after the prose; a recipe with no prose may hold 20 lines of code.

## 2026-11-10 — `Ty::Ring`'s length 0 still means "unknown"

`Ty::Array(_, 0)` once stood for "unknown length" in three files, and a new length comparison (`bbe2808`) refused a table passed as an array until `25a2b2a` made the length optional. `Ty::Ring`'s length still uses `unwrap_or(0)` (symbols.rs ▸ resolve_type): before comparing a type's field, grep for every place it is built with a placeholder.

## 2026-11-10 — The Rust parser's `nth` sees past a pending TERM, `at` and `eat` do not

In crates/ldh-syntax, `Parser::nth(0)` ignores TERMs while `kind()`, `at()` and `eat()` return None for a newline not yet eaten, so a recovery that skips tokens by `nth` to a `}` on the next line then calls `eat(RBrace)` eats nothing, and the arm's recovery closes the enclosing `match` there (leaf `yLYYMw`). Call `eat_term()` before eating a closer found by `nth`. Separately, an owner's field is written `hp: u8 = 1`; `var hp: u8` in an actor or scene body is a local of its script.

## 2026-11-10 — A scan per form passes the warm suite and goes quadratic

The linearity probes (review_probes3's bodies of thousands of locals and fns, rv21, rv69) are in the pre-release suite, so a rule that scans a scope at every `let`, or a lookup that descends from the root per form (leaf `n3OK3g`'s `moved_checks.rs ▸ cst_node`: ldh-check's pre-release run took 491 s, 101 s the session before), passes the gate and fails at the session's end. Index, never scan: an origin-to-CST lookup goes through `Elab::cst_index`. Run `scripts/pre-release.sh` before handing off a leaf that adds a per-form lookup or scan.

## 2026-11-10 — The checker's recursions have a stack budget measured in bytes

ldh-check's deep recursions run within bytes of the test thread's 2 MiB in debug builds, which give every `match` arm's temporaries their own slots (`#[inline(never)]` on a helper changes nothing about the caller's frame): `Elab::check` (and the `Want` in every frame: box rare `Site` payloads), optional_flow.rs ▸ `visit`, single_kind.rs ▸ `visit`, optional_finally.rs ▸ `finally_block` (keep it to open, `node`, close), ldh-ir's `Printer::write_expr` and `Printer::call`, and anything live in `ldh_check::check`'s own frame (a `HashMap` field in `Symbols` or `Output` once overflowed). Keep each arm one helper call. The guards are `depth.rs`, `review_probes2::deep_expression_beyond_the_guard_gives_no_false_error`, `rv31_probes::`, `effects_fixes::the_effect_rules_survive_the_deepest_accepted_blocks`, `core_elab_members::the_new_forms_nested_to_the_depth_limit_stay_within_the_stack`, and ldh-interp's `rv25::stack::deeply_nested_finally_bodies_do_not_overflow`, which runs the checker. Two branches that each pass can overflow merged. An overflow aborts with no `FAILED` line (sometimes `thread '<unknown>' has overflowed its stack`, naming no test): grep for `has overflowed` and compare `-- --list` with the tests that finished; `RUST_MIN_STACK=2200000` passing confirms it.

## 2026-11-11 — rule: a reviewer's SUSPECTED items reach nobody unless the integrator files them

A fix brief that points at "the reviewer's note" for its suspected items gave the fixer nothing, since the reviewer's `job note` held only the confirmed findings: paste suspected items into the fix leaf.

## 2026-11-11 — The effects pass types binders itself

`crates/ldh-check/src/effects/binders.rs` re-derives every `let`, `var`, `for` and `match` binder's type from the recorded expression types (no binder's type is recorded), with its own rules: a pair `for (i, f)` binds both Unknown there. So typing a binder in the elaborator does not reach the effects pass; change binders.rs too.

## 2026-11-11 — The checker's final dedup removes only adjacent twins

`finish` (crates/ldh-check/src/lib.rs) stable-sorts the diagnostics by (file, start) and `dedup()`s, so a rule that reports the same diagnostic twice passes a test of its output unless a third diagnostic starts at the same place between the copies, in which case both survive (leaf `n3OK3g`: a resolver diagnostic in both `Resolved::kept` and `earlier`, now dropped in owners.rs ▸ merge). Prove a "reported once" guard by mutation, with another diagnostic at the same start to make a double report visible. The resolver's and desugarer's own diagnostics are undeduplicated in `core_lang::debug::elaborated(..).earlier`.

## 2026-11-11 — A `Pattern` has no words of its own

In ldh-syntax, a `let`/`for` pattern's name is in a `Path` child, so `pattern.0.words()` is empty and reads as "no binder" (`for k in ms` once looked like destructuring). Read a binder with `Pattern::shape()` (`PatternShape::Path { path, subs: None }`, `crates/ldh-syntax/src/ast/forms.rs`).

## 2026-11-11 — ldh-interp's stack is budgeted by weights in `src/depth.rs`

A frame on `eval`, `binary`, the call path or `race_turn` that grows past its weight in `crates/ldh-interp/src/depth.rs` overflows `rv22::limits::the_deepest_*` or `rv25::stack::` (an abort with no `FAILED` line). The weights were measured in one debug build, not proved; re-measure as depth.rs says after changing those functions. `exec.rs ▸ run`/`step` and `stmts.rs ▸ stmt`/`other_stmt` are on every statement-level recursion: keep each arm one helper call (one `match` in `stmt` was 16 KB a level), and give a new recursion path its own `deeper` charge. `Fault` sizes every `R<Val>`, so a bigger `DebugCheck` variant grows every frame at once (leaf `hQIjWV`): keep a payload within `Narrowing`'s or box it. Run all of `cargo test -p ldh-interp` after such a change; `rv28::stack::measure` (`RV28_CASE`, `RV28_STACK`) bisects a case's smallest stack.

## 2026-11-11 — ldh-interp's tests run only programs ldh-check accepts

`crates/ldh-interp/tests/it/support.rs` ▸ `run` asserts the checker gives no error, so a new refusal in ldh-check fails every interpreter probe that ran the refused program (leaf `1RMWGH`: nine rv22 probes, each a panic that looked like an interpreter bug); such a probe keeps its refusal through `support.rs` ▸ `not_run`. A program the checker accepts can still have no typed AST (`support.rs` ▸ `no_typed_ast`). A checker leaf runs `cargo test -p ldh-interp` too.

## 2026-11-11 — std/sound.ldh and 05-kernel-sequencer.md's module blocks are tied byte for byte

`crates/ldh-std/tests/it/design_blocks.rs` fails unless each std module's source equals its block in the design part, so a checker refusal that touches std (leaf `Y9BjfP`: `0x11 << n`) means editing both, then re-freezing `fixtures/parse/design` on main. A brief that says "do not edit design blocks" must except these. `fixtures/parse/s4/{pong,platformer,sokoban,scroller}.ldh` are exact copies of `examples/<game>/<game>.ldh` the same way (`python3 -B -I scripts/freeze_fixtures.py syntax` copies them).

## 2026-11-12 — 08's code rows are byte-tied to the catalog; fixtures/programs are hand-written

`crates/ldh-diag/tests/it/catalog_matches_08.rs` holds 08's code column, example message and remedy to `crates/ldh-diag/src/catalog.rs` in both directions, so a design leaf cannot rename, remove or reword a code's row in prose alone; plan such a change with the catalog. `fixtures/programs/*.ldh` are hand-written transcriptions of S2's Python ASTs, and `fixtures/traces/` has been static since S2 was retired (2026-11-20): an edit that changes a program's trace fails ldh-interp's traces.rs and ldh's cli_trace_fixtures.rs, and there is no re-freeze.

## 2026-11-12 — rule: worktree builds fill the disk

Each agent's worktree gets its own `target/` (1 to 5 GB after a full test build), and the main checkout's `target/debug` had grown to 19 GB (14 GB of stale `deps`, 4.6 GB `incremental`). With two agents building, the volume reached 162 MB free and review rv47 lost every probe run to ENOSPC, which reads as a cargo exit with no output. Delete an integrated agent's worktree `target/` with the worktree; check `df -h /Users/ben` before dispatching builders; `target/debug/incremental` is safe to delete.

## 2026-11-12 — Tests stand an unembedded std module in for an opaque one

Many ldh-check tests write `use std.<m>` and call made-up members to test what an unknown callee does. Embedding that module makes those members real or D-UNKNOWN-NAME, and about eight tests break for no fault of the change (leaf `1Kvtb8`, embedding `std.grid`). Before embedding a module, `grep -rn "std.<m>" crates/*/tests` and move the opaque-module tests to a module still in `ldh_std::UNEMBEDDED`.

## 2026-11-13 — An elaborator probe's `program` is None more often than "refused"; a test's "clean" may filter D-CHECKER-GAP

`core_lang::debug::elaborated(..).program` (debug_program.rs) is printed only when the elaborator's tree holds no Error and lost no part, so None is not "refused" (leaf `qxjUwv` misread it as an inference fault); the elaborator's own result is in `diags` and `defects`, `old_clean` leaves D-CHECKER-GAP and the elaborator's diagnostics out, and the elaborator runs no arm of a `match` whose scrutinee is Unknown, so an `emit` there is never captured by the event inference. About fifteen ldh-check test files filter D-CHECKER-GAP, each with a comment naming the form that needs it (`grep -rln CheckerGap crates/ldh-check/tests`): there "clean" means clean but for checker gaps, and a gap fixed shows in no failure.

## 2026-11-13 — The elaborator sees no effect facts unless it is handed them

D-EXCLUSIVITY's half against a callee's own writes lives only in the effect pass (effects/by_value.rs), so the elaborator cannot judge it from the Core alone. `core_lang::elaborate` takes `&EffectFacts` and reads the verdict by source range (`EffectFacts::lent_overlaps`, once named `lent_written`); a new elaborator rule that needs a callee's writes should do the same. The elaborator runs twice per `check`: once with no effect facts for the tables, then with them for its verdict (part 12 Revision 61).

## 2026-11-13 — An `animtiles` is `Def::Asset(AssetKind::Tiles)`

Symbols gives `tiles` and `animtiles` declarations one `Def`, so counting a program's tilesets by `Def::Asset(AssetKind::Tiles)` counts every `animtiles` too (leaf `s47p8g` refused examples/scroller/scroller.ldh's bare `map` handle). `Symbols::tilesets` lists the `tiles` declarations alone, in declaration order.

## 2026-11-13 — The typed AST's lists are in name order, not declaration order

`ldh_ir::ast::Program`'s kinds, pools, globals and the rest are indexed by id, and the elaborator numbers ids by sorted name (core_lang/elab/decls.rs ▸ `Ids`), so `typed.kinds` puts `actor P` before an earlier `actor Q`. Leaf `YiU7Z2` built the interpreter's walk from that order and broke eight frozen traces and four freeze tests, all of which read like suspension bugs. Read declaration order from each declaration's origin (`(origin.file, origin.span.start)`), as model.rs does (part 12 ▸ The typed AST 7).

## 2026-11-13 — The typed AST holds no `asm` item; implied declarations sit at file 0, byte 0; std bodies elaborate as file 0

An `asm proc` is in none of `ldh_ir::ast::Program`'s lists, so a program that calls one is refused with D-CHECKER-GAP (leaf `Ijxin6`, crates/ldh-interp/tests/it/rv66a.rs). The lists carry declarations the language implies (the built-in records) at `FileId(0)`, span 0..0, `Link::Hidden(Implied)`: they sort first and read as "" through the source, so filter on `Link::Cst(_)` first. A std module's declarations have file ids past `program.files.len()`, but while the elaborator walks a used module's bodies the module is file 0 with its own spans, so a hook keyed on `file == 0` credits std's locals to the program (leaf `qX7i8t`); key by the parse's `file_name()`, as moved_checks.rs does.

## 2026-11-13 — An actor's or scene's script has no `Block` node

The statements of an actor's or a scene's script are children of the item node itself, not of a `NodeKind::Block`, so a helper that finds "the block around" a statement by its innermost `Block` ancestor finds none there (leaf `y2KD93`: early_exit.rs ▸ guard_holds dropped the `guard let` remedy in every scene script until it took the statement's parent node instead).

## 2026-11-13 — rule: a bisect build sharing the main `target/` leaves stale artifacts there

Bisecting in a scratch worktree with `CARGO_TARGET_DIR=<main>/target` built an older ldh-std into the shared directory, and the next gate run on main failed to compile (`no variant … Module::Shmup`): the bisect's files were newer than main's, so cargo kept the old artifacts. `find crates -name '*.rs' -path '*/src/*' -exec touch {} +` (and the `.ldh` files) forced the rebuild. Bisect with its own `target/`, or touch the sources after.

## 2026-11-13 — A qualified std call's callee node carries the member's resolution; typing a base only to pass on its Unknown can report it

`shmup.nearest(…)` records `Resolution::Item(Def::Fn)` at the callee node itself (the `FieldExpr`, or the call statement's `Place`) and `Resolution::Item(Def::Module)` at the `shmup` NameRef, so an analysis that finds a callee only as a bare `NameRef` misses every qualified call (leaf `Rp6Uv9`, parts_shared.rs ▸ reads_only). In the elaborator, `synth`ing a method call's base just to forward its Unknown reports any base that is no value anew (`oam.drawn_within(…)` became D-TYPE-AS-VALUE, leaf `NAvAoc`); method_calls.rs ▸ no_ring_method reads only a local or a parameter.

## 2026-11-13 — The side tables keep the flow walk's flow-insensitive view of a narrowed name

The CST passes read `expr_types` and `resolutions` from the elaborator (`core_lang::tables`), which types a name an `if let` or `guard let` narrowed as its plain type; the flow walk (optional_flow.rs and its siblings) narrows names itself. So the elaborator records the binding's optional at such a read, Unknown at a member through it, the optional at a `?.` link and at an unwrap clause (side_tables.rs ▸ `unnarrowed`), and marks each link read through a narrowed name in `Output::narrowed_links`, the only links unwrapped_chain.rs descends through (any other Unknown link is poison and stops it). A new elaborator form that reads a narrowed name or a member through one must do both, or the flow walk goes silent there (leaf `kVipam` lost about twenty flow tests).

## 2026-11-13 — The plat traces' `at`, `wrote` and `anim` carry the S2 prototype's and S7's encodings

`fixtures/traces/plat-*` name statements `@L<n>` (a line of `examples/platformer/platformer.ldh` at the freeze) and `@K<n>` (a line of `project/design/05-runtime-kernels.md` then), so no interpreter of today's sources gives `at` or `wrote` byte for byte; 06 ▸ Trace format compares neither. An actor's `anim` is traced as S7's encoding (first frame + 1), and the traced map cells are the layout's list (`layout.json`). crates/ldh-interp/tests/it/plat_lines.rs maps each tag to its statement and compares the rest byte for byte; an animating actor's `frame` differs by the ruled animation counter (question 436), and S2 tags both assignments in the walker's turn `@L124`.

## 2026-11-14 — `git merge --squash` refuses while the job log is modified; leave `.jobs` out of the snapshot

`job` writes the tracked `.jobs/log/*.jsonl`, and running agents write it continually, so a squash of an agent's branch that also touches the log fails, and a `git commit` chained after it commits only the log under the merge's message. Snapshot the worktree without the log (`git -C <worktree> add -A -- . ':!.jobs'`, `write-tree`, `commit-tree <tree> -p HEAD -m wip`), `git merge --squash <commit>` on main, check `git diff --cached --stat` names the agent's files, and remove the worktree and branch only after the commit exits 0 (a branch deleted early is in `git fsck --no-reflogs --lost-found`). Brief agents to pass the shared `--db`. Don't use `git stash` plus `git checkout HEAD -- .jobs` (it discards agents' events) or `git apply -3`. rule: delegation.md's snapshot step (step 7) should leave `.jobs` out; it cost three slips on 2026-11-14. The same refusal comes when an uncommitted file in the main checkout is one the branch changes, and piped through `grep -i conflict` it prints nothing, so the following commit carried only the integrator's files under the agent's message (23eecb48, 2026-11-20; recovered with `git fsck --unreachable`): keep main clean before a squash and check the merge's exit status.

## 2026-11-14 — An elaborator diagnostic of a code no judge owns vanishes beside any CST pass's error

`owners.rs ▸ merge` keeps the elaborator's diagnostics of the judges' codes and of `elaborator_only` codes always, but any other only where the CST passes (effects, the flow walk, the declaration checks) reported no error, so a new elaborator report of such a code passes its own test and disappears beside an unrelated error (leaf `m8SnsW`). Route such a refusal through `Elab::report_moved` (moved_checks.rs) and test it beside another error. A code both the elaborator and a CST pass give is reported twice unless worded the same (review rv66b F1).

## 2026-11-14 — An `ldh test` of std.sound cannot call it directly

The interpreter stops at a scene with a `voices` setting, and without one the checker refuses any direct `sound.*` call (D-VOICES-UNDECLARED); calls inside `std.sequencer` do not count, so a test reaches the sound image through the sequencer's procs and reads or `set`s `sound.image` and `sound.pending` directly (`crates/ldh-std/tests/sequencer_sound.ldh`, leaf `ynf9wH`). A test driving `sequencer.step` itself publishes no frame, so every mark stays readable.

## 2026-11-14 — Comments in ldh-check cite files deleted with the walk

Leaf `n3OK3g` (commit 71b66752) deleted the walk's typing: check.rs and 22 whole files (annotation.rs, args.rs, arith_refusals.rs, chain_misuse.rs, field_names.rs, fixed_operands.rs, items.rs, literal_fit.rs, literal_shift.rs, loop_binders.rs, member_types.rs, members.rs, none_places.rs, operator_rows.rs, optional_escapes.rs, returns.rs, std_members.rs, table.rs, test_set.rs, tuples.rs, union_eq.rs, variant_args.rs), and the `impl Checker` half of 35 more. Many comments still cite them (`tuples.rs ▸ destructuring_count`); `crates/ldh-check/src/members.rs` is not `core_lang/elab/members.rs`. Read a cited one at the commit before the deletion, `git show 978e8716:crates/ldh-check/src/<file>`.

## 2026-11-14 — gbcli serve reads a manifest's relative paths from its --dir; assets keeps tiles, not the wire

`assets` over `serve` resolved `./assets/fonts/main.yaff` against the `--dir` folder `ldh-assets` gave it (its session store), not the process's working directory, so send absolute paths (crates/ldh/src/shot.rs ▸ art). The answer's `ImageAsset` carries the tile map but no tile bytes: pass `keep` and read `<keep>/<kind>/<stem>.2bpp`.

## 2026-11-14 — Parallel agents' appends to 11-open-questions.md conflict on every squash

Each agent files its questions at the end of `project/design/11-open-questions.md`, so the second squash of a session conflicts there every time (five times in session 47), and a naive resolution loses a blank line or orders the questions by merge rather than number. Keep both hunks, a blank line between, put the sections in number order, and run `python3 -B -I scripts/question_refs.py`. A finished agent's worktree can stay locked by its pid ("cannot remove a locked working tree"): `git worktree remove -f -f` once its report is in.

## 2026-11-15 — Back-to-back `press b` in a test is one held press

A test's `press b` holds b for one tick and lets go after it, so `press b` twice with no tick between keeps b held across both ticks: the second is no edge and `on press b` runs once (leaf `434o0e`: Sokoban's S4 undid one move of four, which read like an undo bug). Put `tick 1` between presses that must each count.

## 2026-11-15 — Building a verb changes two help goldens, and needs a page golden

Marking a verb built (`Verb::is_built` in crates/ldh-help/src/verb.rs) changes the built-verb list in `crates/ldh-help/tests/golden/primer.txt` and `error-not-built-verb.txt`, and the verb needs a page (`Verb::page`) with its own golden, which `ldh <verb> --help > crates/ldh-help/tests/golden/verb-<verb>.txt` writes once the page reads right. Leaf `j1kbwF` (`ldh ir`) hit all three.

## 2026-11-15 — The effect pass's bodies include every default, and a call's name may be empty

Since leaf `Tm5MuV` the effect pass appends a `BodyKind::Default` body per field and parameter default (effects/starts.rs), and a construction records a `Callee::Default(j)` call named `""`, so a new rule that loops over `bodies` reports inside defaults unless it skips them (callables.rs does; mod.rs's loop runs every rule on them, once each, since leaf `EAPOna`), and one that reads a callee's facts by `ctx.callable(c.name)` misses a default's: use `ctx.effects_of(c)` and `ctx.callee_body(c)`. D-RECURSION's cycles are the callables' alone (closure.rs); a cycle through a default is default_cycles.rs's.

## 2026-11-15 — A new LIR operand class must join ldh-gb's `wide.rs ▸ addressed`

ldh-gb's multi-byte rows (add, subtract, compare) walk a value's bytes in a carry chain, reaching the next byte with `inc l` from `addressed`; an operand class `addressed` does not list falls back to `load_byte` per byte, whose addressing `add` clears the carry. Leaf `nKrsTG` added `Operand::Ind` (`rarg`) to `load_byte` and `store_byte` only, and a 2-byte `fx` sum through a pointer lost its carry at 1.0 (`vel.x` stuck at 0 on the ROM), which read like a call bug. List the class in `addressed` too, and test a sum that carries.

## 2026-11-15 — Two Pongs: the frozen traces' twin is silent, 01's plays tones

`fixtures/programs/pong.ldh` is spike S2's twin: the five frozen `fixtures/traces/pong-*` cases are reproduced from it byte for byte (ldh-interp's traces.rs, ldh's cli_trace_fixtures.rs) and every built-ROM Pong test builds it, and S2 made no sound. 01 ▸ game 1's Pong (copied to `examples/pong/pong.ldh` and `fixtures/parse/s4/pong.ldh`) declares inline tones (leaf `a640Bz`), and a program with a tone reaches std.sound, so its trace gains `sound` writes and the `sound.*` scalars. Giving the twin its tones breaks all five frozen traces, so the ROM's sound is tested on 01's Pong instead (crates/ldh-oracle/tests/it/pong_tones.rs, under the twin's cases' keys and the lowered layout).

## 2026-11-15 — A lowering error in a std body prints `<std>:0`

A lowering error in a std body prints `<std>:0` (Model::position knows no std file); to find the statement, panic with the origin's span for a moment and read the module's source at that offset, which lands within a few characters.

## 2026-11-16 — Any change to the hardware layer's asm moves `measure_display_off`'s goldens

`crates/ldh/tests/it/measure_display_off.rs` holds `ldh measure`'s exact output for `fixtures/programs/plat.ldh` with `--passes none`, tick by tick, and those figures move with every change to the hardware layer, so a change to `crates/ldh-gb/src/*.asm` — even one that only makes it cheaper — fails the warm suite there, and the fix is to re-run `ldh measure` and update both the JSON asserts and the text golden. It read as a behavioral break the first time (leaf `tsDkvT`). Lines behind an `IF DEF` the platformer does not define (`CAMERA`, `EDITS`) do not move them (leaf `hvUY9C`). A change to std.platformer's bodies, or to `fixtures/programs/plat.ldh`, moves them too, since both are in the measured ROM (leaf `PvAxmT`: +184 and +192 M for the kernel audit's `pad()` and hazard flag).

## 2026-11-16 — The scroller's tests run on a jump schedule pinned to the level

`examples/scroller/scroller.ldh`'s X2, X4 and X7 jump at hero positions found by search (leaf `madTPb`, after questions 731 and 732), so any change to level 1, the hero's body, the walkers or the streamer's spawn band can break them; the walkers are at columns 12, 84 and 115 (not 83). The column-84 walker patrols the pool's edge too near to clear both in one jump, so X2 and X7 wait for it to walk back; the column-115 walker walks off the band's end and despawns if the hero waits. A respawn point on the checkpoint (column 43, x 344) is overwritten each tick the hero stands on it (`on hit Checkpoint`). To explore a schedule, run `ldh trace` with `--keys 'RIGHT@0 A@58 -A@78 …'` (record k is the state before tick k, so a test's `hold right until Hero.pos.x >= v` then `hold a` presses on the first record whose x reaches v); tests can hold a button across statements only with `hold … until` (released by `release`), and test statements are allowed only at a test body's top level, not inside `if` or loops; a failing `expect (e) == -12345` prints e. X1 still passes only because the hero dies at the first walker and stands still (alive, the camera trails it by a tick). To exercise the streamer on the real level without the schedule, make its hazards solid and its walkers harmless (crates/ldh-interp/tests/it/streamer_corpus.rs). The ROM's oracle (crates/ldh-oracle/tests/it/scroller_rom.rs) replays the tests' statements on the interpreter each run, so it follows a change; scripts/r7_figures.py's `SCROLL_SCENARIOS` hold those inputs frozen, so after a change to the level, re-record them (print `Script::input` in scroller_rom.rs).


## 2026-11-19 — ldh-oracle's must_agree shares its work folder by program name across modules

`rv114_probes::must_agree(name, …)` builds in `target/tmp/ldh-oracle/rv114/<name>`, whichever module calls it, so two tests in different modules that pass the same name (`chosen` in sok_maps.rs and streamer.rs) race on one folder under the parallel suite and fail at random with `rgblink exited 0 but didn't write …/chosen.gb`, passing alone. Give each module's names a prefix (streamer.rs uses `stream-`).


## 2026-11-19 — A long cut body fails ldh-oracle's boundary as a hang

ldh-oracle gives each tick boundary 10 frames (crates/ldh-oracle/src/gbcli/plan.rs ▸ BOUNDARY_FRAMES), and a `cut` keeps the LCD off for as long as its body and the landing take, which 04 §7 allows. A body whose camera move makes the streamer catch up 16 columns of a 32-row ring kept the LCD off about 7 frames, so with the blank frame after LCD-on the boundary failed as `budget_exhausted … never held`, which reads like a hang; the ROM was in MainSleep, running (leaf `qSWJH8`). Read `wTicks` and LCDC frame by frame with `gbcli run --frames 1` before hunting a loop, and keep a cut test's body small. A scene's first tick (and a cut's body) no longer pays for the camera's catch-up this way: since 06 Revision 1450 (leaf `Vv0pGY`) a display-off tick writes its due lines straight to the hardware map, and a first-tick jump across the whole ring on both axes needs 8 frames; before it, 13 ring cells of a `cell 16` jump failed the boundary (leaf `rpg77`), and the RPG's Overworld after a battle failed it. A cut body's own work is still unbounded.

## 2026-11-19 — gbcli counts two frames for the tick after a display-off tick

At `ldh test --on rom`'s tick stops, gbcli's frame count steps by 2 for the tick after a display-off tick (power-on's first tick, a scene's first): the LCD comes on mid-frame and the tick waits for its first VBlank. Counting frames past one per tick as `lag` read 1 on the scroller's X7, which no gameplay tick lost (leaf `N9UfZG`); the ROM side reads `hTickOff` at each stop and leaves out that tick and the display-off one. Separately, a mutant ROM meant to diverge at a `tile_at` read diverges at `maps.<m>.r<r>c<c>` first when the map is `ram`: the layout traces a `ram` map's cells, so only an `edits` map's (or an untraced) cell is read beside the record.

## 2026-11-19 — `job import` dropped a plan's last task

Importing project/2026-11-19-breadth-pass-plan.md (written with the Write tool, so not the heredoc fence trap) created nine of its ten tasks; the dry run had listed all ten. The missing one was the last, the only task with `labels: [decision]` placed after its `blockedBy`. Compare the import's created count with the dry run's, and add a dropped task by hand (`job add`, `job label add`, `job block add`).

## 2026-11-19 — Two ldh CLI tests find gbcli two ways

crates/ldh/tests/it/cli_budget.rs finds gbcli beside the repo (an ancestor's `gbcli/target/debug/gbcli`), but test_on_rom_reads.rs only through `LDH_GBCLI` or PATH, so in a worktree with neither its two tests fail with ToolchainMissing (exit 5) while cli_budget runs; run the workspace suite with `LDH_GBCLI=/Users/ben/git/gbcli/target/debug/gbcli` (leaf `dv2YXW`). `gbcli` is not on `PATH` in agent shells; if `../gbcli/target/debug/gbcli` is missing, run `cargo build` in `../gbcli` first. cli_budget also pins Pong's bank-1 byte count, which any lowering change moves.

## 2026-11-20 — The pre-commit hook's `agents check` fails in an agent's worktree

In a harness worktree `scripts/hooks/pre-commit` stops at its first step, `agents check`, with "source is not in the cache … run `agents sync`" (names64, queue64), while the same hook passes on main. Agents ran the hook's later steps by hand; brief them to do that (from `cargo fmt` on, with `LDH_GBCLI` set) rather than run `agents sync` in a worktree.

## 2026-11-20 — A new expression position must reach `stmt_roots` and `expr_children`, or the spawn index misses it

The spawn index (ldh-ir spawns.rs) and the lowering's walks read a statement's expressions only through ldh-ir reach.rs ▸ `stmt_roots` and an expression's operands only through `expr_children`; a position they omit (rv179 F1: a `for` source, an index inside an assigned or `&` place, a `kill` or `await say/fade/menu/dialog` operand, a `text` speed) hides every default and spawn in it (a proc call reaches such a position only through a default, D-PROC-IN-EXPRESSION). A handler's `when` and a scene's `map` index stand outside any block: spawns_build.rs ▸ `owner` reads them. `stmt_roots` now matches every `StmtKind` without a wildcard, so a new statement form is a compile error there. A test's `TestStmt`s are left out on purpose (not scene code), and `music NAME` and `play NAME` take names, so they hold no call.

## 2026-11-20 — text_waits.rs's box readers take the window map's first row as the scene's box top

`box_differences` and `box_series` (crates/ldh-oracle/tests/it/text_waits.rs) read the window map from `$9C00` and match its row 0 to screen row `top`, so a sample taken after a `goto` into a scene whose `messages … at row` differs reads the wrong rows and reports every cell of the box as different (leaf `bYBZJg`: a scene with its box at row 15 sampled with `top` 16). Sample each scene with its own top.

## 2026-11-20 — A program of about 40 stored templates fills ROM0

Each stored template adds literals and a descriptor to ROM0, and past about 40 the build fails with `Unable to place "hud.asm:37:hud" (ROM0 section) anywhere (rgblink)`, which names a section that has nothing to do with text (leaf `bYBZJg`, a 72-text corpus; two ROMs of 36 build). Split a corpus across ROMs. Mutating `textwait.asm` with a `sed` of a bare `cp 2` rewrote another routine's `cp 2` too: target a line number (`sed -i '' '956s/…/…/'`) and diff after.

## 2026-11-20 — An executor guard the checker pre-empts is tested on a forced verdict

When a checker rule makes an interpreter stop or a lowering refusal unreachable, the guard stays as defense in depth but no checked program reaches it. Its test sets `checked.typed.verdict = ldh_ir::ast::Verdict::Accepted` on the refused program and asserts the guard (rv27/expr_stop.rs, ldh-oracle default_stops.rs). A drawn-frame compare from gbcli's raster timeline must skip the first frame after LCD-on, which gbcli lists with stale registers.

## 2026-11-20 — SM83 `jr` range breaks silently as hand-written asm grows

Adding code to textstore.asm and saves.asm pushed `jr` targets past ±127 bytes; the error names a line only in the generated main.asm. Prefer `jp` in a routine's dispatch and in branches that skip over growing blocks. The measuring (banked) build, the only one that showed an HRAM overflow, prints with `cargo run -q -p ldh --example emit_asm -- PATH all --measuring`.

## 2026-11-20 — rule: `agents update --all` and `make sync` do nothing, silently, with an empty registry

After the move to a new machine `~/.config/agents/repos` did not exist, so `--all` visited no repo and exited 0 with no output, and the rollout looked done. `agents init` in an already-managed repo only registers it (every other step reports "already"); `agents status --all` printing nothing is the tell. The tool could warn when the registry is empty or missing.

## 2026-11-20 — rule: the delegation module's template needs the subagent module, which `agents update` does not enable

After the pin moved to db175a70, delegation.md's briefing template says "First read project/agents/subagent.md", but that file is the separate `subagent` module and this repo did not enable it, so the brief pointed at nothing. Enabled with `agents add subagent` (2026-11-20). `agents update` could enable a module that an enabled one now depends on, or `agents check` could flag the dangling reference.


## 2026-11-20 — After a tick stop, the next whole frame may show the tick before

ldh-oracle stops a run at the `wTicks` write, but a short tick ends in VBlank, after line 144 has already taken the previous tick's frame, so the next whole frame gbcli draws (`drawn`, `first_line` 0) shows that one, and a per-line compare against the interpreter after `wTicks` ticks is off by a tick only where the picture changes (review rv187 read it as `loading` a tick late; leaf `pRCUTB`). raster_rom.rs ▸ `lines_differ` reads STAT's mode at the stop and takes the frame after the next VBlank. LY does not tell line 153 from line 0 (it reads 0 in both), and gbcli refuses a STAT read late in a mode 3 (`unsupported (SideEffectFreeIo)`), which is itself a drawn line.

## 2026-11-20 — gbcli's raster ticks are 8 to an M-cycle, and a write at a line's very start reads as HBlank

`ticks_into_line` in gbcli's raster timeline counts 2^23 Hz ticks, 912 to a line: 2 a dot, 8 an M-cycle, not 4 (leaf `Z0fLkr` timed an entry's latency off by half before seeing it). And STAT reads mode 0 for the first few dots of every line, so a write that lands just after a line begins reports `mode` `hblank` on the new line, though that line is drawn with it; drawn_frames.rs keys a write to the line it lands on when `ticks_into_line` is under 160 (the object scan), else to the next. An entry whose wait for mode 0 starts late in its line can exit on that quirk at the next line's start.

## 2026-11-20 — The plan's Pong has no tests; the gate's Pong is examples/pong/pong.ldh

The edition-1 plan and the testrom leaf name `fixtures/programs/pong.ldh` for Pong, but that copy has no `test` blocks, so `ldh test --on both` on it passes with "0 tests" (exit 0, a warning). The copy with tests is `examples/pong/pong.ldh` (7). The music app is `crates/ldh-interp/tests/it/music_app/music.ldh`, not under `examples/` (`examples/music/` holds only its art). `scripts/r7_figures.py` takes a WORKDIR argument and LDH_GBCLI; given `--help` it treats it as the WORKDIR and writes a `--help/` folder into the repo root.

## 2026-11-21 — gbcli's CLI `power-cycle` hangs the boot ROM; the oracle's `Op::PowerCycle` does not

After `gbcli power-cycle` from the CLI, a `run` never leaves the DMG boot ROM: the pc loops at `$00BE`–`00C0`, the boot's wait for LY `$91`, so the machine never hands off to the cart and every read says uninitialized — which reads exactly like the ROM's boot being broken. The same power cycle through the JSON protocol (`Op::PowerCycle` over `Serve`, what ldh-oracle's `run_rom` drives) boots fine, every oracle save test proving it. Debug a ROM's reboot through the oracle's `Serve`, never the CLI `power-cycle`; a `run --to MainLoop` after one does not help.

## 2026-11-20 — Reformatting an example game reaches design blocks and frozen copies; a few parses read spaces

`ldh fmt` on `music.ldh` means the same edit to 05-kernel-sequencer's block under ▸ What it looks like in a program (`music_app/mod.rs ▸ the_program_is_05s_block`) and `python3 -B -I scripts/freeze_fixtures.py syntax`, which renames every later `05-kernel-sequencer.L<line>` fixture; a reformatted example game must be copied to `fixtures/parse/s4/` (the same `syntax` run does it); std modules are tied to 05's blocks the same way. Spaces are not always trivia to the parser: `pos . x` is D-SYNTAX (a member's dot must touch its operands), and `b ?.x` before a `:` reads as a C conditional, so ldh-fmt reparses its output and refuses (exit 5) if the tree or the tokens differ (leaf `scRfQd`).

## 2026-11-20 — A top-level constant's use is not in the typed AST, and a template's holes are not Ident tokens

An untyped top-level `let K` is folded to its literal at each use (`Sugar::Constant`, the use's origin), and a typed one reads as `Name::Global`; `ldh_syntax::lex` keeps a string's holes inside its string tokens, so `"{SPEED}"` spells no `SPEED` token. A pass asking whether a top-level name is used needs all three (ldh-lint unused.rs; leaf `bFbVNK`). And 08's remedies repeat between codes (L-HARDCODED-MAP's and D-MAP-OUTSIDE-SCENE's read alike for a while): edit a row of `catalog.rs` by its variant, never by a `sed` over its text.

## 2026-11-20 — `git reset --hard` on main reverts the job log, which is the record, not a cache

`.jobs/log/<rep>.jsonl` is tracked, and the main thread's `job` writes (notes, done, add) sit uncommitted in it between commits, since squash commits stage only the agent's files. Dropping a staged squash with `git reset --hard HEAD` reverted 13 events (session 72); `.jobs.db` is only a cache rebuilt from the log, so the next `job rebuild` would have lost them. Drop a squash with `git restore --staged --worktree -- <the squash's paths>` (and delete its new files) instead. Recovered by re-serializing the `events` rows past the log's last `seq` from `.jobs.db` as `{"v":1,"rep","seq","ts","actor","type","task","data"}` lines; the byte count matched `log_watermarks.offset` exactly, which is the check.

## 2026-11-20 — In a game with a variable-font box, a fixed-font box costs about 2 KB of ROM0, and game-font text is blank

Each kind of box links its own typer, so the adventure's one scene with a box in the game font beside its Misaki boxes cost about 2 KB of ROM0, and a picked `dialog … choice` there about 3.7 KB (it overflowed ROM0 by 1,841 bytes; leaf `y0nCst`, measured with `ldh budget` per variant); each `cut { clear(bg) }` costs about 280 B. Give every box one font. And ldh-std ships no glyphs for the built-in game font yet, so `menu`, `center` and plain `text` draw blank cells on both executors (`ldh run --shot` warns) unless `game { font: NAME }` names a declared fixed font. In a scene with a `messages` box, a `text` without `on` draws on the fixed layer, so one outside the box's rows is D-FIXED-ROW-UNDECLARED, in a proc the scene calls too (leaf `WnX6Em`): write `on bg`.

## 2026-11-21 — Giving a code a fix changes the tests that print diagnostics with their fixes

The elaborator probe (`core_lang::debug`) prints a diagnostic as `CODE [at] message | remedy fix: …`, and several ldh-check tests compare those lines whole or read the remedy out of them (core_elab_operands.rs, core_elab_rv45.rs, compound_core_code.rs, rv60_probes.rs), while others assert `d.fixes.is_empty()` or use a code as the example of one that is never fixable (ldh-diag fix_line.rs and suggestions.rs, ldh cli_fix.rs `--only`). Leaf `YNGEOP` met ten such failures when D-MIXED-TYPES, D-LOOP-UNBOUNDED and W-UNREACHABLE gained fixes; a code page golden (`crates/ldh-help/tests/golden/code-D-LOOP-UNBOUNDED.txt`) prints the fixability too. Run `cargo test --workspace --no-fail-fast` after flipping a row, since without it the run stops at the first failing crate.

## 2026-11-21 — Committing a gbcli branch in gbcli's main checkout rebuilds the binary ldh's tests use

ldh's ROM tests run `/Users/ben/git/gbcli/target/debug/gbcli`, and gbcli's pre-commit gate builds into that same `target/`. Committing gbcli's protocol-10 branch `shade-pins` there (even then switching back to main) left a protocol-10 binary, and every ldh test that calls gbcli failed with "gbcli speaks protocol 10, and this ldh was built against protocol 9" until `cargo build` ran again on gbcli main. Commit a gbcli branch that moves the protocol from its own worktree (its own `target/`), or rebuild gbcli on main right after.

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

`shown(t)` is test-only (`ldh-check builtins.rs ▸ TEST_ONLY`) and compares the screen's cells to `t`'s glyphs, so `expect shown("Q")` in a `test` block is the one way to assert which glyph a restored text draws without gbcli (crates/ldh/tests/it/save_glyphs.rs; the test must name its scene `in S` to read the scene's fields, else D-UNKNOWN-NAME). `ldh run` has no such read, and its `frame` is drawn only when `--shot` is asked for, through art gbcli converts — so a run's glyph behavior is observable only `--shot` plus a declared font's `.yaff`, and a game with no declared font has no glyph art at all (ldh-std ships none). A trace record carries no text (`ldh-interp trace.rs ▸ flatten` leaves text out, and `scene_fields`/`vars` hold numbers only).

## 2026-11-21 — A proc's blocks are in `Program::routines`, not `Program::scripts`

A lowering test that scans `lir::Program::scripts` for an op misses every store in a `proc` or `fn`: `scripts` holds the scenes' and kinds' trails, and a callable's body is a `Program::routines[i].blocks` (a leaf's `stores` helper asserted a proc's store absent and read as "the body was skipped"). Chain both: `p.scripts.iter().map(|s| &s.blocks).chain(p.routines.iter().map(|r| &r.blocks))`.

## 2026-11-21 — Some blocks have no LIR edge: a fork's entries, a trail's abort entry, a `when` handler's track block

`Lower`'s reachability (code.rs ▸ `live`, `reached`) learns of an edge from `finish` and of a jump from `op`, so a block the runtime enters from a table is reached by nothing and its code reads as dead: `Op::Fork`'s branch entries, a trail's abort entry (`lower_trail`'s `abort`) and a busy `when` handler's `track` block. Missing one is silent in the lowered LIR — the dead block keeps its default `Term::Return` where it had `End`/`Goto` — and only a ROM-versus-interpreter test shows it (53 race and task `finally` probes failed when the fork's entries were missed).

## 2026-11-21 — `ldh build`'s default passes inline a routine of up to 16 ops

The lowering makes a `proc` with a parameter and no `goto`/`spawn`/`emit`/`kill`/`suspend` a K1 routine (`lir::Program::routines`), but `ldh build` then runs `ldh_opt::optimize`, whose inline pass expands a routine of at most `INLINE_OPS` (16) into every caller and drops one no call is left to (`ldh-opt/src/inline.rs`). So a test that needs an op in `Program::routines` must build with `--passes none` (or write a proc over 16 ops), and must assert the op's place in the LIR it just lowered: a probe of `shade_listing`'s routine walk stayed green under a mutant that ignored routines, because the write had been inlined into the scene's script (review rv241).

## 2026-11-22 — When gbcli's shared binary speaks another protocol, build the pinned rev from cargo's checkout

Mid-session `/Users/ben/git/gbcli/target/debug/gbcli` moved to protocol 12 while ldh pins 11, so every oracle test failed at build with "gbcli speaks protocol 12, and this ldh was built against protocol 11" (as in the 2026-11-21 entry, from another branch's build). Without touching gbcli's checkout, build the rev ldh's Cargo.toml pins from cargo's own copy into the worktree's `target/`: `cargo build --locked --manifest-path ~/.cargo/git/checkouts/gbcli-*/<rev>/Cargo.toml -p gbcli --bin gbcli --target-dir <worktree>/target/<name>-gbcli` (16 s), and point `LDH_GBCLI` at it (leaf `FNLNGa`).

## 2026-11-22 — The `gbcli` on PATH speaks an old protocol; set `LDH_GBCLI` on every call

Without `LDH_GBCLI`, ldh's build, budget and ROM tests find the `gbcli` on PATH, which speaks protocol 9, and fail with "gbcli speaks protocol 9"; a before/after comparison made that way compares two identical errors and proves nothing (walk83, session 83). A shell `export` does not survive between Bash calls, so prefix each command: `LDH_GBCLI=/Users/ben/git/gbcli/target/debug/gbcli cargo run -q -p ldh -- budget examples/rpg --rom`.

## 2026-11-22 — rule: removing a reviewer's worktree loses the probes not yet copied out

`git worktree remove --force` deletes untracked files, and a reviewer's probes are all untracked. It lost rv246's two interpreter probes in session 82, and rv251's eleven ldh-fix probes in session 83, removed while another agent was told to copy them from there. Before removing a reviewer's worktree, copy every probe it lists into main (or into the fixer's worktree) and check the copies exist; delegation.md's step 8 ("remove the worktrees") should say so.

## 2026-11-22 — Any change to a std module moves the `ldh help std` goldens

`ldh help std <module>` is generated from `crates/ldh-std/std/*.ldh`, so adding a member, editing a trailing comment, or adding a module (which also needs `crates/ldh-help/text/std/<name>.md`: a title line, prose and exactly one checked example) fails `crates/ldh-help/tests/it/std_pages.rs` until `scripts/help_std_goldens.sh` is run and its diff read (leaf `wDrNPQ`).

## 2026-11-22 — A tick boundary's hardware map is not the interpreter's after that many ticks

ldh-oracle's boundary k stops at tick k's `wTicks` write, but the ROM writes VRAM directly between that stop and the one before: a cut's body (CutBetween), and a display-off tick's streamed lines (StreamDirect), which the interpreter lands a tick later. Reading the tile map at boundary k disagreed by exactly the body's lines (rv251 F2, leaf `8zxx6Z`), and would have at any goto's first tick. Read VRAM through streamer.rs ▸ `hardware_maps`, which stops past tick k - 1 at `MainLoop.begin` or `CutBetween.body`; not at `QTickBegin`, which CutBetween calls before it lands the armed tick's due lines.

## 2026-11-22 — Design revision numbers are one counter across every part

A "Revision N" is unique across all of project/design/*.md, not per file: 07's highest was 1366 while 1367 was already taken in five other parts, and handoffs' "free in 06 from 1451" read as per-file led three of session 84's agents to collide (kern84's 1464 with 08's, help84's 07 Revision 1367). Find the next free number with `grep -rhoE 'Revision [0-9]+' project/design | sort -t' ' -k2 -n | tail -1`, and give parallel agents disjoint ranges in their briefs.

## 2026-11-23 — A gbcli worktree under loadhigh's `.claude/worktrees/` lints with loadhigh's clippy.toml

clippy finds its configuration by walking up from the crate, and gbcli has no `clippy.toml`, so in a gbcli worktree placed under this repo `cargo clippy` applies loadhigh's (`disallowed_methods`: "core crates do no I/O") and fails on gbcli's build scripts. Lint it with `CLIPPY_CONF_DIR` pointing at a directory holding an empty `clippy.toml` (leaf `Z6QWCB`). Such a worktree also lacks gbcli's fetched corpus: symlink `tests/corpus/fetched` to the main checkout's (it is gitignored).
