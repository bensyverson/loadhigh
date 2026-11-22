# Spike S17e: is a halt-paced, cycle-exact wave stream feasible?

Leaf `NfomeB`. This folder is deleted when the synth spikes end.

Step 1 (done in SameBoy, DMG pending): which byte does a landed write replace, and
does the production rate (x = 1792) land at all?

```
gbcli build spikes/s17e                    # build/s17e.gb: S17d's probe at x = 1792 (RunX patchable)
python3 -B -I spikes/s17e/emu_map.py       # SameBoy: every phase over four byte periods (x = 1793, s17d's ROM)
python3 -B -I spikes/s17e/emu_map.py --x1792   # the same on s17e's ROM
python3 -B -I spikes/s17e/run.py           # SameBoy's buzz levels; the DMG's ROMs in local/s17e/dmg/
python3 -B -I spikes/s17e/run.py --take DIR   # Ben's recordings, with plain.wav beside them
```

SameBoy: at x = 1793 one 4 T phase per byte period lands (368, 1,388, 2,408, 3,428 T),
on byte 0, 1, 2, 3 in turn although the writer always addresses byte 0, so a write
replaces the byte the channel is fetching. At x = 1792 nothing lands at any of 1,020
phases: every fetch is on one 4 T residue the CPU cannot reach.
