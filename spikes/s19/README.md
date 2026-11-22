# Spike S19: the S18 render loop in compiled LoadHigh

The workstation of the leaf: `probe.py` writes `bake.ldh`, the S18 loop's shape
in LoadHigh. What it establishes so far:

- **The language says it**: `ldh check spikes/s19` is silent on a 256-entry
  `i8` sine table, a 1,276-entry `u16` quarter-square table, a 2,700-byte
  `var` buffer, 16-bit phase arithmetic with `i16` products, and a `task` that
  `wait`s every 16 samples.
- **It compiles**: `LDH_GBCLI=… ldh build spikes/s19` writes `build/s19.gb`.

What is not done: the program has no start, so nothing runs; the measure
against S18's 1,138 M-cycles a sample (the pad, Ctrl 8) needs the task driven
by a scene, and the language gaps the probe met (every `while` needs `max`; no
pointers; state reached by name only) still go to `project/backlog.md` in the
leaf's own pass.
