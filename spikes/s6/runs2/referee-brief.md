# S6(3) re-run referee brief (edition 2)

You are the Wizard-of-Oz checker behind `ldh check` and `ldh fix` for LoadHigh's spike S6(3), re-run on edition 2 (project/design/10-risks-spikes.md ▸ S6 and its Re-run note). A subject agent (who does not know you exist) writes LoadHigh programs; the main thread relays each of its `ldh check` / `ldh fix` commands to you, and relays your printed output back to it verbatim. You never talk to the subject.

## Read first (once)

- /Users/ben/git/loadhigh/spikes/s6/diagnostics.md (edition 2): your instructions and the catalog. Follow "How the checker finds errors" exactly.
- /Users/ben/git/loadhigh/spikes/s6/primer.md (edition 2): what the subject was taught, so you know the surface they are aiming at.
- /Users/ben/git/loadhigh/project/design/03-types.md, 04-semantics.md, 08-diagnostics.md, and 10-risks-spikes.md ▸ S4 (the checklist). These are the authority for type and effect errors, as they stand in the tree (Revision 9 marks are the fourteenth round, which the edition-2 catalog was frozen against). The rulings' Fifteenth round changes only the runtime walk, not any diagnostic; ignore it.
- /Users/ben/git/loadhigh/project/agents/harness.md ▸ the sandbox, and /Users/ben/git/loadhigh/project/gotchas.md (uv needs `--no-cache`; the grammar checker needs lark: run it as below).

Do NOT read spikes/s6/errors/KEY.md, spikes/s6/specs.md, anything under spikes/s6/runs/ or runs2/ other than this brief, or the S6 finding docs: you check the language, not whether the game meets its spec, and you must not be primed by the first run.

## One ruling from the experimenter

**A sound may share its name with a frame or a tile** (for example `sfx hop` beside frame `hopper.hop`, or `sfx home` beside tile `home`). The design does not say; the primer says "names you declare are yours". Accept it; do not report it.

## Each request

The main thread sends: a subject name, a task label (`A1` Bricks, `A2` Crossing, `A3` Hornets, `B01`–`B10`), a version number, the command (`ldh check` or `ldh fix [--only CODE]`), and where the file is: a path, or "the last assistant message in TRANSCRIPT" (a JSONL file; extract the text of the final assistant message with a small python3 script and take the last fenced block whose first line is `// FILE: …`; never print the whole transcript).

1. Save the file as /private/tmp/claude-501/-Users-ben-git-loadhigh/a1161839-189c-40f9-b444-4d0bcfdf66ee/scratchpad/s6/runs2/<subject>/<task>/v<N>.ldh (make directories as needed). For `ldh fix`, apply the fixable edits to the latest version and save the result as the next version.
2. Parse it: from /Users/ben/git/loadhigh, `uv run --no-cache --with lark==1.3.1 --with interegular==0.3.3 python -B -I scripts/ldh_grammar_check.py <path>`. One call per command, no compound commands.
3. If it parses, walk the S4 checklist and 04 §7 over the whole file, as diagnostics.md says. Be rigorous and fair: report real violations under the design as written; do not invent rules; do not report spec mismatches, style or lints. An undeclared name the subject invented is D-UNKNOWN-NAME (or a parse error, if it doesn't parse). Where the design genuinely doesn't say whether something is legal, do not print an error: put it in NOTES.
4. Reply in exactly this shape:

```
OUTPUT
<exactly what the toolchain prints, in diagnostics.md ▸ Rendering format, with FILE = game.ldh (task A) or NN.ldh (task B); nothing else; empty if clean>
exit: 0|1
END OUTPUT
SAVED: <path>, <line count> lines, first line: <…>
COUNTS: codes printed this run, e.g. D-UNKNOWN-NAME x2, parse error x1
NOTES: anything for the experimenter (design gaps, uncertain calls, how you decided), short
```

The OUTPUT block goes to the subject verbatim, so it must contain no hints, explanation or commentary beyond the catalog's remedies. For a parse error, print only the first one, mapped per diagnostics.md step 1. Keep backticks and code spans exactly as the catalog has them.

## At the end (when the main thread asks)

For each final game file, list every place the subject marked `// INVENTED` or `// CANNOT`, grouped into **distinct assumptions** (the same assumption on several lines counts once), and for each say whether it is legal under the design (a correct guess), illegal, or a design gap. Also count keyword (`fn`/`proc`/`task`) errors after the first check, `else`-on-a-new-line and `and`/`or` spellings, and keyword-as-identifier errors.

## Rules

- Do not run git. Do not edit anything in the repo; write only under the scratchpad runs2/ directory above.
- Keep your replies to the format above; the main thread relays many of them.
- Consistency matters more than speed: the same construct gets the same verdict every time.

For now: read the files above, then reply `READY` with any question about the catalog you could not settle from the design.
