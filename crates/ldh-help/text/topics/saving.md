# Saving to the cartridge

Nothing is saved or loaded by itself: at power-on a saved var takes its
initializer until the game calls restore. Only top-level vars can be saved;
keep a sprite part's look in one and assign it back after restore.

  var best: u16 = 0 saved   join the save record
  save(0)                   write the record to slot 0
  restore(0)                load slot 0; true if it held a good save
  has_save(0)               does slot 0 hold one? (a blank or damaged one: no)
  game Hi { target: dmg, edition: 1, sram: 8192 }   a battery cartridge
  game Toy { target: dmg, edition: 1, rom: 32k }    32 KB, no mapper, no RAM
  game Hi { …, sram: 8192, save_slots: 3 }          3 slots that stay put

A slot is a u8. save and restore are procs: call them as statements or as
the whole right side, let ok = restore(0).

What ties a save to a build: each var's name and type. Loading an older
build's save,
  game renamed, vars reordered  all restored
  var renamed, or type changed  skipped: it keeps its value
  var added                     keeps its value
  var removed                   its record is ignored
and restore is true even when every var is skipped. A saved text restores a
blank for each character the loading build's texts never show, so an update
can cost a saved name letters. A type changes too when its record, enum or
union is renamed, a field or a member is renamed, added, removed or reordered,
an array is resized, or (a map var) a map is added, removed, renamed or
reordered. A canvas goes by name and size. The next save writes only this
build's vars. Nothing in a .sav says which game wrote it; an emulator
usually finds it by the ROM's file name (ldh help build).

Slots: the save RAM notes the slot count and size it was written with, and
has_save and restore read by those. But the first save by a build with
another count or size empties every other slot.
  save_slots: and sram: unchanged   same: slots keep, however vars change
  no save_slots:                    adding, removing or resizing a saved
                                    var changes them
  save_slots: or sram: changed      changes them; a smaller sram: may lose
                                    every slot

To test a save, a test block can say sav "slot0.sav" (a battery file, sram:
bytes long, its path from that .ldh's folder) and power_cycle (restart; only
the cartridge memory survives).

Cost: a record is copied byte for byte and checked. With one small var,
save is about 2,900 M-cycles (a tick is 17,556) and restore and has_save
about 700. A 128 by 96 canvas (3 KB) makes save and restore about 97,000
each, five frames in one tick (do them in a cut); has_save stays about 700.
ldh measure --keys-file keys.txt, with keys that save and load, shows yours.

```ldh
game Saving { target: dmg, edition: 1, sram: 8192, save_slots: 1 }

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
