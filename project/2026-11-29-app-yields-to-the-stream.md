# The app yields to the stream, and what is left at the wall (leaf `a5SD72`)

Main `182305c4`, 2026-11-29. The part-stream stack (leaf `rilP2r`) landed with this session's app
change; this note records the two sweeps before and after, the price of asking a sprite's `pending`,
and the ticks that still drop a frame and why they are not the stream's.

## The numbers

`cargo test -p ldh --test it -- --ignored music_ticks_rom::` with
`LDH_GBCLI=/opt/homebrew/bin/gbcli`; the composed 8-note song (`scripts/music_song.py … 2 2 2 2`),
gbcli `--frame-budget`, the test's own key scripts.

| tree | row change | transition sweep | Options>Chooser / Flair>Chooser / Chooser>Stage / Options>Stage |
|---|---|---|---|
| main `182305c4` | 40 | 26 | 5 / 0 / 8 / 13 |
| the stack (`e6d4bc82`), no app change | 1 (frame 482) | 35 | 11 / 0 / 8 / 15 |
| the stack + the yield (`8732ad21`) | 1 (frame 482) | 25 | 2 / 1 / 8 / 14 |

> **Corrected (same session, after the pre-release suite):** the eight-note scene change is **not**
> green. It reads one lagging frame, at frame 128 — eight ticks after the press, the tick the fade
> lands — where `clock.fresh` is 0 and the sound image's marks are clear at the tick's start, so the
> part stream is not gated off it and nothing is `pending` to yield to. The entry's own work is that
> frame (the map clear, the first streamed tiles and the new scene's start), the same class as
> `3H14Tr`; an earlier reading of the same test as green was wrong, and the commit message of
> `8732ad21` repeats it.

## What the yield is

`landing` is set where a look may stream — `wear`, and the Stage, Chooser and Flair starts that
spawn or show the band — and `draw_budget` returns 0 until `awaiting()` reads false. The scenes'
starts already wait for `!loading`, so the yield covers what `loading` cannot: the parts a scene
start's set or a row's new creature leaves streaming after the tileset has landed.

The check is gated on `landing` because `sprite.pending` is expensive: `gbcli measure
PartsPending..PartsPending` reads **206 M-cycles** a call (it maps the store's bank and walks the
sprite's parts), so the four portraits are 824 M a tick. Read every tick that cost broke the row
sweep (1 -> 8 lag frames) and turned the eight-note pattern turn red; asked only while a look may
be landing it costs nothing in a steady screen. The every-tick variant is the fallback if the
kernel ever offers a cheap "any part waiting" read (`wPartsTmp + PT_BUSY` already is one, in the
cartridge, with no way to ask from the program).

Two rejected variants, both measured: `loading` alone in the budget changed nothing (the starts
already gate on it), and a `last_fresh` yield (the tick after a note start draws nothing too) also
changed nothing.

## The ticks that remain

Every lagging tick of both sweeps reads `clock.fresh` = 1 with `vars.sound.pending[0..4]` all 0 at
its start (`gbcli run --read` at frame 2834 of the sweep), so the part stream is gated off it and
`draw_budget` is already 0. `gbcli run --profile` on that tick:

| routine | M-cycles a tick |
|---|---|
| `run` (the app's tick) | 4,488 |
| `ObjActor` for the four 32x32 portraits | 2,420 (605 a sprite, the OAM table every tick) |
| `awake` | 1,312 |
| `sequencer.perform`, four voices | 1,048 |
| `sign()`, on the tick after a pattern turn | 3,461 (13,844 T, one call) |

The Stage's steady tick with four actors sits at the 17,556-M wall, so the sweeps read phases of it:
±1 frame between trees. Clearing it is the app's own tick, filed as leaf `3H14Tr`.

## What the app's `pending` exposed

The app is the first program to read `sprite.pending`, and the ROM test on both executors reported
`lead.pending` 1 on the ROM and 0 on the interpreter from the second a scene entry brought the band
back. The cause was in the model, not the cartridge: `PartsSeamless` queues a newly held sprite's
first part's tiles on top of the stream set (04 §7 ▸ Sprite parts, Revision 1964; question 853 (b)),
while `ldh-interp`'s `set_started` took the set's slots as loaded and marked every slot of the
sprite at once. The two agreed on pixels — the same art lands either way — so no comparison had
noticed; they disagreed on whether anything is pending.

Fixed in `crates/ldh-interp/src/parts.rs ▸ set_started`: the first part's tiles wait whether or not
a set carries the slots, which is what the cartridge does. `parts::a_seamless_entry_queues_the_held_sprites_first_part`
is the regression (red first: `pending` never read true), and rv90/rv91's three probes now read the
counts the cartridge produces (the entry's 8 on top of the set's 20, retargeted rather than doubled).

The lesson for anyone reading `pending` next: it is exact now, and the interpreter's parts model is
the only place that can lie about it, since the comparison is pixels unless a program acts on it.
