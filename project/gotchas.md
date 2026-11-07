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
