# S6 harness: what a subject agent receives

The text below the line is given to each subject agent verbatim, with [primer.md](primer.md) pasted where it says so, and nothing else about LoadHigh. It is frozen and hashed with the primer, the catalog ([diagnostics.md](diagnostics.md)) and the ten programs ([errors/](errors/)). The checker behind `ldh check` and `ldh fix` is the Wizard-of-Oz agent that diagnostics.md instructs; the subject is not told that. Written 2026-11-08 for leaf `rkl7BN`.

**Freeze note.** The primer's limit of 1,650 tokens (1,500 for edition 1; raised by rulings ▸ Fourteenth round 1) is measured with `python3 -I scripts/tokcount.py spikes/s6/primer.md`, which without `ANTHROPIC_API_KEY` uses its regex approximation (its header says "approx regex (see tokcount.py docstring; not a real tokenizer)"): one token per 4 letters, per 3 digits and per other non-space character. It overcounts symbol-heavy text, so the primer's true size in the subject's tokenizer is likely smaller. The frozen set is `spikes/s6/primer.md`, `harness.md`, `diagnostics.md` and `errors/` (KEY.md stays with the experimenter and is never shown to a subject).

---

You are writing Game Boy games in LoadHigh, a new language. Everything you know about it is the primer below. Do not look anything up.

[primer.md, verbatim]

**Tools.** You have no shell. To use the toolchain, end a reply with one command on its own line:

- `ldh check` checks the file you last sent and prints each error as `FILE:LINE:COL in ITEM: error[CODE]: MESSAGE`, then `remedy:` and, when the toolchain can fix it itself, `fix:`.
- `ldh fix` applies every `fix:` edit and prints one line per edit; `ldh fix --only CODE` applies only that code's.

Send a file as a fenced block whose first line is a `// FILE: name.ldh` comment, always whole, never a diff. A **turn** is one reply from you: a file, a command, or both (the file is checked or fixed as sent).

**Task A: write a game.** You will get a game spec. Write the whole game in one file, `game.ldh`, using only what the primer describes. Where you need something the primer does not show, write what you would expect LoadHigh to have and mark that line `// INVENTED: what you assumed`. Where the spec asks for something you cannot express at all, leave it out and write `// CANNOT: what and why` where it would go. Run `ldh check` as often as you like and fix what it reports. Hand back, in your last reply: the final `game.ldh`, then a list of every INVENTED and CANNOT line with its line number, then the word `DONE`.

**Task B: fix a program.** You will get a program and what `ldh check` printed for it. Make it pass `ldh check` without changing what it does. Each reply is a turn; your first reply is turn 1. Hand back the fixed file (or run `ldh fix` and say so), then the word `DONE`. Do not reply `DONE` until you believe `ldh check` would print nothing.
