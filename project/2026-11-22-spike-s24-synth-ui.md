# S24: the prototype synth UI on the ROM (2026-11-22)

Leaf `LfXIsp`. The ROM `spikes/s22/build/s22.gb` now boots into an editor (the default `RunMode` is 11); the screens are text only, in a hand-made 5x7 font. Ben, on the woodcase draft (`project/mockups/synth-app.umbra`): "It's probably too much text to fit. You don't need the parentheticals ... It's worth a shot!" so this is the text pared down.

## What it is

Three pages (SELECT): **SOUND** (voices 1 or 2; for each voice the ratio's multiplier and divisor, the index, the detune), **ENVELOPE** (a selector over the four ADSRs, V1 and V2 amp and index, then attack, decay, sustain, release in ms), **CHORD** (root note C1 to C8, the note count, three signed semitone offsets). UP/DOWN move the cursor (the row is inverse), LEFT/RIGHT change the value, B held makes the step coarse. **A** hears the patch: if the patch has changed since the last full bake (or none was made), the preview bakes (0.3 to 0.4 s) and plays under the stepped envelope for 2 s; if nothing has changed since the full bake, it plays the baked chord instead (`BAKED  A PLAYS IT` shows above the footer; any edit clears it). The editor comes back after either. **START** is the full bake (about 10 s, modal, B cancels it), then the baked chord plays once, then the editor comes back. The footer reads `A HEAR START BAKE`.

## How

- `include/ui.asm` (ROMX bank 16; the ROM is now 512 KB): a shadow map of 20 x 18 font tiles, flagged rows copied to VRAM four a VBlank, a table of rows (label, format, address, min, max, step, coarse step) per page, values edited as signed 16-bit numbers and clamped. The font is `include/ui-font.bin` and the starting patch (the stretched pad) `ui-patch.bin`, both from `make_ui_data.py`. The edits go straight into the builder's input (`wBPatch`, `wBTonic`, `wBNotes`, `wBOffs`).
- The flows are the audition's (`RunMode` 10, now ending after the 128-step contour) and a new mode 12 (build with a 8,192 slice, bake, play the slot once, exit after its tail); both end in `ResumeOrIdle`, which returns to the UI if it is running and idles for the test modes. The ROM's defaults are now the UI's (`RunMode` 11, `RunPeak` 0, `RunPat` 0, `RunSlices` 255, `RunSong` 0, `RunPitch` 2); every older check passes its own.
- ROM0 was full, so the builder's test modes, `UiRun` and the geometry routine moved into the builder's bank 15 behind two trampolines (`ToBank15`, `ToBank1`): a bank switch has to be made from ROM0, since the code making it would vanish from under itself.

## Check

`python3 -B -I spikes/s22/ui_check.py` (all pass 2026-11-22): the first screen's text (decoded from the shadow map), D-pad edits with a coarse step and clamping, the Envelope and Chord pages, A (the preview's slot in SRAM: LDP1, slice 256, total 304; the editor back; no late slice), START (the 8,192 slot: start 4,800, total 17,792; the editor back), and B during the bake. The bake, cancel, builder, bake-from-builder, table and audition checks still pass. Screens: `local/mock/ui-page1.png` to `ui-page3.png`.

## Not done, and rough edges

No envelope curve or keyboard drawing, only text; V2's rows stay editable when VOICES is 1 (ignored); the scale constraint and the pitch-error line from the mockup are not built; during the bake the bar draws over the header row, and the stream's dot row over it while playing; the hold of the audition's note is fixed (not "while A is down"); a refused patch only shows `PATCH REFUSED` (the UI's limits make that unreachable). Try it in an emulator (SameBoy) on `spikes/s22/build/s22.gb`; the DMG check is the last POC leaf.

## Two faults Ben heard on first try (2026-11-22)

"After adjusting any of the parameters, it switches to a simple tone ... Even after baking, pressing A doesn't play the rendered sound."
1. **A real bug.** The builder edits the patch it is given in place: the preview cut every envelope to 16 samples at full sustain (`BSettle`), and a one-voice patch's second voice was overwritten by a copy of the first. So after the first audition the user's envelopes were gone, and every later audition built from the damaged patch: a 100% volume for two seconds, then silence (a "simple tone"). `UiRun` now saves the patch to `wBSave` and restores it after `BuildRecords`. The builder checks never saw it because each case wrote its own patch; `ui_check.py` now runs two auditions and a one-voice bake in one session (planting the fault back makes four of its checks fail).
2. **A design gap.** A was always the preview and never played the baked chord. It now plays the bake when the patch is unchanged since it (`wUiBaked`, set when a full bake plays, cleared by any edit); otherwise the preview.

## A third fault: the baked replay was silent (found 2026-11-22, fixed 2026-11-23)

After the second fix, A after a full bake still played silence (the first play right after the bake sounded). Not a trigger-parity problem, though the NR34 tick mod 16 correlated with it: the stream's `xor a; ldh [rDIV], a` timer start, with TAC still on from the previous play, could tick TIMA early, so a replay's writes ran 16 T early and missed their landing window (details and the diagnosis in `project/gotchas.md`, 2026-11-23). `PROLOGUE` now turns TAC off first; `ui_check.py` step 9 asserts that the trigger-to-first-write delay of two replays equals the bake's own play (it read 2912 and 2944 against 3072 before; 3072 each after), and the recordings of the baked chord are loud again (`--wav`, windows of 0.125 s: 14 loud windows per replay, 13 for the bake's play). Whether Ben's DMG shows the same is for the DMG check leaf.

## A holds the audition's note (2026-11-23, Ben's request)

While A is down the audition waits at the contour's first sustain step (`ContourTick` in `include/halt.asm` polls the button group only there, so no other block pays for it) and keeps the preview loop's slice count topped up; letting go skips the sustain's remaining steps and plays the release, then the UI comes back. A tap (released before the sustain) is a short note straight into the release. Checks: `ui_check.py` step 10 (held: the contour index sits at `wCad` and `wSlices` stays 255; released: the UI is back, no late slice) and the audition's envelope check now holds A, expecting the contour without the sustain's skipped steps; `audition_check.py` does the same and leaves out the held step's own gap. The baked chord's replay (mode 12) first stayed a single pass; see the next section.

## A holds the baked chord's sustain too (2026-11-23)

Ben: "A doesn't seem to do sustain on the baked sound." Mode 12 now polls A every 4 blocks (`ContourTick`, `include/halt.asm`): down keeps `wSlices` at 255 so the sustain loop repeats; up sets it to 1, so the pass in progress is the last and the tail follows. The play ends a few steps after the stream reaches the sample's end (`wEnded`, set where the end check swaps in the silence block), not on a step count, which a loop of unknown length would break. Checks: `ui_check.py` step 11 (held 300 frames: still in mode 2 with `wSlices` 255; released: the UI is back, no late slice); a 5 s hold recorded with `--wav` stays at an RMS of about 1,300 in 0.5 s windows, then the tail decays to silence. A tap still plays one full sustain pass (about 1 s) and the tail.
