# LoadHigh: open questions for Ben

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md). This file lists only what is open: new questions go here with options and a recommendation, and a question once ruled, decided, settled or withdrawn moves whole to [11-answered-questions.md](11-answered-questions.md), its ruling recorded in the [rulings doc](../2026-11-07-rulings-design-review.md). Numbers are shared between the two files and never reused. `python3 -I scripts/question_refs.py` checks the numbers and the links into both files.

## Open

### 131. What is an actor's `pal`, and what does it do on the DMG? (found 2026-11-10, leaf `0qr9f8`) — held by Ben on 2026-11-10 until the GBC build

03 lists `pal` among an actor's built-in fields and 09 says "sprites take `pal` per actor", but no part gives its type (`palette`? `palette?`, with `none` for the sheet's own?) or says what a DMG build does with it (OBP0 or OBP1, a shade map as `bg.pal` is, or nothing). 09 Revision 17 says only that it "is not changed by this revision". The help pages leave `pal` unexplained. **Recommendation:** decide with the GBC build; until then say in 03 that `pal` is a `palette?` that edition 1 checks and the DMG ignores. **Update (2026-11-13, Seventy-third round, ballot ▸ Already settled, stale or held):** the type is ruled, `palette?`, where `none` means the sprite's own palette (rulings ▸ Sixty-seventh round 4 (4)), and reading it on a kind with no sprite is an error (Sixty-first round 2); what a DMG build does with it stays held for the GBC build.
