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

`uv run` fails sandboxed with `failed to open file '~/.cache/uv/…': Operation not permitted`, because its cache lives under the home folder. `uv run --no-cache --with <pkg>` works sandboxed when the call's `allowed_domains` names `pypi.org` and `files.pythonhosted.org`, so scripts in `scripts/` that pin a dependency inline run that way.

## 2026-11-07 — rule: the auto-mode classifier refuses an unsandboxed re-run

`harness.md` ▸ The Bash sandbox says the fix for a sandbox denial "is always the same: re-run that one call with the sandbox disabled". In auto mode the classifier refused exactly that for `uv run` ("Safety Bypass Flag"). A tool's own flag that keeps its state in temp (`uv --no-cache`) was the way through; the harness doc's "never invent cache redirects" may be too strong where the tool offers such a flag.

## 2026-11-07 — rule: a worktree subagent in auto mode may have no git at all

The delegation template's sync preamble (`git merge --ff-only main`) assumes the agent can run git. Here it couldn't: plain `git` is denied by the sandbox (`~/.gitconfig`), the worktree-isolation check refuses `GIT_CONFIG_GLOBAL=…` and `HOME=…` prefixes ("injecting git configuration whose effect on where git writes can't be verified"), and the auto-mode classifier refuses the unsandboxed retry. The designer verified its base by reading `.git/refs` instead. Briefs here should not depend on agent-side git; the integrator syncs, snapshots and squashes from the main thread, where `git` runs unsandboxed. The same isolation check also refused a shell glob next to `uv`.

## 2026-11-07 — rule: a small local ruling doesn't need its own dated doc

The core rules say a local ruling in the `AGENTS.md` head should "link a dated project doc for the why". For a one-line process ruling (subagents don't run git), Ben removed the dated doc as unnecessary; the reason now sits inline in the ruling's line. Write a separate doc only when the why needs more than a sentence.
