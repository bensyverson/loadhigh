# Decision: LoadHigh, built in Rust, earned by spikes (2026-11-07)

Ruled by Ben on 2026-11-07, after the bake-off ([findings](2026-11-07-notation-bakeoff-findings.md)), the [frame semantics](2026-11-07-frame-semantics.md) and the [surface comparison](2026-11-07-surface-comparison.md).

## Rulings

1. **The game model is a purpose-built language, the evolution of the bake-off's "Tick", absorbing the best ideas from TypeScript.**
   - **Why not TypeScript:** Gen-TS was set aside because a "Game Boy-safe" TypeScript subset has a boundary agents keep falling off. The main thread's own Gen-TS excerpts used growing arrays, spread allocation and capturing closures, all ordinary TypeScript that a Game Boy can't run.
   - **The aim:** "the world's best language for designing Game Boy games", where the language's boundary *is* the hardware's boundary.
   - **Ideas taken from TypeScript:** static types with inference, records, enums, tagged unions with exhaustive `match`, a type-enforced line between code that can wait and code that can't, template strings, typed constant tables and modules. These are spelled with familiar syntax wherever the meaning matches.
2. **Name: LoadHigh.** The short form is `ldh`: the command (`ldh check`, `ldh fix`, …) and the file extension (`.ldh`).
   - **The pun:** load *high* level; on the Game Boy, `ldh` reaches high memory and the hardware registers.
   - **Rejected names and why:**
     - Tick: `.tick` is TICKscript's extension, the `tick` crate is taken, and two other languages already use the name.
     - Pak: `.pak` is a common archive extension, and the crate is taken.
     - Stat: collides with `/usr/bin/stat`.
     - HL: an existing language and a taken crate.
     - SM83: the CPU's own name.
     - Vblank: too technical.
     - RD1 and Okada: Ben's later suggestions, not chosen.
   - **Checks done:** crates.io names, existing languages and file extensions, all on 2026-11-07. No trademark search was done.
3. **The tooling is Rust,** a sibling to [gbcli](../../gbcli/), which is the oracle's other side: gbcli runs the ROM, the LoadHigh interpreter runs the source, and their state traces are compared at tick boundaries.
4. **The tooling is agent-first**, following the house CLI guidelines (`agents-md/modules/cli-design.md`), with helpers on top of the compiler: a linter (clippy-like), automatic fixes and migrations (`go fix`-like), and a formatter.
5. **Confidence before implementation.** In order:
   1. a deep-dive design by a Fable agent;
   2. an independent review by an agent on a different model (Opus);
   3. spikes and POCs, each with pass/fail criteria written before it runs;
   4. a conviction review.

   No production implementation starts until every risk in the design's risk register has evidence.
6. **The repo becomes `loadhigh`.** There is no remote; rename the folder at a session boundary. Dated docs written before this ruling keep "gbhl" as point-in-time records.
