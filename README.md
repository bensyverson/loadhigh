# LoadHigh

A simple language for making Game Boy games, built so AI helpers can write them well.

LoadHigh (`ldh` for short) describes a Game Boy or Game Boy Color game the way a designer thinks about it: the things in it, the rules they follow, and scripts that unfold over time, such as "wait 60 frames, then serve the ball". The `ldh` tool checks a game, suggests fixes, lets you play it on your computer before it is built, and compiles it into a real Game Boy ROM. It builds and runs the ROM with [gbcli](../gbcli/), and tests can check that the ROM behaves exactly like the game you wrote.

**Status: edition 1 complete.** `ldh` checks, runs, tests, measures and builds LoadHigh games for the DMG. Pong, a platformer, Sokoban, a side-scroller, a short adventure in English and Japanese, and the RPG build into ROMs that agree with the interpreter on their tests; a frozen copy of the music app passes on both executors. The game itself now lives in its own repo, [stuffieshuffle](../stuffieshuffle/). `ldh` prints the verbs that work today when run with no arguments.

## Install

`ldh` is a Rust program. Install it from a checkout into `~/.local/bin` (put that on your `PATH`):

```
cargo install --path crates/ldh --root ~/.local --locked
```

Run the same line to update; add `--force` if an `ldh` you copied there by hand is in the way. While working on the toolchain, `cargo run -q --bin ldh -- VERB` works from the repo.

Checking, running and testing on the interpreter need nothing else. Building a ROM, `--shot`, `ldh measure` and `ldh test --on rom` need `gbcli` and [RGBDS](https://rgbds.gbdev.io/) (gbcli's installation steps are in its README). `ldh` runs the binary named by the `LDH_GBCLI` environment variable, or else `gbcli` on your `PATH`. The toolchain's own build fetches gbcli's protocol crate from GitHub over SSH, so it needs an SSH key GitHub accepts.

## Quick start

A game is one `.ldh` file. Save this as `hello.ldh`:

```
game Hello { target: dmg, edition: 1 }

var score: u8 = 0

scene Title {
  center("HELLO", 6)
  center("PRESS START", 12)
  wait press start
  goto Play
}

scene Play {
  text "SCORE {score}" at (1, 0)
  loop {
    wait 60
    score += 1
    text "SCORE {score}" at (1, 0)
  }
}

start Title

test T1 "Start leaves the title" {
  expect within 1: shown("HELLO")
  press start
  expect within 2: shown("SCORE 0")
}
```

```
ldh check hello.ldh      # find mistakes, with fixes
ldh test hello.ldh       # run its tests on the interpreter
ldh run hello.ldh --keys START@30   # play 600 ticks, press Start at tick 30
```

Actors are the things that move. This one is adapted from Pong:

```
sprite ball 8x8 (dot)

actor Ball 8x8 sprite ball {
  vx: i8 = 1
  every frame {
    pos.x += vx as px
    if pos.x <= 0 && vx < 0 || pos.x >= 152 && vx > 0 {
      vx = -vx
    }
  }
}
```

The example games are in [examples/](examples/). To build one into a ROM and check it on both the interpreter and the ROM:

```
ldh build examples/pong
ldh test examples/pong --on both
```

The ROM lands in `examples/pong/build/pong.gb`. `ldh help` lists the topics (`ldh help scenes`, `ldh help actors`, `ldh help recipes`), and `ldh VERB --help` gives each verb a worked example. Other verbs: `trace`, `measure`, `budget`, `fmt`, `lint` and `fix`.

## Learn more

- [project/design/](project/design/): the language and toolchain design, one part per topic (language, grammar, types, semantics, compilation, command line)
- [scripts/README.md](scripts/README.md): the analysis tooling, script by script
- [fixtures/README.md](fixtures/README.md): the frozen test data the Rust crates must reproduce
- [project/2026-11-28-edition-1-closure.md](project/2026-11-28-edition-1-closure.md): what edition 1's gate measured, and what was moved after it
- [project/2026-11-07-decision-loadhigh.md](project/2026-11-07-decision-loadhigh.md): what was decided and why
- [project/2026-11-07-notation-bakeoff-findings.md](project/2026-11-07-notation-bakeoff-findings.md): how the notation was chosen, by writing nine games in five notations

## Credits and license

By Ben Syverson. MIT license; see [LICENSE](LICENSE).
