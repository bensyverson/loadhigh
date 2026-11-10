# DX friction log (started 2026-11-10)

What builders of LoadHigh programs trip on, kept in one place so that a pattern across several builders can be told from one builder's taste. Ben, 2026-11-10: "I'd like us to get further with game design and then figure out what multiple agents hit" (rulings ▸ Thirty-ninth round 6).

**How to use it.** A builder (an agent writing a program, an example or a kernel body) appends what cost it time: one row, with who hit it and where. When a row gains a second independent builder, or is plainly a defect rather than a preference, raise it as an open question in `design/11-open-questions.md` with options, and link it here. Checker bugs are not friction: file them in `job`.

Every brief for an agent that writes LoadHigh source should point here and ask for rows.

## Language

| # | friction | hit by | count | status |
|---|---|---|---|---|
| 1 | A `fn` cannot return a part's enum. | music example (`WjOBei`) | 1 | resolved: question 96 (b), applied 2026-11-10 (leaf `loCO0j`): `fn pick() -> lead.Hat` |
| 2 | Every assignment arm of a `match` needs braces (`0 => { lead.hat = .eighth }`). | music example (`WjOBei`) | 1 | open |
| 3 | A `match` arm takes no comma-joined alternatives. | music example (`WjOBei`) | 1 | open |
| 4 | A sprite cannot be chosen at run time, so four rows that differ only by sprite are four near-identical actor kinds. | music example (`WjOBei`) | 1 | open |
| 5 | Natural names are taken: `row` (by `messages rows N at row M`), and `none`, `cut`, `song`, `on`, `line`, `start`, `back` (reserved or built-in). | music example; tracker, roguelike and sequencer designers (`project/gotchas.md`, 2026-11-10) | 3 | open; the nearest to a pattern |
| 6 | A number stored in a song became a part's variant only through a hand-written `match`. | music example (`WjOBei`) | 1 | resolved: question 97 (b), applied 2026-11-10 (leaf `loCO0j`): `min(pt.hat, 2) as lead.Hat` |
| 7 | An enum's member count cannot be named, so clamping a stored number to a part (`min(pt.hat, 2) as lead.Hat`) or cycling an enum (`((trick as u8 + 1) % 6) as sequencer.Trick`) writes the count by hand, and it goes stale when a variant is added. | music example rewrite (`loCO0j`) | 1 | open |
| 8 | A scene that only calls a kernel can still need `voices`: the music app's power-on scene Begin plays nothing, but its `sequencer.rewind` calls `halt` and so `sound.stop` on every voice, which stops the interpreter in a scene that owns none. Nothing at the call says so, and `ldh check` does not: D-VOICES-UNDECLARED looks only for a program with no `voices` anywhere, and only at its own calls (question 107). | sound applier (`5vUXyz`), reading the example while making `voices all` real | 1 | open: a per-scene check (the voices a scene's calls can reach, against its `voices`) would need question 107 (b)'s call graph |
| 9 | An angle offset to the left cannot be written plainly. With byte angles a `u8`, `-SPREAD` is D-NEGATE-UNSIGNED and `256 - SPREAD` widens to `i16`, so the S4 shmup writes `(0 - SPREAD) as! u8` for −20°, and an angle difference `(angle_of(b) - angle_of(a)) as! u8`. | invented-names applier (`MtMvWz`), rewriting `spikes/s4/shmup.ldh` | 1 | open |

## To measure, not yet observed

- **Are forms that are words separated by spaces clear?** (Ben, 2026-11-10.) `goto X seamless fade N` and `messages rows N at row M` are token efficient, but the order of the words is something a writer must remember. Evidence would be builders writing the words in the wrong order or leaving one out (question 94's `goto X fade N` is the one predicted case; nobody has been observed writing it). Record each such slip here with the line as written.
