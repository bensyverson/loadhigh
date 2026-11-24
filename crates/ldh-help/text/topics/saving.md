# Saving to the cartridge

A var marked saved belongs to the save record. Nothing is saved or loaded
by itself: at power-on a saved var takes its initializer, like any var,
until the game calls restore.

  var best: u16 = 0 saved   join the save record
  save(0)                   write the record to slot 0
  restore(0)                load slot 0; true if it held a good save
  has_save(0)               does slot 0 hold one?
  game Hi { target: dmg, edition: 1, sram: 8192 }   a battery cartridge
  game Toy { target: dmg, edition: 1, rom: 32k }    32 KB, no mapper, no RAM
  game Hi { …, sram: 8192, save_slots: 3 }         3 slots that stay put

The record is laid out for you and carries a check value, so a blank or
damaged slot reads as no save: has_save and restore give false.
With save_slots: N each slot keeps its place when an update adds saved
vars; without it the slot count follows the saved vars and canvases.
A slot is a u8. save and restore are procs: call them as statements
or as the whole right side, let ok = restore(0).

Only top-level vars can be saved. Scene and actor fields reset anyway, and
a sprite part's look is not saved: keep it in a saved var and assign it
back after restore.

To test a save, a test block can load a save file and cut the power:
  sav "slot0.sav"           start the test from this battery file
  power_cycle               restart; only the cartridge memory survives
The path is read from the folder of the .ldh file the test is in, and the
file must be the game's sram: bytes long, as the ROM's .sav is.
ldh run takes --sav f the same way.

Cost: a record is copied byte for byte and checked, so it grows with what
is saved. With one small var, save is about 3,200 M-cycles (a tick is
17,556) and restore and has_save about 700. A saved canvas dominates: with
a 128 by 96 one (3 KB), save and restore are each about 97,000, five
frames, in one tick that no other work shares (do them in a cut), and
has_save stays about 700. ldh measure --keys-file keys.txt, with keys that
press the save and the load, shows yours.

Traps: restore without has_save first is flagged; check its bool. A saved
var changed but never passed to save is lost at power-off. Only a game with
sram: gets a battery cartridge; a rom: 32k one can save nothing.

```ldh
game Saving { target: dmg, edition: 1, sram: 8192 }

var best: u16 = 0 saved
var runs: u8 = 0 saved

scene Title {
  if has_save(0) {
    let ok = restore(0)
    if !ok { center("SAVE LOST", 10) }
  }
  center("BEST {best}", 6)
  center("RUNS {runs}", 8)
  wait press a
  runs +|= 1
  best = max(best, runs as u16)
  save(0)
  goto Title
}

start Title

test S1 "a save survives the power" in Title {
  press a
  power_cycle
  tick 2
  expect runs == 1
}
```

Codes: L-SAVE-WITHOUT-HAS, D-SAVE-NEEDS-SRAM, D-NO-SAVE-RAM, D-SRAM-SIZE, D-SAVE-SLOTS
See also: tests, types
