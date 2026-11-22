# Spike S20: the SRAM sample arena, streamed and survived (2026-11-21)

> **Reproduce.** The spike's code is `spikes/s20/` (deleted when the spike ends, per [spikes/README.md](../spikes/README.md)); check out a commit before that to rerun it. Every figure below comes from `python3 -B -I spikes/s20/run.py`, whose output is `local/s20/report.txt`; the WAVs are in `local/s20/`, and the listenable cut clips are `local/fm/s20-cut-hard.wav` and `local/fm/s20-cut-fade.wav`. gbcli was `/Users/ben/git/gbcli/target-p9/debug/gbcli` (protocol 9), model `dmg-b`, on 2026-11-21.

**Verdict: the arena works and the risk is refuted.** Streaming from SRAM costs **1,012 T a 32-sample block against the ROM copy's 712 T** (+42%, 6.18% of the CPU against 4.35% at 8,192 Hz), and re-enabling the RAM around every reload adds **44 T**, 4.3% of the reload, less than a tenth of the block. A bake keeps its bytes and its checksum across `gbcli power-cycle`, an 8,912-byte sample streams across the `$4000` bank boundary with **every one of 1,505 reloads byte-identical** to the packed file, and a write cut off before its checksum is **detected and discarded on the next boot** (the count returns to what it was). Two surprises for the plan. First, the reload's CPU cost is not the whole story: the DAC-off window is the sound, and keeping only the 16-byte copy inside it took the 256 Hz envelope buzz from **-20.2 dB to -25.7 dB** at no CPU cost. Second, the `NR32` drop Ben expected to hide the hard cut does the opposite in the emulator: the wave DAC's 4-bit offset becomes a DC step, and the drop **raises** both the step and the RMS at the cut (0.077 to 0.175 and 0.056 to 0.076 in the last run; 0.075 to 0.146 and 0.056 to 0.076 in the run before). The hard cut is the clean one, because the streaming reload already has a 348 T gap every block.

Evidence markers as in the design set: **[V]** verified against the source or a run named here, **[I]** inference with the reasoning shown.

## What was built

`spikes/s20/src/main.asm` is one MBC5 ROM with the reload loop of S17 extended four ways:

- **The arena.** A directory at the top of bank 3 ($7E00) and slots packed from $2000. Bank 0 ($0000-$1FFF) is left to the save game's slots, as design 05 ▸ Save/SRAM places them. The header is 16 bytes: magic `S20A`, version, count, next-free (u16 linear), free (u16), six zeroes. An entry is 8 bytes: offset (u16 linear), length (u16), patch hash (u16), checksum (u16). 62 entries fit. Offsets are **linear within the 32 KB** and translated to (bank, `$A000` + offset % 8192) at stream time, so a slot crosses a bank freely; slots are 16-byte aligned and 16-byte multiples, so a 16-byte reload never straddles a boundary.
- **The writer** checks that `next_free + length` fits before `$7E00`, reserves the entry (writes it with checksum 0 and publishes the count), copies the packed bytes from ROM while summing them, then writes the checksum last. A power loss before that last write leaves checksum 0.
- **The boot validator** accepts the magic and version or formats a blank arena, then walks every entry: bounds, 16-byte length, and a 16-bit sum (0 reading as 1); an invalid entry is cleared, the valid payloads are compacted down in id order, and a trailing invalid entry trims the count. A boot of this arena takes **0.149 s** from the boot handoff to the first sample [V, `local/s20/report.txt`, the power-cycle run's first wave write].
- **The stream** is S17's timer interrupt every 32 samples (16,384 T at 8,192 Hz): DAC off, 16 bytes to wave RAM, DAC on, retrigger. The bank/pointer bookkeeping is outside the DAC-off window (below), and a cut switches the read pointer and retriggers at a block boundary.
- **The song** is a 16-step pulse and noise pattern copied into WRAM at boot and stepped by the VBlank handler; it reads only `wSongPulse`/`wSongNoise` at `$C05D`/`$C06D`, so the SRAM window is never open for it.

The two samples are `make_data.py`'s: the C3 bass (4,096 samples, 2,064 B stored) and S17's C4 major pad (17,792 samples, 8,912 B stored), both 8,192 Hz. The bake here is a **copy from ROM**, not a rendered bake (S21's job); the hash is computed from the patch description in `make_data.py` and the checksum from the stored bytes.

## The reload, four ways [V]

All runs start from a blank cart, bake, and stream the bass (one bank, 128 blocks), so no crossing is in the measurement. The command, for each method M:

```
gbcli run build/s20.gb --session m --patch RunMode=$07 --patch RunMethod=$M \
  --patch RunSample=$00 --patch RunSong=$00 --frames 20
gbcli measure '$0050..MainLoop' --session m --iterations 32
```

The span is the timer vector, the dispatch, the ISR and `reti`; the dispatch is the same in all four, so the comparison is like with like.

| method | reload cost (T) | CPU at 8,192 Hz | delta |
|---|---|---|---|
| (a) ROM copy | **712.0** (712-712) | **4.35%** | — |
| (b) SRAM, RAM enabled once | **1,012.2** (1008-1076) | **6.18%** | +300.2 |
| (c) SRAM, enable + disable per reload | **1,056.2** (1052-1120) | **6.45%** | +44.0 over (b) |
| (d) SRAM, bank register per reload | **1,088.2** (1084-1152) | **6.64%** | +76.0 over (b) |

A block is 16,384 T, so a sample of N blocks costs N times the figure: the bass pass is 128 blocks (**129,562 T**) and the chord's first pass 406 blocks (150 prefix + 256 slice, **410,953 T**); a loop pass is 256 blocks (**259,123 T**).

The risk was "enabling and disabling RAM around each reload could cost more than the reload itself". **It does not:** the pair of writes is 44 T against a 1,012 T reload (4.3%), 0.27% of the block. Even the bank register on every reload adds only 76 T. The **SRAM address state**, not the enable, is where the +300 T goes: the window pointer, the linear position for the loop bounds, the bytes-to-the-bank-edge counter and the wrap compare. A leaner streamer that keeps the window in HL and a one-byte block countdown could move most of that, but the SP design here is the straightforward one and it still leaves 93.8% of the CPU.

## The gap is the sound: keep only the copy in the DAC-off window [V]

The first version turned the DAC off before all of the bank work and back on after it, so the silent window was **849.5 T** and the pad's 256 Hz envelope buzz was **-20.2 dB** — worse than S17's -26.0 dB. Moving the cut check, the bank switch, the window pointer and the wrap all outside the DAC-off window (the copy alone inside it) left the DAC off for **347.8 T** on every reload and took the buzz to **-25.7 dB** at the same 1,012 T CPU cost. The DAC-off window now has the same width as the ROM copy's (also 347.8 T), and the bank crossing and the loop wrap add **nothing**: 348 T at block 382 (the `$4000` crossing) and 348 T at block 405 (the wrap), against 348 T elsewhere. A production streamer should treat this as a rule: **the DAC-off window is the sound; the memory work belongs outside it.**

The remaining 2.7 dB between SRAM (-25.7) and this harness's ROM copy (-28.4) is the ISR body, not the memory: the SRAM body's bookkeeping before the copy shifts the reload about 150 T, so the gap cuts a different part of each 32-sample window. A one-block lookahead (read the next 16 bytes into a WRAM buffer after the trigger, copy the buffer to wave RAM inside the gap) would put the gap at the ROM's phase; it is not built here [I].

## A bake survives a power-cycle and plays like the ROM copy [V]

```
gbcli sav local/s20/good.sav --session bake
gbcli power-cycle --session pc --rom spikes/s20/build/s20.gb --sav local/s20/good.sav
gbcli run --to Start --session pc --frames 600 --checkpoint entry
gbcli run --at entry --session pc --patch RunMode=$02 --patch RunMethod=$01 \
  --patch RunSample=$01 --patch RunSong=$01 --frames 120 \
  --wav local/s20/pc-sram.wav --channels each --audio-log --json
```

The boot after the power-cycle reports `dir_ok=1, fresh=0, count=2, valid=2, dropped=0, free=13088, played=1`: the arena came from the `.sav`, not from a re-bake. The post-power-cycle SRAM run's wave-RAM writes and a fresh ROM-copy run's are **byte-identical for the first 477 blocks** (the SRAM run's whole 120 frames), address and value. `--audio-log` records every write with `effect=applied`; none is `wave_ram_while_playing`.

The `--at entry` checkpoint is how a post-power-cycle run skips the boot ROM's 84-frame logo animation without losing the battery: `run --from boot` rebuilds the machine and comes back to a **blank** cart (a gotcha this spike hit), while a checkpoint at `Start` keeps the battery and lets the next run patch the mode.

## A write cut off by a power-cycle is detected and discarded [V]

```
gbcli run build/s20.gb --session torn --patch RunMode=$04 --patch RunSong=$00 \
  --to TornStop --frames 120
gbcli sav local/s20/torn.sav --session torn
gbcli power-cycle --session torn-pc --rom build/s20.gb --sav local/s20/torn.sav
gbcli run --to MainLoop --session torn-pc --patch RunMode=$00 --patch RunSong=$00 --frames 600
```

At `TornStop` (before the checksum is published) the directory says **count 2, slot 1's checksum $0000**. After the power-cycle and boot it says **count=1, valid=1, dropped=1, free=22000, next=$2810**: the second slot is gone, its space reclaimed, and the count is back to the one slot that was there before that bake. The control (the same bake run past `TornStop`, then power-cycled) gives **count=2, valid=2, dropped=0, free=13088**.

A committed slot with one payload byte flipped (`gbcli poke 'sram:0x2825=$AA'`, then a power-cycle) gives the same rejection: **count=1, valid=1, dropped=1, free=22000**. So the checksum, not just the zero, does the work.

## A sample across the bank boundary, with no glitch [V]

The chord is 8,912 B. In slot 1 it starts at linear $2810, its payload at $2820, its loop at $3180-$417F: the `$4000` crossing is 6,112 B into the payload, inside the loop, so every loop pass crosses into bank 2 (384 B of it, 24 blocks) and the slot's last 174 blocks are stored there too. A 360-frame post-power-cycle run logs **1,505 reloads (24,080 wave-RAM writes)**. Reconstructing the expected stream from the packed header's own bounds (block 0 at the payload, wrap at prefix + slice) gives **0 mismatches**; the boundary is crossed at reloads **382, 638, 894, 1150, 1406** and the slice wraps at **405, 661, 917, 1173, 1429**. Every wave write is `applied` (no `wave_ram_while_playing`), the DAC-off window is 348 T at a crossing and at a wrap, and the WAV's peak is 392.8 Hz in both the SRAM and ROM runs.

That is how "no gap or repeat" was checked: the logged writes *are* the sample stream, and they equal the file block for block across the boundary; a repeat or a skipped block would show as a mismatch at the crossing. The WAV then has the same reload-rate buzz as the ROM copy's (-25.7 against -28.4 dB; S17's leaner ROM body is -26.0), which is the known streaming artifact, not a bank artifact.

## Deletion, the fallback, and the fit refusal [V]

Slots are variable-size and filled from $2000, and ids are positions that never renumber: deleting slot 0 leaves a hole, so a pattern naming slot 0 **falls back to the first usable slot** instead of silently playing the slot that moved into number 0.

- **Delete (mode 5):** before, 10,976 B used; after, `count=2, valid=1, dropped=1, free=15152`; the pattern named slot 0, the ROM played **slot 1** with `fallback=1`; slot 1's 8,912 B moved from $2810 to **$2000** and are byte-identical, and the fallback's 402 blocks equal the chord's payload. The 8,912-byte move is the delete's cost, a one-off behind an editor's progress bar.
- **Fit refusal (mode 6):** a request for `free + 1` bytes is refused (`wRefused=1`) and changes neither free (13,088 B), the count (2) nor the next offset ($4AE0).

## The cut, with and without the NR32 drop [V]

Two slots: the C4 pad held for 250 blocks (0.98 s), then the read pointer changes to the C3 bass and retriggers. Figures are on the wave alone (`RunSong 0`), high-passed by `scripts/wav_highpass.py` (SameBoy's accurate model), because gbcli's raw WAV has no high-pass and the wave DAC's 4-bit offset is DC.

| cut | largest step within 10 ms | largest step elsewhere | RMS at the cut (quiet 1 s earlier) |
|---|---|---|---|
| hard (no volume change) | **0.077** | 0.096 | 0.056 (0.016) |
| NR32 = 0 for two blocks (7.8 ms) | **0.175** | 0.120 | 0.076 (0.016) |

(The step figures move by a few percent between runs, because the cut's index against the 4x-upsampled WAV shifts a sample or two; the fade's larger step holds in every run.) The hard cut **does not click above the waveform's own steps**: every reload already turns the DAC off for 348 T, which zeroes the wave between blocks, and the bass starts at level 8 (its sine's zero). The `NR32 = 0` drop **adds** a transient: the muted blocks are not silence, because the wave DAC's unsigned 4-bit code 0 is a DC level, not zero, and the output's high-pass turns the mute step and the restore step into a thump. Listen to `local/fm/s20-cut-hard.wav` for a clean switch, and `s20-cut-fade.wav` for a hole and a bump. The clips are the mix (the WRAM melody and noise run under the wave), so the song is audible on both. **Recommendation: no NR32 drop; switch at the block boundary.**

## The song is in WRAM while the sample streams [V]

`wSongPulse` at `$C05D` holds `06 39 59 83 59 39 21 06 39 59 83 59 39 21 06 06` after boot; the VBlank handler reads it with `ld hl, wSongPulse; add hl, de`. `gbcli run --audio-summary` names the writers: `VBlankISR+$21/$25` write NR13/NR14 (13 notes in 2 s) and `VBlankISR+$2C/$30` write NR43/NR44, while `ReloadSram1` writes the wave RAM. The pulse sounds at -23.7 dBFS and the noise at -29.6 dBFS. Nothing in the song path addresses `$A000-$BFFF`, and no SRAM window is open for it.

## The directory, the capacity, and the save bank [V]/[I]

The arena data region is `$2000-$7DFF` with a save bank (**24,064 B**) and `$0000-$7DFF` without one (**32,256 B**); the directory at `$7E00-$7FFF` costs 512 B either way. Because a slot's size is known before baking — looped `(settle + slice + release) / 2` bytes, short `(hold + release) / 2` — the editor can show `wFree` and refuse a bake that does not fit, which this ROM does.

| budget | two 8,912-B pads | three 8,912-B pads | shorts |
|---|---|---|---|
| 24,064 B (a save bank) | 17,824 used, **6,240 free** | 26,736, **over by 2,672** | this spike's four (5,818 B) fit, 422 left; the plan's rounded ~6,550 B are over by 310 |
| 32,256 B (no save bank) | — | 26,736 used, **5,520 free** | three of the plan's four fit |

**The answer to the leaf's open question:** the save bank, not the directory, is the cost. Any `save_slots:` fills the design's first bank (its stride is what the bank leaves after the header and 2 bytes a slot, divided by N), so declaring any save game costs 8,192 B and leaves 24,064 B for samples; a sound toy that saves nothing keeps 32,256 B. With 8,912-B pads, 24,064 B holds two pads plus this spike's four shorts (the plan's rounded set is 310 B too big), and **not** three pads; three pads need the no-save arena or a pad near 8,000 B (three 8,000-B pads leave only **64 B** with a save bank, so no shorts). This is the decision leaf's trade: **three chords or a save game, plus shorts.**

Ids are positions and never renumber, so deleting a slot in the middle leaves a hole and burns an entry; 62 entries is ample for the plan's pads and shorts, but a long editing session should rebuild the arena to reclaim ids [I]. The checksum is a 16-bit sum (0 read as 1), chosen to be cheap: it catches a torn write and a flipped byte, not a deliberate forgery [I].

## Limits

- **The emulator is the only evidence.** SameBoy's `dmg-b` model is not hardware, and both the reload's buzz and the cut's click are things emulators get wrong; S17b's DMG is the ear. The NR32 result in particular needs Ben's ear: the emulator makes the mute a DC step, which the DMG's analog path may soften differently.
- The bake is a ROM copy, not a render. S21 bakes in slices with a progress bar; this spike proves the store, the checksum, the stream and the cut, not the renderer or its timing.
- gbcli's raw WAV has no high-pass, so a wave DAC offset shows as DC. Every audio figure here is on the high-passed WAV, as S17's were.
- A power loss inside the 16-byte header write can lose the slot it was publishing (the count or next-free may not have landed) but cannot make a wrong sample playable: every entry's checksum is checked before its bytes are used, and the compaction recomputes next-free from the entries. A torn slot write is the case tested above.
- The bank-0 save area is reserved but not written by a save game here; the language's tagged save format and the arena coexisting in one 32 KB cart is the decision leaf's integration, not this spike's.
- The first version's 849 T DAC-off window is recorded above (and the fix with it) so the rule survives the code.

## Reproduce

```
python3 -B -I spikes/s20/make_data.py
/Users/ben/git/gbcli/target-p9/debug/gbcli build spikes/s20
python3 -B -I spikes/s20/run.py          # finds the sibling gbcli, or set LDH_GBCLI
```

`run.py` drives every case above: the bake and its checksums, the four measurements, the power-cycle comparison, the bank-crossing reconstruction, the torn and corrupted writes, the delete/fallback, the fit refusal, the two cuts (with the song off for the figures and on for the clips) and the song's writer PCs. The report is `local/s20/report.txt`; the cut clips are `local/fm/s20-cut-hard.wav` and `local/fm/s20-cut-fade.wav`.
