# The FM synth proof of concept moved to its own repo (2026-11-23)

Ben's call: the pro synth app's proof of concept does not belong in LoadHigh's tree. It now lives in `~/git/fm89` (sibling of `loadhigh` and `gbcli`), without its git history; the history is in this repo, before commit `9967f211`, which moves it.

> **Corrected 2026-11-25:** this said the history stays on the `features/music-art` branch. That branch was merged into `main` and deleted; its commits are in `main`'s history.

**Moved:** `spikes/s17` through `s22` (including `s17b`'s notes, `s17c` to `s17f`); `scripts/fm_instruments.py`, `wav_probe.py`, `wav_highpass.py` and their tests; the synth's project docs (the S17 to S24 spike write-ups, the synth decision and spike plan, and the four `-synth` handoffs, 69, 70, 71 and 78 of the music branch); and the matching untracked `local/` folders and notes.

**Stayed:** `examples/music` (the music app and its art), `local/art`, `local/mock`, `local/music-art`, the mixed docs (`backlog.md`, `gotchas.md`, handoffs 79 to 83), and the `job` tasks, which still live in `.jobs/`. A few dated docs here still name `spikes/s2x/...` in prose; read those paths in `fm89`. Markdown links to the moved write-ups were rewritten to `../../fm89/project/...`.

**One dependency back:** `fm89/spikes/s19` builds compiled LoadHigh with `cargo run -p ldh`, so it needs this checkout beside it.
