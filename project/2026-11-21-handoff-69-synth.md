# Handoff (2026-11-21, seventy-fifth session)

Ben opened with "let's continue by diving into CmKg4M", the pro synth app's spikes. This session did **S17** (streaming a sample through the wave voice) on the main thread, as the plan requires, and committed Ben's music-app art redraw separately. It ran from `ad8028f7`.

## Start here

1. **S17b (`16uS5G`)** is the target: Ben runs the S17 ROM on his DMG and records it. The spike is kept at `spikes/s17/` (its README says how to patch the three config bytes for the static control and the timer pad); the listenable WAVs are `local/fm/s17-*.wav`; the finding is [2026-11-21-spike-s17-wavestream.md](2026-11-21-spike-s17-wavestream.md). The question is whether the −26 dB modulation at 256 Hz is audible in a mix; if it is, the decision leaf weighs 16 kHz (double storage) or wavetable-only.
2. **S18 (`65MEZf`)** is available and independent of S17; the plan says it follows. **The decision leaf (`6QsZ5d`)** waits on S17b, S18, S19 and S21.
3. **The art** is committed: the band is 128 of 128 object tiles and the pulse store 373 units (about 15.3 KB) in its 16 KB bank. The editor's per-pose hat/trick shifts are **not** in the assembled sheets and so not in the game; that is in `project/backlog.md`.
4. **gbcli.** The gate needs a **protocol-9** gbcli at **b5a231c** (the pixel-text 2048 read). The repo pins `gbcli-protocol` at 47ac31bb; the sibling `/Users/ben/git/gbcli` main is 2757ced (protocol 8) and `origin/main` is add8034b (protocol 11). A worktree at `/Users/ben/git/gbcli-p9` is at b5a231c and its binary is `/Users/ben/git/gbcli/target-p9/debug/gbcli`; run the gate with `LDH_GBCLI=` that. Handoff 68 records the sibling's `target/debug` as b5a231c; this session's rebuild from the stale main replaced it with protocol 8, so restore it or use the p9 path.

## For Ben, in plain terms

- The wave voice can stream a long sample from ROM cheaply — 469.8 T (117.4 M-cycles), 2.87% of the CPU at 8,192 Hz and 3.82% at +5 semitones — but each reload leaves a **256 Hz wobble at about −26 dB**. The timer method is the best of the three; the NR52 poll costs 100% of the CPU and is noisier; a blind active-write loop landed none of 8,192 writes on SameBoy.
- **Pitch is the register's:** 1,024.0 Hz at x=1,792, 1,365.2 at +5, 771.0 at −5. The bake rate must be **8,192 Hz**, not 8,000, or it plays 40 cents sharp.
- The pad's 1 s loop "bass drum" is **not a seam click** (the slice is sample-exact): the loop repeats the pad's own beat crest at the slice's end. A one-shot ADSR'd sound has no loop thump; the 256 Hz wobble is still there but less exposed on a short, bright note.

## Decisions and notes

- The band test's exact per-family counts became the **128-tile ceiling only**; the figures are the art's business.
- The editor's `*-shifts.json` poses are preview-only; the sheet format cannot carry them. Documented in 09/04 and the backlog.
- The S17 verdict is **buzz, low but real**; S17b decides whether it is masked.

## Housekeeping

- **Commits:** art `4accce28`, S17 `60913b0e`, then this handoff, all on branch `features/music-art`.
- **Pre-release suite:** `LDH_GBCLI=/Users/ben/git/gbcli/target-p9/debug/gbcli scripts/pre-release.sh` (log `target/prerelease-s75.log`, not committed). The warm gate is green; the pre-release's result pass had only `wall_guard` host-time stops under load (music M2 after 25 ticks, scroller X3 after 216, `halt_windows`, two `rv144` sweeps), not divergences. **Re-run it on an idle machine before trusting it**; the script runs the result pass in parallel, and this session's run was under load.
- **Gitignored:** `local/s17/` (the report and every WAV), `local/fm/s17-*.wav` (the listenable set), `local/music-art/froggy-original.png` (the moved backup).
- **Disk:** the `gbcli-p9` worktree and `gbcli/target-p9` are local only.
