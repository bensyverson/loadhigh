# LoadHigh: the language

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md). Grammar: [02-grammar.md](02-grammar.md) and the parser, `crates/ldh-syntax`. Types: [03-types.md](03-types.md). Meaning: [04-semantics.md](04-semantics.md). Every fenced `ldh` block on this page parses (each is frozen as `fixtures/parse/design/01-language.L<line>.ldh`, which `cargo test -p ldh-syntax` parses; `python3 -B -I scripts/freeze_fixtures.py syntax` re-freezes them).

Evidence markers used throughout the design set: **[V]** verified against a source named in the text, **[R]** recollection (to be checked before anyone relies on it), **[I]** inference from the evidence, with the arithmetic shown.

## Goals

1. **The language's boundary is the hardware's boundary.** Anything that parses and type-checks compiles to a ROM that fits the Game Boy's memory and, with the budgets reported, its time. There is no "Game Boy-safe subset" to fall off ([decision ruling 1](../2026-11-07-decision-loadhigh.md)).
2. **Sequences read like the spec.** Waiting is a statement, so serves, banners, dialogue, boss phases and battle rounds are straight-line code. This is the bake-off's headline finding: Tick came out at 0.53–0.65× C's size, with the win concentrated in sequences ([findings](../2026-11-07-notation-bakeoff-findings.md) ▸ Headline, Round 2 ▸ Size).
3. **One meaning.** Order within a tick, arithmetic, literals, `sin` and `rand` are defined to the bit, so the interpreter and the ROM agree at every tick boundary. The bake-off agents' consistent 3/5 on "a compiler could run it" was about undefined rules, not the model (findings ▸ Round 2 ▸ 1).
4. **Written by agents, read by people.** Few constructs, each regular; one canonical formatting; errors that name the fix. Token cost matters: the format *is* the cost (survey ▸ lesson 6).
5. **Nine genres without an escape hatch.** The reference games in [bakeoff/specs.md](../bakeoff/specs.md) must all be expressible in the language plus its kernels; assembly is for the raster probe's mid-line effects and nothing else. **Edition 1 builds three of them** (Pong, Sokoban, the one-screen platformer) and keeps the other six expressible on paper: the cut is in the [index](../2026-11-07-loadhigh-design.md) ▸ Edition 1.
6. **Nothing parsed is ignored.** Every construct the parser accepts has a meaning or a diagnostic; the toolchain never silently drops input it read, so an author who writes `hud top 1` inside an actor hears about it (D-SCENE-SETTING-IN-ACTOR) instead of shipping a HUD that never appears. (Ruled, rulings ▸ Twelfth round 19.)

## Non-goals

- General-purpose programming. No heap, no closures, no recursion, no strings as runtime values, no floating point (§ What is absent).
- Matching C or hand assembly on cycles everywhere. The compiler must be *predictable* and *reported*, not optimal; the asm escape hatch exists for the hot 1%.
- Game Boy Advance, or anything past the Game Boy Color.
- A GUI. Art and audio are by name; gbcli's asset pipeline converts them.

## The shape of a program: game 1

A game is a directory with a `game.ldh` manifest and `.ldh` source files. Each file is a module. Top-level items are declarations; scenes and actors carry scripts. This is [specs.md](../bakeoff/specs.md) ▸ 1. Pong, whole: 8×24 paddles at x 8 and 144, a CPU paddle that moves 1 px toward the ball outside a 4 px dead zone, integer velocities, a 60-frame serve toward the last loser, a speed-up every 4 rally hits to |vx| ≤ 3, first to 5, a Result screen.

```ldh
game Pong { target: dmg, edition: 1 }

sprite paddle 8x24 (bar)
sprite ball 8x8 (dot)
sfx blip: tone E6 to A6 for 4                 // the player's paddle: a slide up, "doo-ee"
sfx blip_cpu: tone A5 to D6 for 4             // the CPU's, a fifth lower
sfx bloop: tone G5 for 3                      // a wall
sfx point: tone C5 to C6 for 15               // a point, an octave up

enum Side { player, cpu }

var p1: u8 = 0
var p2: u8 = 0
var loser: Side = Side.player        // the first serve heads toward the player
pool paddles: Paddle[2]

actor Paddle 8x24 sprite paddle {
  cpu: bool = false
  every frame {
    if cpu {
      if Ball.alive {                          // the guard the single-kind rule asks for
        let d = Ball.pos.y + 4 - (pos.y + 12)  // ball center minus paddle center
        if d > 4 { pos.y += 1 }
        if d < -4 { pos.y -= 1 }
      }
    } else {
      if held.up { pos.y -= 2 }
      if held.down { pos.y += 2 }
    }
    pos.y = clamp(pos.y, 8, 120)              // the field is y 8..143
  }
}

actor Ball 8x8 sprite ball {
  vx: i8 = 1
  vy: i8 = 1
  moving: bool = false
  hits: u8 = 0
  on hit Paddle as p when moving {
    if (vx < 0) == (p.pos.x < pos.x) {        // only while moving toward it
      vx = -vx
      hits += 1
      if hits % 4 == 0 && abs(vx) < 3 { vx += sign(vx) }
      if p.cpu { play blip_cpu } else { play blip }
    }
  }
  every frame when moving {
    pos.x += vx as px
    pos.y += vy as px
    if pos.y <= 8 && vy < 0 || pos.y >= 136 && vy > 0 { vy = -vy; play bloop }
  }
}

proc show_scores() { text "P1 {p1}   CPU {p2}" at (1, 0) }

scene Play {
  spawn Paddle(pos: (8, 64)) in paddles
  spawn Paddle(pos: (144, 64), cpu: true) in paddles
  let b = spawn Ball(pos: (76, 72)) else { goto Title }
  show_scores()
  loop {
    b.pos = (76, 72)                            // centered in the field, y 8..143
    b.hits = 0
    b.moving = false
    b.vx = if loser == Side.player { -1 } else { 1 }
    let r = rand(0, 1)                          // a proc call is its own statement
    b.vy = if r == 0 { -1 } else { 1 }
    wait 60
    b.moving = true
    wait until b.pos.x <= -8 || b.pos.x >= 160  // fully past an edge
    if b.pos.x < 0 { p2 += 1; loser = Side.player } else { p1 += 1; loser = Side.cpu }
    play point
    show_scores()
    if p1 == 5 || p2 == 5 { goto Result }
  }
}

scene Result {
  center(if p1 == 5 { "YOU WIN" } else { "CPU WINS" }, 8)
  wait press start
  goto Title
}

scene Title {
  center("PONG", 6)
  center("PRESS START", 12)
  wait press start
  p1 = 0
  p2 = 0
  loser = Side.player
  goto Play
}

start Title
```

That is game 1 as specified: 91 lines including comments and blanks, 806 tokens by `python3 -I scripts/tokcount.py` on the extracted block (the regex approximation; the header of its output names the method, and it overcounts symbol-heavy text; **Revision 2:** was 87 lines and 733 tokens before the fixes below, which added the pool, the guard, the hoisted `rand` and three comments). (**Revision 475 (2026-11-15, rulings ▸ Ninety-fourth round 5, [question 608](11-answered-questions.md), leaf `a640Bz`):** now 94 lines and 908 tokens by the same command: the three effects named with no file became four inline tones ([03-types.md](03-types.md) ▸ An `sfx` declared inline), a paddle hit playing its own side's, `blip` for the player and `blip_cpu` for the CPU; the pitches are the builder's pick, not tuned by ear ([question 680](11-open-questions.md)). `fixtures/programs/pong.ldh`, spike S2's twin that the frozen traces and the built ROM run, keeps the three silent effects until the ROM plays tones.) Acceptance P1–P7 become `test` blocks beside it ([07-toolchain-cli.md](07-toolchain-cli.md) ▸ ldh test). What the types say about it ([03-types.md](03-types.md), [04-semantics.md](04-semantics.md)): the hitbox defaults to the sprite's size; the two paddles are a `pool`, because a kind without one has a single slot and the second spawn would fail; `Ball` is a single kind, so `Ball.pos.y` in the CPU paddle is read under `Ball.alive`, the guard the single-kind rule requires of an owner that did not spawn it; `b` may live across the waits because `Ball` is never killed and not map-spawned; `rand` is a proc-level effect, so it is called as a statement of its own and never inside an expression; `every frame when moving` is a level guard, so the ball moves on every tick in which `moving` holds; `goto` diverges, so the `else { goto Title }` keeps `b` non-optional (without it `b` would be a `Ball?`, legal and narrowable) even though this spawn cannot fail. The scoring test `<= -8 || >= 160` is "fully past" an edge for an 8-pixel ball, and the serve at y 72 centers an 8-pixel ball on the field's rows 8–143.

> **Revision 1 (2026-11-07).** The example that stood here (8×16 paddles, fractional velocities, first to 7, no Result screen, no rally speed-up) was not game 1 and said it was (review F18). Its size claim ("the whole of game 1", with no figure) is withdrawn with it.
>
> **Revision 2 (2026-11-07).** Revision 1's Pong declared no `pool`, so its second paddle never spawned and P5 could not be met; it read `Ball.pos.y` with no guard and called `rand` inside an expression (check C2, m2); it scored one tick late and served at y 68 (check n9; the check's suggested 71 is one row high: rows 8–143 are 136 rows, and a ball at 72–79 leaves 64 above and 64 below [I]); and its paragraph said the `else` was "required by the type" (check n10). All corrected above; the block was hand-checked statement by statement against parts 3 and 4 and the result is recorded in the [index](../2026-11-07-loadhigh-design.md) ▸ Revision 2.

## Surface decisions, with reasons

| decision | chosen | rejected | why |
|---|---|---|---|
| Blocks | braces, newline-terminated statements, `;` optional between statements on one line | Tick's indentation with `:` | A formatter can own layout only if layout isn't meaning; parse-error recovery after a bad line is far better with delimiters, which the "fix in one turn" goal needs; braces are what TypeScript, Rust and C readers expect (ruling 1: "familiar syntax wherever the meaning matches"). Cost: ~2 tokens per block. The surface comparison found Gen-TS's overhead was `function*`/`yield*`/closures, not braces ([surface comparison](../2026-11-07-surface-comparison.md)). Ben ruled for braces (rulings ▸ open question 1). |
| Statement terminator | newline, like Go and Swift; a line continues after a binary operator, comma, opening bracket or `else`/`with`/`finally` | `;` required | Agents forget semicolons. The rule looks only backward, so `} else {` shares a line, as in Go ([02-grammar.md](02-grammar.md)). |
| Kernels over the author's actors | field-only protocols, Swift-style: `protocol Pushable { cell: Cell }`, conformance after the kind's name, protocol-typed parameters and `for c in Pushable` | kind-list parameters (`pushable: [Kind]`); generics | A list of kinds is a closed union; a protocol is its open, named form, and because the whole program is compiled at once the compiler places a protocol's fields at one offset in every conforming kind, so access costs what a concrete field does ([03-types.md](03-types.md) ▸ Protocols). Ruled (rulings ▸ Third round 1). |
| Callables | `fn` (pure), `proc` (writes, never waits), `task` (may wait, called with `await`) | Tick's two-way `fn`/`task` | `await` must mean "time may pass here", or it teaches nothing. The scroller's `loop { await control(); yield }` called a task that never waits; under two kinds that's either a misleading `await` or a hidden tick. Three kinds name the two facts a reader needs: *can it write* and *can it wait*. The compiler infers both and tells you when the keyword is wrong (D-TASK-NEVER-WAITS, machine-fixable). Ruled (rulings ▸ open question 2). |
| Mutation through parameters | `inout` on the parameter, `&` at the call site, Swift's exclusivity rule | Rust's `&mut T`; by-value records (the draft) | By-value records lost every kernel's `State` writes (review F2). LoadHigh never stores references, so `&mut T` would read as a storable reference; `inout` says exactly what happens. Ruled (rulings ▸ 7). |
| Logic and conditionals | `&&`, `||`, `!`, `if c { a } else { b }` | `and`/`or`/`not`, `a if c else b`, `c ? a : b` | The familiar spelling is the one agents guess (ruling 1). The rejected forms are fixable diagnostics, not syntax. Ruled (rulings ▸ 6). |
| Concurrency | `race { } with { }`, `par { } with { }` | Tick's `---` separator | `---` is also a Markdown rule and a YAML document marker; agents' tooling mangles it. `with` is Céu's word [V survey]. |
| Branching on a tagged union | `match x { .Fire(p) => …, _ => … }` | `if x.kind == FIRE` | Exhaustiveness is checked; the RPG's `Action` is a union with payload per variant. Ruling 1 names it. |
| Fallible spawn | `let s = spawn Shot(…) in shots else { … }`, `if let s = spawn Shot(…) in shots { … } else { … }` (**Revision 9 (2026-11-09, fourteenth round 1)**, S6 gap 5), or `spawn … in shots` as a statement that may silently fail | `none` and a check | The shmup CANNOT was "the sfx can't depend on whether the spawn succeeded" (findings ▸ Learnability). `else` makes the failure path a block, not a flag. |
| Construction | call-shaped with Swift's labels, `Stats(hp: 1, atk: 2)`, the same for `spawn K(…)`, kernel configs and labeled calls; `=` only assigns | `Stats { hp: 1 }`; `=` as a label | One shape for building anything; `IDENT {` never starts an expression, which is what keeps `if x { … }` unambiguous for an LALR(1) parser ([02-grammar.md](02-grammar.md) ▸ Notes). Ruled (rulings ▸ Second round 2). |
| `await`/`spawn` placement | the whole right-hand side of a `let` or assignment, or a statement; a spawn is also the whole scrutinee of `if let` (**Revision 9**) | sub-expressions | Their tails are open-ended, so as sub-expressions the grammar was ambiguous (79 LALR conflicts); binding first reads better anyway. |
| Strings | literals and templates only; shown, never built | runtime strings | No heap. The RPG's messages are templates with typed holes (03-types ▸ templates). |
| Maps | text literal plus legend, `{c*n}` repeat | external files only | Every notation in the bake-off did this; it's also an asset path through gbcli's `rgbgfx` conventions for drawn tilemaps (05-runtime ▸ assets). |
| Declarations vs values | `:` introduces a type, `=` assigns a value, and a static declaration is a keyword phrase with neither: `hud bottom 2`, `map well`, `messages rows 4 at row 14`, `sprite hero 16x16 from "hero.png"`, `allow tear` | `map: well`, `map = well` | `map: well` reads as a field of type `well`, and `map = well` as an assignment that could change at run time; the phrase says it is a fixed fact about the scene. Stated 2026-11-07 (rulings ▸ Sixth round 1), the convention having held unstated since the draft. |
| Tests | `test` blocks in the language, run by `ldh test` on the interpreter and, through gbcli, on the ROM | a separate test DSL | The specs already state acceptance behaviors as "given state and inputs, after N frames, X" ([specs](../bakeoff/specs.md) ▸ Conventions). One grammar, one parser. |

## Constructs, one example each

Every construct maps to a bounded hardware cost; the mapping is in [06-compilation.md](06-compilation.md).

**Declarations (top level).**

```ldh
let SPEED: fx = 1.5                         // ROM constant
var gold: u16 = 20 saved                      // scene-independent global; `saved` joins the SRAM record
rng bag seeded 7                              // a named random stream
enum Mood { calm, cross }                     // u8 tags; the built-in Dir is also a unit v2 (03-types)
record Stats { hp: u8, atk: u8, def: u8 }
union Action { Fight(target: foes.Index), Fire, Heal(target: party.Index), Run }
table foe_kinds: Stats (hp, atk, def) {       // ROM table; rows by name or index
  SLIME: 12 5 2
  BAT:    9 6 1
}
map room1 cell 16 ram legend { '#': wall, '.': floor, '@': floor spawn Hero } """
#{#*18}#
#........@.........#
"""
sprite hero 16x16 (idle, run1, run2, jump)   // art by name; gbcli converts
tiles level (wall, floor, coin)
tileprops level { solid: [wall, floor], pickup: [coin] }
sfx blip
song overworld                                // audio by name, hUGEDriver via gbcli
palette red (white, lightgray, darkgray, #f00) // a gray or #rgb; on DMG a shade map, set by bg.pal = red (Revision 13)
fn clamp8(x: i16) -> u8 { return clamp(x, 0, 255) as u8 }
proc hurt(inout t: Stats, d: u8) { t.hp = t.hp -| d }
task shake(n: u8) { repeat n { camera.x += 1; yield; camera.x -= 1; yield } }
pool walkers: Walker[6]
start Title
```

`hurt` is the review's example (F3). Under the hard line ([04-semantics.md](04-semantics.md) ▸ Numbers) `t.hp - d` is a `u8`, two numbers of one type giving that type, so an underflow stops the interpreter with a debug check (the ROM would wrap), and the clamp at zero is written with the saturating subtraction: the body becomes `t.hp = t.hp -| d`, or `t.hp -|= d`. (**Revision 15 (2026-11-11, rulings ▸ Fifty-second round 1, question 384; 04 §6 ▸ Revision 83, leaf `ERLZt9`):** this paragraph said `t.hp - d` "is `i16` under the subtraction rule, so the assignment needs the `as u8`, and without the `max(0, …)` the checker would still accept the cast but the interpreter's checked narrowing would stop on the first underflow". Ben ruled that same-type arithmetic keeps its type, so the block's `max(0, t.hp - d) as u8` no longer clamps: `t.hp - d` stops the interpreter before `max` sees it. ldh-check and ldh-interp still follow the old rows until leaves `cl5jx3` and `hQIjWV` move them.) (**Revision 17 (2026-11-12, leaf `hQIjWV`):** both have moved: ldh-check follows the hard line since leaf `cl5jx3` (04 §6 ▸ Revision 85), and ldh-interp since leaf `hQIjWV` (04 §6 ▸ Revision 86), so `t.hp - d` with `t.hp` 3 and `d` 9 stops the interpreter with the overflow debug check.) (**Revision 16 (2026-11-11, leaf `ajGZFM`):** the block's `hurt` read `t.hp = max(0, t.hp - d) as u8` and now reads `t.hp = t.hp -| d`, which means the same under the old rows and the hard line; and the pong ball's `pos.x += vx` and `pos.y += vy`, an `i8` added to a `px`, read `pos.x += vx as px` and `pos.y += vy as px`, since an integer meeting fixed point needs a written cast (rulings ▸ Fifty-second round 2).) `foes.Index` is the typed index of a record array ([03-types.md](03-types.md) ▸ Arrays).

> **Revision 13 (2026-11-10, rulings ▸ Twenty-sixth round 2; leaf `MtMvWz`).** The `palette` line's comment read "GBC; validated, ignored on DMG". A declared palette now counts on the DMG too, as a shade map: entry i is the shade index i shows, and `bg.pal = NAME` sets the background's ([04-semantics.md](04-semantics.md) §7 ▸ The background's palette). The same ruling made `raster NAME` a scene setting, shown under Raster bands below.

> **Revision 14 (2026-11-11, rulings ▸ Forty-sixth round 1 and 4, questions 181 and 192; leaf `nEpixS`).** The block declared `enum Dir { up, down, left, right }` and `palette red (white, lightgray, darkgray, red)`. `Dir` is built in, and a program's own is D-SHADOWS-BUILTIN, so the enum example is now `Mood`; a palette color is one of the four grays or a hex color, and any other name is D-UNKNOWN-NAME, so `red` is written `#f00`.

**Actor body**: fields, handlers, then the main script. `pos`, `frame`, `flip`, `pal`, `visible`, `anim` exist on every actor (they are the fields of the root protocol `Actor`, [03-types.md](03-types.md) ▸ Protocols); `K.alive` is a kind-level `bool` for a single kind, and the bare kind name `K` is a reference to its one actor under the same guard (rulings ▸ Twelfth round 5); `self` is implicit. A `hitbox` smaller than the sprite sits **bottom-centered** unless `at (x, y)` places it (`hitbox 12x15` in a 16×16 sprite is at (2, 1); rulings ▸ Twelfth round 9). Scene settings (`map`, `hud`, `messages`) are not actor members: one inside an actor is D-SCENE-SETTING-IN-ACTOR (rulings ▸ Twelfth round 19). All three words are reserved, so none names a field, a proc or a local (D-RESERVED-NAME; **Revision 9 (2026-11-09, fourteenth round 1):** `hud` and `messages` were contextual, and a proc named `hud` called in a scene body did not parse; S6 gap 8). A kind lists the protocols it conforms to after its name: `actor Crate: Gridded, Pushable 16x16 sprite crate { … }`.

```ldh
actor Hero 16x16 hitbox 12x15 sprite hero {
  vel: vel2 = (0, 0)
  respawn: v2 = (16, 96)
  body: platformer.State = platformer.State()
  hurt: bool = false
  on hit Checkpoint as c { respawn = c.pos }
  on press a when body.grounded { vel.y = -4; play jump }
  every frame {
    let hit = platformer.step(&self.pos, &vel, &body, HERO_BODY, level)
    if hit.hazard { hurt = true }
  }
  loop {
    wait until hurt
    await die()
    cut fade 16 { pos = respawn; vel = (0, 0); hurt = false }
  }
}

scene Boss allow tear {
  allow tear { blit(arena, 0, 2) }        // the whole scene may tear; the block too
  wait press start
  goto Title seamless                     // no blank frames: Title's first frame is budgeted
}
```

> **Revision 1474 (2026-11-22, the kernel audit's P2 (a), [project/2026-11-22-kernel-audit-platformer.md](../2026-11-22-kernel-audit-platformer.md), leaf `PvAxmT`).** The block waited on `body.hurt`, which std.platformer latched in its `State`; a hazard is now reported in `Hit.hazard` and the hero keeps its own flag (05 ▸ std.platformer, Revision 1477).

**Statements.** `let x: T = e`, a constant (type optional when inferable), `var x: T = e`, a mutable local, `let p = e else { … }`, `x = e`, `x += e` (and `-= *= /= %= &= |= ^= <<= >>= +|= -|=`), `if … else if … else`, `if let p = e` (`e` may be a spawn, `if let k = spawn K in ks { … } else { … }`; **Revision 9 (2026-11-09, fourteenth round 1)**), `match`, `while c [max N]`, `loop`, `repeat n`, `for i in a..b` / `a..=b`, `for s in shots` (live slots only), `for (i, s) in …`, `break`, `continue`, `return e`, `spawn K(…) [in pool] [else { … }]`, `kill [a]`, `goto Scene`, `emit Event(args)`, `play sfx`, `music song | stop | pause | rewind` (`rewind` new 2026-11-22; 04 §7a Revision 1369), `anim name | none` (a different `anim` restarts at its first frame, the same one is a no-op; rulings ▸ Twelfth round 18), `text e at (c, r) [on bg | fixed]` (**Revision 4 (2026-11-08, twelfth round 20, R4):** was `on bg | win`; `win` read as winning beside `wait until won`), `wait …`, `yield`, `await …`, `race`/`par` with `finally`, `suspend others { }` / `suspend pool { }`, `cut [fade n] { }`, and any `proc` call.

**Handlers** (actor or scene level): `on press b`, `on release b`, `on hit Kind [as x]`, `on Event(args)`, `every N`, `every frame`, `when c`, each optionally guarded by `when c` (a guard is a level test at the handler's turn; the `when c` *trigger* is an edge; 04-semantics §3). A handler body is a script; a handler that is still running ignores its trigger (04-semantics §2).

**Waiting.** `wait N`, `wait until c`, `wait press b`, `wait release b`, `yield`, `await t(…)`, `let x = await t(…)`, `let i = await menu […] …`, `await say "…"`, `await fade out 16`, `cut { }`.

**Expressions.** Arithmetic on sized numbers, comparisons, `&&` `||` `!`, bit ops, field access, indexing, ranges, `if c { a } else { b }`, calls to `fn`s (a `proc` is called only as a statement or as a whole right-hand side, 03-types ▸ Callables), `K.field` (read, and written as `K.field = v`, under the same guard; **Revision 9**) and `K.alive` for the single live actor of kind K, `pool.count`, `pool.first`, `any(pool, it.cond)`, `all(pool, …)` (a protocol name stands where a pool does), `x is .Variant` (rulings ▸ Twenty-fifth round 1: a member or variant is `.name` where its type is expected, or `Type.name`), `x as T` (explicit narrowing, interpreter-checked; also an integer to an enum or table row, interpreter-checked, and a `bool` to 0 or 1, exact; never implicit) and `x as! T` (wraps), `==`/`!=` on records field by field (rulings ▸ Twelfth round 2, 7), bare `map` for the current scene's map, inside a scene's body only (elsewhere D-MAP-OUTSIDE-SCENE, **Revision 9**), and `Level.map` for a named scene's (Twelfth round 3), templates `"{name} takes {d} damage."`, tuples `(1, 2)`, constructions `Stats(hp: 1)`, array literals `[1, 2, 3]`, `none` for an optional reference.

**The rest of the surface in one scene.** Every remaining construct the review's F4 table named, in a block the checker parses (it is a corpus, not a game):

```ldh
sprite boss 32x32 from "assets/sprites/boss.png" dmg "assets/sprites/boss_dmg.png" (idle, hit)
map level2 cell 8 bank world2 edits 64 legend { '#': wall, 'w': floor spawn Walker in walkers } """
{#*32}
"""

scene Battle {
  hud top 1
  messages rows 4 at row 14
  score: u32 = 0
  on press start { suspend others { wait press start } }
  loop {
    let c = await menu ["FIGHT", "RUN"] wrap axis vertical
    match c {
      .Pick(i) => { await act(i as party.Index) }
      .Back => { continue }
    }
    let dmg = await roll_damage()
    score +|= dmg as u32
    if let w = walkers.first { anim hit; w.hp -= dmg as! u8 }
    for (i, w) in walkers { if w.hp == 0 { kill w } }
    let hits = count_hits(8)
    race { wait 40 } with { wait press a } finally { clear(fixed) }
    if all(walkers, it.hp == 0) { cut fade 16 { goto Victory } }
  }
}

fn count_hits(n: u8) -> u8 {
  var k: u8 = 0
  while k < n max 8 { k += 1 }
  return k
}
```

**Raster bands** (declarative; 04-semantics §7). A band names itself, then what it moves, in target-neutral words (`scroll.x`, `scroll.y`). **Revision 4 (2026-11-08, twelfth round 20, R3):** this read `raster scx`, a Game Boy register name standing for both the band and what it moves:

```ldh
var sky_x: u8 = 0
let road: u8[144] = [for i in 0..144: 0]      // a value per line, a table
raster curve scroll.x {
  lines 0..16: 0
  lines 16..48: sky_x
  lines 48..144: road[line]
}
scene Race {
  raster curve                                 // the scene shows the band (Revision 13)
  wait press start
}
```

A scene shows a band by naming it, `raster curve`, beside `map` and `hud`; it may name several, and two that move one target on the same line are refused (D-RASTER-TARGET-TWICE). **A raster's name is an ordinary top-level name, and a band holds no values, so it cannot be indexed:** a per-line value comes from a table indexed by `line`, and `road[line]` with `road` a raster is D-TYPE-MISMATCH (`expected an array in an index, found raster road (road)`). (**Revision 18 (2026-11-13, rulings ▸ Seventy-ninth round 1, leaf `zjJiLv`):** the example's band was `raster road`, and its last line `road[line]` read the band itself, which today's checker accepted silently and the elaborator could not type; the band is now `curve`, and `road` a table, declared with `sky_x` so the example checks.)

**A third target, `show`, blanks lines** (**Revision 1551 (2026-11-22, rulings ▸ Thirty-fourth round 2, [question 79](11-answered-questions.md), leaf `ETnBkt`):** new). Its value is a `bool` per line, and a line whose value is false shows the blank color a `cut` shows, with no background, fixed layer or sprites: `raster curtain show { lines 8..144: wipes.SHUTTER[line >> 3] >= veil }` is a wipe, the author's `veil` a `u8` a script moves a step a tick ([05-kernel-rogue.md](05-kernel-rogue.md) ▸ Wipes). The same target gives letterbox bars and a picture revealed row by row.

**Asm escape hatch** (06-compilation ▸ Asm): an `asm fn`/`asm proc` with declared reads, writes and a LoadHigh `model` body the interpreter runs and the oracle checks against the assembly. The raw body is tagged by its target (`gb """…"""`), so the item says which machine it is for and a later target adds its own body beside it (ruled, rulings ▸ Twelfth round 20, R2).

## What is deliberately absent, and why

| absent | why | what you write instead |
|---|---|---|
| Heap, dynamic arrays, `new` | No allocator fits a 8 KB WRAM budget with per-scene overlays; GB Studio, NESFab and Céu all allocate statically [V survey] | pools with capacities; fixed arrays; `ring<T, N>` |
| Closures, function values | A closure captures a frame that must outlive its scope; the Gen-TS boundary agents kept falling off was closures and spread (ruling 1) | handlers (which the compiler closes over statically), `match` on a union, tables of enum tags dispatched with `match` |
| Recursion | Trails and task frames are static (06-compilation); a recursive task has no bound | loops with an explicit bound; `ring` for a stack |
| Runtime strings | No heap; every string is known at compile time, so the compiler encodes it to glyph numbers, and in a fixed font a string *is* tile writes (**Revision 12 (2026-11-09):** said "the font is 8×8 tiles", before variable fonts; 04 §7 ▸ Fonts in text) | literals, tables of literals, templates with typed holes |
| Floating point | No hardware; a bit-exact oracle needs integers [V GBDK, survey] | `fx` (8.8) and `px` (16.8); `sin`/`aim` tables |
| Exceptions, `try` | No unwinding on an SM83; a failure is a value | `else` on `spawn`, `bool` from `restore`, `back` from `menu` |
| Stored references | A reference that outlives its target is the bug class `Kind?` exists to type; an `inout` parameter is the only borrow and it ends with the call | `Kind?` fields, typed indexes `arr.Index`, `inout` |
| Generics beyond the built-in `T[N]`, `ring<T, N>`, `Kind?` | Monomorphization cost in ROM and complexity in the checker; the corpus never needed one | tables and unions |
| Methods in protocols, inheritance | Field-only protocols exist (`protocol Pushable { cell: Cell }`, ruled; 03-types ▸ Protocols) because kernels must accept the author's actors; methods would need dynamic dispatch, and what the RPG needed was a union over typed indexes, not a class | protocols for shared fields; `union` and `match`; `fn`s taking a union |
| Pointers, addresses, raw memory | The whole point; raw registers and `asm` are the declared exceptions. The registers live in `std.hw.gb.reg` and are reached by `use std.hw.gb.reg` (then `reg.scx`), so a file that touches the Game Boy's hardware says so at its top, and a build for another target fails cleanly there; link, when it is un-parked, arrives the same way as `std.hw.gb.link` (rulings ▸ Twelfth round 20, R1, R7) | kernels, `raster`, `asm` with effects |
| Global mutable state outside `var` | Every byte must have a scope the allocator knows | `var` (program-wide), scene fields, actor fields |
| Implicit numeric narrowing in assignment | A narrowing you didn't see is the shmup's and raster game's bug class | explicit `as`, with a warning on literal inexactness |
| Mid-line raster writes, hardware read-back | Can't be modeled in the interpreter; measured cost exceeds HBlank (raster/S:31) | `asm` with a `model` |

## Alternatives rejected for the surface

- **TypeScript (Gen-TS):** set aside by ruling 1; the boundary is unpoliceable.
- **Tick's indentation syntax:** see the table above; ruled out (rulings ▸ open question 1).
- **Rules (PuzzleScript-style rewrites) as the primary notation:** order-as-meaning caused silent bugs in three games (findings ▸ Rules). Rewrites survive only inside the grid kernel's `rule` tables (05-runtime ▸ grid).
- **Everything in one file (PICO-8):** fine for Pong, hostile to the RPG at 500 lines; modules cost one `use` line.
