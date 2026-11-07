# LoadHigh: the language

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md). Grammar: [02-grammar.md](02-grammar.md). Types: [03-types.md](03-types.md). Meaning: [04-semantics.md](04-semantics.md).

Evidence markers used throughout the design set: **[V]** verified against a source named in the text, **[R]** recollection (to be checked before anyone relies on it), **[I]** inference from the evidence.

## Goals

1. **The language's boundary is the hardware's boundary.** Anything that parses and type-checks compiles to a ROM that fits the Game Boy's memory and, with the budgets reported, its time. There is no "Game Boy-safe subset" to fall off ([decision ruling 1](../2026-11-07-decision-loadhigh.md)).
2. **Sequences read like the spec.** Waiting is a statement, so serves, banners, dialogue, boss phases and battle rounds are straight-line code. This is the bake-off's headline finding: Tick came out at 0.53–0.65× C's size, with the win concentrated in sequences ([findings](../2026-11-07-notation-bakeoff-findings.md) ▸ Headline, Round 2 ▸ Size).
3. **One meaning.** Order within a tick, arithmetic, literals, `sin` and `rand` are defined to the bit, so the interpreter and the ROM agree at every tick boundary. The bake-off agents' consistent 3/5 on "a compiler could run it" was about undefined rules, not the model (findings ▸ Round 2 ▸ 1).
4. **Written by agents, read by people.** Few constructs, each regular; one canonical formatting; errors that name the fix. Token cost matters: the format *is* the cost (survey ▸ lesson 6).
5. **Nine genres without an escape hatch.** The reference games in [bakeoff/specs.md](../bakeoff/specs.md) must all be expressible in the language plus its kernels; assembly is for the raster probe's mid-line effects and nothing else.

## Non-goals

- General-purpose programming. No heap, no closures, no recursion, no strings as runtime values, no floating point (§ What is absent).
- Matching C or hand assembly on cycles everywhere. The compiler must be *predictable* and *reported*, not optimal; the asm escape hatch exists for the hot 1%.
- Game Boy Advance, or anything past the Game Boy Color.
- A GUI. Art and audio are by name; gbcli's asset pipeline converts them.

## The shape of a program

A game is a directory with a `game.ldh` manifest and `.ldh` source files. Each file is a module. Top-level items are declarations; scenes and actors carry scripts.

```ldh
game Pong { target: dmg, edition: 1 }

sprite ball 8x8 (ball)
sprite paddle 8x16 (idle)
sfx blip
sfx score

var p1: u8 = 0
var p2: u8 = 0

actor Paddle 8x16 sprite paddle {
  cpu: bool = false
  every frame {
    if cpu {
      let d = Ball.pos.y - (pos.y + 8)
      pos.y += clamp(d, -1.5, 1.5)
    } else {
      if held.up   { pos.y -= 2 }
      if held.down { pos.y += 2 }
    }
    pos.y = clamp(pos.y, 0, 128)
  }
}

actor Ball 8x8 hitbox 6x6 sprite ball {
  vel: vel2 = (1, 1)
  on hit Paddle as p {
    vel.x = -vel.x
    vel.x += sign(vel.x) * 0.25
    play blip
  }
  every frame {
    pos += vel
    if pos.y < 0 or pos.y > 136 { vel.y = -vel.y }
  }
}

scene Match {
  spawn Paddle(pos = (8, 64))
  spawn Paddle(pos = (144, 64), cpu = true)
  loop {
    let b = spawn Ball(pos = (76, 68)) else goto Title
    wait 60
    b.vel = (rand_sign() * 1, rand_sign() * 1)
    wait until b.pos.x < -8 or b.pos.x > 168
    if b.pos.x < 0 { p2 += 1 } else { p1 += 1 }
    play score
    kill b
    text "{p1:2}   {p2:2}" at (7, 1)
    if p1 == 7 or p2 == 7 { goto Title }
  }
}

scene Title {
  center "PONG" row 6
  center "PRESS START" row 10
  wait press start
  p1 = 0; p2 = 0
  goto Match
}

start Title
```

That is the whole of game 1. Every line maps to a bake-off construct the agents reached for; the only changes from Tick revision 3 are braces for blocks and the `else` arm on `spawn`.

## Surface decisions, with reasons

| decision | chosen | rejected | why |
|---|---|---|---|
| Blocks | braces, newline-terminated statements, `;` optional between statements on one line | Tick's indentation with `:` | A formatter can own layout only if layout isn't meaning; parse-error recovery after a bad line is far better with delimiters, which the "fix in one turn" goal needs; braces are what TypeScript, Rust and C readers expect (ruling 1: "familiar syntax wherever the meaning matches"). Cost: ~2 tokens per block. The surface comparison found Gen-TS's overhead was `function*`/`yield*`/closures, not braces ([surface comparison](../2026-11-07-surface-comparison.md)). Falsifiable in the learnability spike (S6). |
| Statement terminator | newline, like Go and Swift | `;` required | Agents forget semicolons; a newline rule has one exception (a line ending in an operator or an open bracket continues). |
| Callables | `fn` (pure), `proc` (writes, never waits), `task` (may wait, called with `await`) | Tick's two-way `fn`/`task` | `await` must mean "time may pass here", or it teaches nothing. The scroller's `loop { await control(); yield }` called a task that never waits; under two kinds that's either a misleading `await` or a hidden tick. Three kinds name the two facts a reader needs: *can it write* and *can it wait*. The compiler infers both and tells you when the keyword is wrong (D-TASK-NEVER-WAITS, machine-fixable). This changes the semantics doc's "there is no separate proc" (04-semantics §4). |
| Concurrency | `race { } with { }`, `par { } with { }` | Tick's `---` separator | `---` is also a Markdown rule and a YAML document marker; agents' tooling mangles it. `with` is Céu's word [V survey]. |
| Branching on a tagged union | `match x { Fire(p) => …, _ => … }` | `if x.kind == FIRE` | Exhaustiveness is checked; the RPG's `Action` is a union with payload per variant. Ruling 1 names it. |
| Fallible spawn | `let s = spawn Shot(…) in shots else { … }` or `?`-less `spawn … in shots` as a statement that may silently fail | `none` and a check | The shmup CANNOT was "the sfx can't depend on whether the spawn succeeded" (findings ▸ Learnability). `else` makes the failure path a block, not a flag. |
| Strings | literals and templates only; shown, never built | runtime strings | No heap. The RPG's messages are templates with typed holes (03-types ▸ templates). |
| Maps | text literal plus legend, `{c*n}` repeat | external files only | Every notation in the bake-off did this; it's also an asset path through gbcli's `rgbgfx` conventions for drawn tilemaps (05-runtime ▸ assets). |
| Tests | `test` blocks in the language, run by `ldh test` on the interpreter and, through gbcli, on the ROM | a separate test DSL | The specs already state acceptance behaviors as "given state and inputs, after N frames, X" ([specs](../bakeoff/specs.md) ▸ Conventions). One grammar, one parser. |

## Constructs, one example each

Every construct maps to a bounded hardware cost; the mapping is in [06-compilation.md](06-compilation.md).

**Declarations (top level).**

```ldh
const SPEED: fx = 1.5                         // ROM constant
var gold: u16 = 20 saved                      // scene-independent global; `saved` joins the SRAM record
enum Dir { up, down, left, right }            // Dir is also a unit v2 (03-types)
union Action { Fight(target: Foe), Fire, Heal(target: Member), Run }
record Stats { hp: u8, atk: u8, def: u8 }
table foes: Stats (hp, atk, def) {            // ROM table; rows by name or index
  SLIME: 12 5 2
  BAT:    9 6 1
}
map room1 cell 16 legend { '#': wall, '.': floor, '@': spawn Hero } """
#{#*18}#
#........@.........#
"""
sprite hero 16x16 (idle, run1, run2, jump)   // art by name; gbcli converts
tiles wall floor coin
sfx blip   song overworld                    // audio by name, hUGEDriver via gbcli
palette red (white, lightgray, darkgray, red) // GBC; ignored on DMG
fn clamp8(x: i16) -> u8 { return clamp(x, 0, 255) }
proc hurt(t: Fighter, d: u8) { t.hp = max(0, t.hp - d) }
task shake(n: u8) { repeat n { camera.x += 1; yield; camera.x -= 1; yield } }
actor Walker 16x16 hitbox 12x15 sprite walker { … }
pool walkers: Walker[6]
scene Level1 { … }
start Title
test X1 "camera holds until x passes 96" in Level1 { … }
```

**Actor body**: fields, handlers, then the main script. `pos`, `frame`, `flip`, `pal`, `visible` exist on every actor; `self` is implicit.

```ldh
actor Hero 16x16 hitbox 12x15 sprite hero {
  vel: vel2 = (0, 0)
  respawn: v2 = (16, 96)
  on hit Checkpoint as c { respawn = c.pos }
  on press a when grounded { vel.y = -3.5; play jump }
  every frame { platformer.step(self, HERO_BODY) }
  loop {
    wait until hurt
    await die()
    await cut fade 16 { pos = respawn; vel = (0, 0) }
  }
}
```

**Statements.** `let x: T = e` (type optional when inferable), `x = e`, `x += e` (and `-= *= /= %= &= |= ^= <<= >>=`), `if … else if … else`, `match`, `while c`, `loop`, `repeat n`, `for i in a..b` / `a..=b`, `for s in shots` (live slots only), `for (i, s) in …`, `break`, `continue`, `return e`, `spawn K(…) [in pool] [else { … }]`, `kill [a]`, `goto Scene`, `emit Event(args)`, `play sfx`, `music song`, `text`, `say`, `wait …`, `yield`, `await task(…)`, `race`/`par`, `suspend others { }` / `suspend pool { }`, `cut [fade n] { }`, `asm { }`, and any `proc` call.

**Handlers** (actor or scene level): `on press b`, `on release b`, `on hit Kind [as x]`, `on Event(args)`, `every N`, `every frame`, `when c`, each optionally guarded by `when c`. A handler body is a script; a handler that is still running ignores its trigger (04-semantics §2).

**Waiting.** `wait N`, `wait until c`, `wait press b`, `wait release b`, `yield`, `await t(…)`, `let x = await t(…)`, `let i = await menu […] …`, `await say "…"`, `await fade out 16`.

**Expressions.** Arithmetic on sized numbers, comparisons, `and or not`, bit ops, field access, indexing, ranges, `if c then a else b`, calls to `fn`s, `K.field` for the single live actor of kind K, `pool.count`, `pool.first`, `any(pool, it.cond)`, `all(pool, …)`, `x is Variant`, `x as T` (explicit narrowing), templates `"{name} takes {d} damage."`, tuples `(1, 2)`, record literals `Stats { hp: 1, … }`, array literals `[1, 2, 3]`, `none` for an optional reference.

**Raster bands** (declarative; 04-semantics §7): `raster scx { lines 0..16: 0; lines 16..48: sky_x; lines 48..144: road[line] }`.

**Asm escape hatch** (06-compilation ▸ Asm): an `asm fn`/`asm proc` with declared reads, writes, cycles and a LoadHigh `model` body the interpreter runs and the oracle checks against the assembly.

## What is deliberately absent, and why

| absent | why | what you write instead |
|---|---|---|
| Heap, dynamic arrays, `new` | No allocator fits a 8 KB WRAM budget with per-scene overlays; GB Studio, NESFab and Céu all allocate statically [V survey] | pools with capacities; fixed arrays; `ring<T, N>` |
| Closures, function values | A closure captures a frame that must outlive its scope; the Gen-TS boundary agents kept falling off was closures and spread (ruling 1) | handlers (which the compiler closes over statically), `match` on a union, tables of enum tags dispatched with `match` |
| Recursion | Trails and task frames are static (06-compilation); a recursive task has no bound | loops with an explicit bound; `ring` for a stack |
| Runtime strings | No heap; the font is 8×8 tiles, so a string *is* tile writes | literals, tables of literals, templates with typed holes |
| Floating point | No hardware; a bit-exact oracle needs integers [V GBDK, survey] | `fx` (8.8) and `px` (16.8); `sin`/`aim` tables |
| Exceptions, `try` | No unwinding on an SM83; a failure is a value | `else` on `spawn`, `bool` from `restore`, `back` from `menu` |
| Generics beyond the built-in `T[N]`, `ring<T, N>`, `Option` of a reference | Monomorphization cost in ROM and complexity in the checker; the corpus never needed one | tables and unions |
| Interfaces, inheritance | Actors already share the built-in fields; what the RPG needed was a union (`Fighter = Member | Foe`), not a class | `union` and `match`; `fn`s taking a union |
| Pointers, addresses, raw memory | The whole point; `reg.*` and `asm` are the declared exceptions | kernels, `raster`, `asm` with effects |
| Global mutable state outside `var` | Every byte must have a scope the allocator knows | `var` (program-wide), scene fields, actor fields |
| Implicit numeric widening in assignment | A narrowing you didn't see is the shmup's and raster game's bug class | explicit `as`, with a warning on literal inexactness |
| Mid-line raster writes, hardware read-back | Can't be modeled in the interpreter; measured cost exceeds HBlank (raster strain, [R] Pan Docs) | `asm` with a `model` |

## Alternatives rejected for the surface

- **TypeScript (Gen-TS):** set aside by ruling 1; the boundary is unpoliceable.
- **Tick's indentation syntax:** see the table above. An indentation variant can still be tested in spike S6 if the reviewer disagrees; the parser is the only part that changes.
- **Rules (PuzzleScript-style rewrites) as the primary notation:** order-as-meaning caused silent bugs in three games (findings ▸ Rules). Rewrites survive only inside the grid kernel's `rule` tables (05-runtime ▸ grid).
- **Everything in one file (PICO-8):** fine for Pong, hostile to the RPG at 500 lines; modules cost one `use` line.
