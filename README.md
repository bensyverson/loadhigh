# LoadHigh

A simple language for making Game Boy games, built so AI helpers can write them well.

LoadHigh (`ldh` for short) describes a Game Boy or Game Boy Color game the way a designer thinks about it. A game is the things in it, the rules they follow, and scripts that unfold over time: "wait 60 frames, then serve the ball", or "show a menu, and if the player picks FIGHT, choose a target". The `ldh` tool will check a game, suggest fixes, let you play it on your computer before it's ever built, and compile it into a real Game Boy ROM. Under the hood it builds and runs that ROM with [gbcli](../gbcli/), and it proves the ROM behaves exactly like the game you wrote.

**Status: early implementation.** `ldh check` and `ldh help` work (`cargo run -p ldh`), and so do `ldh run`, `ldh trace` and `ldh test` on the interpreter, and `ldh build`, `ldh measure` and `ldh budget` for ROMs; `ldh fmt` rewrites a game in its canonical form, and `ldh fix` applies the fixes `ldh check` and `ldh lint` print. Pong, a platformer, Sokoban, a side-scroller and a short adventure in English and Japanese (its fonts imported from Misaki) build into Game Boy ROMs that behave exactly like the interpreter on their tests; the music driver, tileset art and the built-in font's tiles are not built into ROMs yet. Building the toolchain fetches the private [gbcli](../gbcli/) repo over SSH, so it needs access to it and `net.git-fetch-with-cli = true` under `[net]` in `~/.cargo/config.toml`. The language was designed and de-risked first: notation experiments, a semantics draft, a design deep dive, an independent review, and spikes with pass/fail criteria written in advance. On 2026-11-09 the [conviction review](project/2026-11-09-conviction-review.md) found every risk answered, and implementation of edition 1 begins.

## What a game looks like (draft syntax)

```
scene Title:
  center("PONG", 6)
  center("PRESS START", 12)
  wait press start
  goto Play
```

## Learn more

- [project/2026-11-07-decision-loadhigh.md](project/2026-11-07-decision-loadhigh.md): what was decided and why
- [project/2026-11-07-loadhigh-design-plan.md](project/2026-11-07-loadhigh-design-plan.md): the current plan
- [project/2026-11-07-notation-bakeoff-findings.md](project/2026-11-07-notation-bakeoff-findings.md): how we chose this approach, by writing nine games in five notations
- [project/2026-11-07-frame-semantics.md](project/2026-11-07-frame-semantics.md): the draft of what a LoadHigh game means, tick by tick

## Credits and license

By Ben Syverson. MIT license; see [LICENSE](LICENSE).
