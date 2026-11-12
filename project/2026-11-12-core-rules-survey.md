# What the Fifty-fourth round's new refusals cost the corpus, 2026-11-12

**Headline: no ruling is costly by count; the cost is in how little the checker types today.** Over the 159 corpus programs, std modules, help examples and design blocks (124 check clean), today's checker finds **zero** provable instances of each new refusal: no condition typed other than `bool`, no `if` operand with arms of two types or unlike its partner, no argument, spawn argument or field wider than its place, and only 3 events whose emits pass only literals (all in help examples). Ben's belief that these are rare holds for what the checker can see. The caveat is that it cannot see everything: **47 conditions, 104 of 647 bound values and 633 expressions in clean programs are typed Unknown or never typed**, so each zero is a lower bound. The "Unknown as poison" question (the core-language plan's question for Ben, part 12 ▸ Typing) bears on exactly these sites.

> **Corrected 2026-11-12 (the integrator, on reading the survey):** this said the poison reading would refuse the 47 conditions and 104 bound values at once. It would not: under part 12 an Unknown with no diagnostic is a *checker* defect, so the elaborator must type these sites (most are plain `bool` names and field reads such as `loaded`, `ok`, `p.playing` that today's checker leaves untyped), and only then are the new rules applied to their real types. The 633 count is the elaborator's coverage work and the true upper bound on what the new refusals could reach, not a count of programs that would be refused.

## Reproduce

```
python3 -I scripts/core_rules_survey.py              # the counts below
python3 -I scripts/core_rules_survey.py --list cond  # every site of a rule: cond, ifarm, wider, event, unknown
python3 -I -m unittest discover -s scripts -k CoreRules
```

The driver (`scripts/core_rules_survey.py`) reuses `scripts/mixed_arith_survey.py`'s `inputs()` for the corpus (`spikes/s4` and `fixtures/programs`, `crates/ldh-std/std`, the help examples' ` ```ldh ` blocks, the design parts' blocks; each checked alone as `ldh check FILE` checks it; one duplicate block left out) and runs `cargo run -q -p ldh-check --example core_rules_survey -- FILE...` (`crates/ldh-check/examples/core_rules_survey.rs`). Run on 2026-11-12 at the tip of this branch, cargo 1.99.x. Types are `expr_types` from `ldh_check::check`.

## Counts

| Rule | What is counted | Count |
|---|---|---|
| Conditions not `bool` (D-TYPE-MISMATCH, expected bool) | `if`, `guard`, `while`, `if` expression, `when`, `wait until`, operands of `&&`, `\|\|`, `!` typed something other than `bool` or Unknown | **0** |
| ... typed Unknown | the same positions, type `?` | 47 (`!` 16, `if` 17, `\|\|` 6, `&&` 5, `if` expression 1, `until` 1, `when` 1); 1 in `crates`, 7 in `spikes`, 39 in `project/design` |
| `if` operands | an `if` expression whose parent (through parentheses) is a binary operator | 0 |
| ... arms of two types, or not the partner's | by `ifarm` MIXED column | **0** |
| Values wider than their place (D-NARROWING, question 420) | non-literal argument, spawn argument or construction field, integer into a narrower or differently signed integer, over 647 bound values | **0** |
| ... value typed Unknown | not judged | 104 |
| ... literal values | judged by D-LITERAL-RANGE today | 96 |
| Events whose emits pass only literals | events with at least one `emit` that passes a value, every such emit all literals | **3** of 4 events (2 with a handler that binds the value) |
| Expressions typed Unknown or never typed, in clean programs | every expression node (not a call's callee, not a name of a kind, scene, type or function) | **633** in 85 files |

The 3 literal-only events (the sites: all in help text, none in the real programs):

- crates/ldh-help/text/codes/D-EMIT-MISMATCH.md:12  event `Scored`, 1 emit, no binder handler
- crates/ldh-help/text/recipes/tell.md:12  event `Rang`, 1 emit, 1 binder handler
- crates/ldh-help/text/topics/events.md:44  event `Scored`, 1 emit, 1 binder handler

The 47 Unknown conditions (every site):

- spikes/s4/round3-blocks.ldh:24  `!` blocks.fits(field, p.kind, p.rot, p.x, p.y)
- spikes/s4/round3-blocks.ldh:39  `if` blocks.fits(field, p.kind, r, p.x + dx, p.y)
- spikes/s4/rpg.ldh:564  `if` loaded
- spikes/s4/shmup.ldh:128  `if` off
- spikes/s4/sokoban.ldh:131  `if` m.pushed
- spikes/s4/topdown.ldh:89  `!` moved
- spikes/s4/topdown.ldh:188  `!` ok
- crates/ldh-help/text/topics/saving.md:39  `!` ok
- project/design/01-language.md:195  `when` body.grounded
- project/design/01-language.md:198  `until` body.hurt
- project/design/05-kernel-racer.md:79  `if` hit
- project/design/05-kernel-racer.md:82  `&&` passed.lap
- project/design/05-kernel-racer.md:255  `if` pad.brake
- project/design/05-kernel-racer.md:257  `if` pad.gas
- project/design/05-kernel-racer.md:266  `if` car.off
- project/design/05-kernel-rogue.md:77  `&&` bigsprite.fits(self, lair, down)
- project/design/05-kernel-rogue.md:77  `!` bigsprite.inside(Hero.cell, down, wide, tall)
- project/design/05-kernel-rogue.md:87  `if` bigsprite.covers(Ogre, to)
- project/design/05-kernel-rogue.md:390  `!` b.shown
- project/design/05-kernel-rogue.md:408  `!` inside(Cell(x: x, y: y), keep, wide, tall)
- project/design/05-kernel-sequencer.md:385  `!` loaded
- project/design/05-kernel-sequencer.md:750  `if` s.patterns[p.shown].own
- project/design/05-kernel-sequencer.md:754  `if` live
- project/design/05-kernel-sequencer.md:763  `if` p.playing
- project/design/05-kernel-sequencer.md:792  `!` p.playing
- project/design/05-kernel-sequencer.md:827  `if` t.skip
- project/design/05-kernel-sequencer.md:871  `if` expression, t.under
- project/design/05-kernel-sequencer.md:874  `if` part.resting
- project/design/05-kernel-sequencer.md:932  `||` part.resting
- project/design/05-kernel-sequencer.md:987  `if` s.patterns[p.shown].own
- project/design/05-kernel-sequencer.md:1049  `if` p.playing
- project/design/05-kernel-sequencer.md:1073  `&&` p.playing
- project/design/05-kernel-sequencer.md:1073  `!` p.fresh
- project/design/05-kernel-sequencer.md:1086  `!` p.playing
- project/design/05-kernel-sequencer.md:1119  `&&` p.playing
- project/design/05-kernel-sequencer.md:1124  `!` s.patterns[p.source].parts[i & 3].resting
- project/design/05-kernel-shmup.md:39  `!` took
- project/design/05-kernel-shmup.md:45  `if` fired
- project/design/05-kernel-shmup.md:293  `!` s.up
- project/design/05-runtime-kernels.md:113  `&&` hit.ground
- project/design/05-runtime-kernels.md:113  `!` body.was_grounded
- project/design/05-runtime-kernels.md:279  `!` hit.picked
- project/design/05-runtime-kernels.md:387  `||` blocked(level, to)
- project/design/05-runtime-kernels.md:387  `||` blocking_at(to)
- project/design/05-runtime-kernels.md:391  `||` blocking_at(beyond)
- project/design/05-runtime-kernels.md:391  `||` blocked(level, beyond)
- project/design/05-runtime-kernels.md:391  `||` pushable_at(beyond)

Most of these are a bare name (`loaded`, `ok`, `hit`) or a field read (`p.playing`, `body.grounded`) that the checker records no type for: a `let` of an expression typed `?`, a field of a record or a std module the checker does not read, a call to a std function it does not type. They are almost certainly `bool` and would pass.

## Unknown-typed expressions in clean programs

633 expressions, by node kind and state (`unknown`: an entry of `Ty::Unknown`; `missing`: no entry at all):

| Node | unknown | missing |
|---|---|---|
| NameRef | 197 | 97 |
| FieldExpr | 81 | 0 |
| Literal | 8 | 72 |
| CallExpr | 69 | 0 |
| ListExpr | 59 | 0 |
| BinExpr | 34 | 0 |
| IfExpr | 7 | 0 |
| AwaitExpr | 3 | 0 |
| IndexExpr | 3 | 2 |
| ParenExpr | 1 | 0 |

Three notes on reading it. First, 67 of the 97 missing NameRefs (`dmg`) and 67 of the 72 missing Literals (`1`) are the `game G { target: dmg, edition: 1 }` header's values, not expressions anyone types; the real remainder is about 30 and 5. Second, of the Unknown NameRefs, 66 are the builtin `held` (and `pressed` 6, `released` 3: the input words), then locals bound from an untyped initializer (`c` 19, `it` 17, `n` 7, `m` 6, `line` 6, `i` 6). Third, the weight sits in a few programs, so the cost of poison is concentrated: `spikes/s4/sokoban.ldh` 90, `rpg.ldh` 65, `shmup.ldh` 57, `project/design/05-kernel-sequencer.md` 47, `blocks.ldh` 29, `topdown.ldh` 27, `crates/ldh-std/std/sequencer.ldh` 25, `round3-blocks.ldh` 24, `crates/ldh-help/text/recipes/push.md` 22, `raster.ldh` 15; 184 are in `crates`, 48 in `fixtures`, 70 in `project`, 331 in `spikes`. Every site is `python3 -I scripts/core_rules_survey.py --list unknown` (633 lines; not copied here).

## What this does not show

- A zero means "no site the checker typed", not "no site". The Unknown rows above are the unmeasured remainder; the new elaborator's own corpus run is what will give the true counts, and these rows are what to compare it against.
- Union payloads (`.Hit(n: v)`) and `return` values are not in the "wider" count; the survey binds only calls, spawns and record construction. The probes in `crates/ldh-check/tests/it/core_probes.rs` cover them.
- "Binder handler" counts handlers whose `on Ev(x)` trigger has words after the event's name, not whether the body reads the binder.
- The `ifarm` MIXED column's `partner` case (arms' one type unlike the other operand) is judged arm by arm today and already refused; the survey counts it anyway so a zero is a zero.
