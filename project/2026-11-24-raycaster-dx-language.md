# Raycaster DX: the language and std

## Natural
- Folder-as-program: `ray.ldh` (kernel), `tables.ldh`, `raycaster.ldh`, `tests.ldh` needed no imports; procs, `let` tables and canvases are global. A kernel "module" is a file.
- `canvas` + `vline`/`plot`/`blit` is a good fit for a software renderer; delta-redrawing a column is a few lines. `hline`/`vline` inclusive ends and silent clipping were right.
- `let T: u16[255] = [for i in 0..255: expr]` with sin/cos/min/abs is a good way to build trig and reciprocal tables. Wrapping ops (`+%`) made angle math pleasant. `while c max N` is a sound DDA loop shape.
- Tests: `hold up for 20`, `expect pos_x == 624`, reading array elements, `shown("SE")` all ran on both executors.

## Missing / hurt
- Fixed point: `fx` tops out at 127.996, so `256 / cos` needed `px` and the cast dance `256 / (max(abs(cos(i as u8)), 0.0625) as px)`. Trig returns fx; there is no integer sin/cos table type, so I built `COS256: i16` by `(cos(i) as px) * 256 + 0.5`. A `sin256(a)` returning i16 would have saved three tables.
- No `round` in the backend as a value (see tooling note); `(x + 0.5) as T` floors correctly for negatives.
- Table length limit: comprehension to 256 not lowered; angle tables are 255 long and every index is `min(a, 254)`, costing a cycle count and a wrong value at angle 255.
- No 16x16 multiply cheaper than ~250 M-cycles and no u16 divide worth using; I restructured the ray math to avoid `u32` (`MulU16` ~250, `Mul32` ~80 per byte step): `(d >> 4) * corr >> 4` for perpendicular distance. A `mulhi`/shift-add intrinsic would help a raycaster; so would asm for the DDA (not tried).
- Variable shifts are loops: `(MAZE[y] >> x) & 1` cost far more than `MAZE[(y << 4) | x]`. The language gives no hint that `>>` by a variable is slow.
- Bit-packed rows were natural to write but a 256-entry byte table was faster; a literal 256-element array is fine (only comprehensions hit the 256 limit).
- `while` in a proc needs a condition, so an infinite DDA is `while true max 24`.
- Reserved words bite: `back` as a parameter name.
- An `inout`/return of several values from a proc is not needed because globals work; I used `hit_d`, `hit_side`, `hit_u` as globals, which is the idiomatic workaround for multi-value returns. A record return would be clearer; I did not try it for cost.
- `match o { 0 => ..., _ => ... }` on an integer worked.
- No way to draw a canvas to the interpreter's screenshot, so interpreter visual debugging of a renderer is impossible; I checked heights through `ptop`/`pbot` arrays and the ROM by gbcli shots.
- `blit` of a canvas inside `cut` plus `fill` and loops in the cut: free of budget, as documented, and handy for setup.

## Workarounds written
- `min(a, 254)` angle index; `(x + 0.5) as u16` rounding; px-typed reciprocal; per-column memory arrays (`ptop`/`pbot`/`pink`) for delta drawing; `0..255` loops.
