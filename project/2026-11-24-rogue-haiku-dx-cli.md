# Haiku rogue: DX findings on the CLI and help text

Written by a builder working from `ldh help` and the README only (2026-11-24). Built with `cargo build -p ldh`, run as `target/debug/ldh`. Game: `examples/haiku-rogue/`. Every finding gives what I tried, the exact output, and what I expected.

## What was clear

- `ldh help` with no topic lists the topics and the exit codes in one screen. Choosing topics by name (`scripts`, `waiting`, `drawing`, `scenes`, `tests`) was easy, and each topic ends with a worked program and a `Codes:` line. That was enough to write the field, the lair and the tests without any other source.
- `ldh help recipes floor` gave the seeded-generation pattern (`rng ... seeded`, `gen.reseed(seed)`, `has_save` / `restore`) that the game needed; `ldh help recipes scroll` and `ldh help std wipes` gave the camera and the veil.
- `ldh check`, `ldh test`, `ldh run --shot`, `ldh build` and `ldh test --on both` each did what their `--help` said. The `--on rom` failure paths named the statement that failed.
- `ldh test` errors gave the file, line and the test's own statement, which made the test-writing loop short.

## What misled me or failed

1. **`ldh build` refused a valid program with a remedy that is a detour.** I had a `ram` map read by an actor that also ran in another scene. Output:
   ```
   ldh: unsupported: examples/haiku-rogue/rogue.ldh:218: the backend does not lower a `props_at` of `ram` map `world` from code that can run in scene `Lair`, which does not show it (its shadow is the showing scene's memory) yet
   remedy: ldh run examples/haiku-rogue runs it on the interpreter, which the backend is catching up to
   ```
   Expected: a build error I can fix in the source (the help says a build fails "cleanly" in other cases), or at least a note that the fix is to keep the map's readers in scenes that show it. The remedy only says to skip the build. See the language report for the fix I used.

2. **`ldh budget --wram` does not do what its help says for an over-full WRAM.** The help says `--wram` "prints wram over ... and exits 1". On a 64 by 64 `ram` map it printed only:
   ```
   ldh: unsupported: the backend does not lower a program whose state overruns WRAM yet
   remedy: ldh run examples/haiku-rogue runs it on the interpreter, which the backend is catching up to
   ```
   The same over-full state printed a full `wram over` report for 64 by 56 (`the write queue needs 1,152 bytes in one piece ...`). Expected: the same report at every size. The remedy again points at `ldh run`, which does not tell me the map is too big.

3. **The help does not say how big a `ram` map may be.** `ldh help drawing` says "ram keeps a copy in RAM" and nothing about the limit. I found 64 by 48 by trial (64 by 56 is over; see above). Expected: a line in `ldh help drawing` or `ldh help hardware` giving the WRAM cost of a `ram` map (bytes per cell, and that the shadow is a second copy). I wrote the sizing probe myself (see the tooling report).

4. **The write-budget error does not point at the cause I hit.** A generation loop of 64 `settile` calls per tick (no yield inside the row) gave:
   ```
   G1 error "a new game lays a rock border"
     examples/haiku-rogue/rogue.ldh:337:3: tick 80
     a debug check fired in tick 1: the tick's background writes did not all fit the write budget, so the screen tore outside `allow tear`
   ```
   The message names the screen tear, not the `settile` calls. Expected: the offending statement's line, or a count ("64 settile calls cost N bytes; the budget is about 170"). Fix was a `yield` every 16 cells; `ldh help drawing` gives the 170-byte budget but not the cost of `settile`, so I found the number by trial.

5. **The camera error names the wrong thing.** Before I set the camera at the start of the scene, the first full-screen move gave:
   ```
   a debug check fired in tick 257: the screen showed map column 32 before the camera streamer had drawn it: the camera moved faster than the write budget streams
   ```
   The camera had not moved faster; it had never been set before the scene's generation ran. Expected: "the camera was set after the first tick" or similar. The fix was one line (`camera = framing.centered(hero_at, WORLD_PX)` before the generation task).

6. **A test's `set` on an actor that is not yet spawned says "no longer live".**
   ```
   a debug check fired in the test's own statements before tick 120: a field read or written through an actor that is no longer live
   ```
   The actor was never spawned (the generation had not finished). Expected: "not spawned yet". I fixed it by ticking first.

7. **`ldh fmt --check` names the file and gives no difference.** After my edits it printed `examples/haiku-rogue/rogue.ldh` and exited 0. I ran `ldh fmt` and it was clean. Expected: the exit code should say the file is unformatted (it printed 0 here), or the diff should print. Note the exit code looked wrong to me; I did not verify it further.

8. **An unexplained "modified 1 file" notice.** After `ldh check`, after `ldh build` and after `ldh test --on both`, the tool reported `This command modified 1 file you've previously read: examples/haiku-rogue/rogue.ldh`. My own `sed` edit explains the first one. I could not tell what the others changed; `fmt --check` afterwards showed the file unformatted, which suggests a write during build or test. Expected: nothing written by `check`, `build` or `test`. Worth a look.

9. **`ldh new` is listed but not built.** `ldh help` lists `new` among the act verbs, but the "Built so far" line leaves it out. I made the folder by hand. I did not try `ldh new` itself.

## What was missing

- A list of what each `ldh` verb writes (the `build/` folder, the `.sav`, any rev lines). `build/` appeared in the game folder with no note.
- A short "limits" topic: map size, sprite count per line, pool and actor counts, and how many writes one tick can afford, in one place. Each number is in a different topic.
- The verbs `ldh help` calls "act" were not explained beyond their names (the help says a verb "is not built yet" but only for the other verbs).
