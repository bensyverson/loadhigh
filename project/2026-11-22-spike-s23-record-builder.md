# S23: the on-device record builder (2026-11-22)

A patch (an instrument), a tonic and 1 to 3 signed semitone offsets become the 43-byte case records the bake loads, built on the device in integers and a ROM note table. Code: `spikes/s22/include/records.asm` (bank 15; `RunMode` 7 waits for `wBGo`, builds, sets `wBDone`). The PC's model of every step: `spikes/s22/records.py`.

## How it works

- **Table:** `include/notes.bin`, 25 detunes (-12 to +12 cents) by 85 notes (C1 to C8), one 16-bit phase increment each, made by the PC's own `fm.phase_inc(freq * 2^(cents/1200))` (4,250 bytes). Frequencies are equal temperament from A440; the older `fm.NOTES` constants (C4 = 261.63) give the same snapped increments for the pad and pluck16, so no golden moved.
- **Per voice:** `q = max(1, (inc + 4 den) / (8 den))`; a detuned voice whose `q` equals the undetuned `q` moves one step off (down if flat, up if sharp); `car = q * 8 den`, `mod = q * 8 num`. Limits the builder enforces: den 1 to 15, num 1 to 31, detune within +-12, a modulator under 65,536 (error 2), a note on the table (error 1).
- **Grid rule:** settle = the longest attack + decay of any envelope rounded UP to 16; hold = settle + 8,192; release = the longest release of any envelope rounded UP to 16; total = hold + release; 65,536 or more is error 4. No envelope's own lengths change; rounding up holds the sustain a few samples longer.
- **Floor:** C1, by Ben's ear (snapped C1 is +15.6 cents on the tonic, up to -34 on the intervals; a 16,384-sample slice would halve it).
- Error 3 (a carrier out of range) cannot happen on the table's span; it is defense.

## Checks (all green 2026-11-22)

- `python3 -B -I spikes/s22/records_check.py`: the integer model equals the float reference on 25,500 note x detune x ratio x voice-count cases (688 refusals agree), and equals `cases0-2.bin` for the pad and pluck16.
- `python3 -B -I spikes/s22/build_check.py [N]`: the ROM equals the model on the pad and pluck16 chords (byte for byte against the shipped `cases*.bin`), 11 hand-made edge cases (C1 detuned pair, table edges, each length limit) and N random patches (default 60; 100 run). A mutant (`sub 1` to `sub 2` in the flat nudge) fails it.
- `bake.py 0 1 16 1` still matches the Ctrl 16 golden (0 bytes differ).
