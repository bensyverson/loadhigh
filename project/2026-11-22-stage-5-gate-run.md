# Stage 5 gate run (2026-11-22, eighty-fifth session)

> **Superseded 2026-11-28 by [the edition 1 closure](2026-11-28-edition-1-closure.md).** This run's five were Pong, the platformer, Sokoban, the scroller and the Japanese adventure; the plan's five also include the music app, which this run left out and the closure counted by its own 59/59 run on both. The platformer's R7 figure below (coin8 10,471 M, 59.6%) is stale: the closure measured 9,733 M (55.4%) after step 4.6b and 4.7.

Leaf `3dQQDg`, run by agent gate85. The gate is edition 1's definition of done (edition 1 plan ▸ Goal): the five reference games pass `ldh test --on both`; R7 holds; `ldh fmt --check` is clean on every example game and `ldh lint`, `ldh fix` and `ldh help std` run as 07 says; no spike Python remains; every Stage 5 leaf is labeled reviewed.

## Result

| Criterion | Verdict |
|---|---|
| `qlu` the five reference games pass `ldh test --on both` | **passes**: 36 tests, all pass on both, nothing failed, diverged, skipped or errored |
| `ozv` R7 at or under 60% of the frame | **passes**: the platformer's worst gameplay tick is 59.6% (coin8), Sokoban's 42.6% (run600); 0.4 points of headroom on the platformer |
| `iQE` fmt, lint, fix, help std | **passes** after one sanctioned edit: examples/rpg failed `fmt --check` and was reformatted (▸ The rpg reformat); the other five games were already clean |
| `sVx` no spike Python; every Stage 5 leaf reviewed | **pass**: no spike Python remains; 45 of the 46 unlabeled done leaves had evidence and are now labeled `reviewed`; the main thread then reviewed `pcDa8N`'s two tests and labeled it (▸ Review) |

Tree: the worktree at main 14e101c3, with only rpg.ldh reformatted. `cargo build -q -p ldh` first. gbcli: `/Users/ben/git/gbcli/target/debug/gbcli` (`gbcli 0.1.0 (SameBoy ea667ad+patches.1637b0eb)`), set as `LDH_GBCLI` on every call that reaches it (gotchas ▸ 2026-11-22). Logs are in the worktree's `target/` (not committed): `gate-s85-<game>.log`, `gate-s85-r7*.log`, `gate-s85-fmt-*.log`, `gate-s85-lint-*.log`, `gate-s85-fix-*.log`, `gate-s85-help-std.log`, `gate-s85-suite.log`.

## The reference games

Command, per game: `LDH_GBCLI=/Users/ben/git/gbcli/target/debug/gbcli target/debug/ldh test --on both examples/<game>`, from a scratch zsh loop over the six folders. Wall is `date +%s` around each call, on a shared machine.

| Program | Tests on both | Pass | Exit | Wall |
|---|---|---|---|---|
| examples/pong | 7 | 7 | 0 | 2 s |
| examples/platformer | 8 | 8 | 0 | 2 s |
| examples/sokoban | 6 | 6 | 0 | 1 s |
| examples/scroller | 7 | 7 | 0 | 9 s |
| examples/adventure | 8 | 8 | 0 | 2 s |
| examples/rpg (not a gate game) | 11 | 3 | 0 | 8 s |

The adventure's A6 to A8 are screen tests: their rows read `interp: rom-only, rom: pass`, and the summary counts them as passes on both (`0 rom-only`). The scroller prints two W-CAMERA-CLAMPED warnings, as at Stage 4. The music app, a reference game in the plan, is not a gate game in this run's brief: it lives at `crates/ldh-interp/tests/it/music_app/music.ldh`, its tests run in the warm suite, and its `fmt --check` is not repeated here.

**examples/rpg** passes R8, R9 and R10 on both; the other eight (R1 to R7 and S8) pass on the interpreter (R3 `rom-only` there, a screen test) and are skipped on the ROM, each with its reason: they call `new_game` or `save` (game code that runs on the interpreter only), or `roll_encounter` (whose reads ldh does not check against the layout yet), or write `var party` (a value the trace does not carry). These rows match the pins in `crates/ldh/tests/it/test_on_rom.rs ▸ prerelease_the_rpg_agrees_on_both_where_the_rom_runs_its_tests` exactly, and were the same before and after the reformat.

## R7

`LDH_GBCLI=… python3 -I scripts/r7_figures.py target/r7-s85` (the platformer, `fixtures/programs/plat.ldh`), then `… python3 -I -B scripts/r7_figures.py target/r7-s85-soko sokoban`. All exited 0. The two edition-1 scenes are the platformer's and Sokoban's (edition 1 plan ▸ 4, "the platformer and Sokoban of S7").

| Scenario | Gameplay worst (tick) | % frame | Mean | Ticks over the frame |
|---|---|---|---|---|
| run-jump | 9,085 (35) | 51.7% | 6,380 (36.3%) | 0 |
| stand | 7,535 (293) | 42.9% | 6,773 (38.6%) | 0 |
| ceiling | 9,167 (28) | 52.2% | 6,476 (36.9%) | 0 |
| **coin8** | **10,471 (8)** | **59.6%** | 6,453 (36.8%) | 0 |
| goto | 8,459 (31) | 48.2% | 5,547 (31.6%) | 0 |
| Sokoban run600 | 7,477 (326) | 42.6% | 3,675 (20.9%) | 0 |
| Sokoban p-wall | 3,918 (17) | 22.3% | 3,335 (19.0%) | 0 |
| Sokoban p-free | 6,659 (17) | 37.9% | 3,358 (19.1%) | 0 |
| Sokoban p-shove | 7,364 (17) | 41.9% | 3,356 (19.1%) | 0 |
| Sokoban undo-shove | 7,364 (17) | 41.9% | 3,362 (19.2%) | 0 |

**The platformer is 107 M worse than at Stage 4**: coin8 was 10,364 M (59.0%) there and is 10,471 M (59.6%) now, so 63 M are left under the gate (60% of 17,556 is 10,533.6 M). This run does not locate where the 107 M came from; every other platformer scenario moved by 107 to 116 M too (run-jump 8,978 to 9,085), which points to a per-tick cost common to all of them, not to coin8's own path. Sokoban's 42.6% matches handoff 59's figure.

> **Located the same session (leaf `eCJPor`):** the growth is one commit, 928247af (Ben's kernel-audit rulings: std.platformer's `Controls` intent and the hazard in `Hit`), +106 M on coin8, with about 1 M of noise; its parent 63ea6a58 measures 10,365 M. Of the 106: `platformer.control` +77 (building `pad()`'s `Controls` and reading it back from WRAM, which ldh-opt's block-local forwarding cannot remove), Hero's frame +15, `touch` +14 and `step` +8 (one more `Hit` byte set and copied), the STAT interrupt's landing −8. All five scenarios grow because all five run that kernel code every tick, not from a runtime cost. The +77 is an optimizer gap, filed as a leaf; measured with `python3 -I -B scripts/r7_figures.py WORKDIR` per commit, each with its own `target/`.

The scroller's own gate, for the record: `… python3 -I -B scripts/r7_figures.py target/r7-s85-scroll scroller` gives a worst gameplay tick of 17,166 M (97.8%, x2-run-level1, tick 602) and no tick over the frame, under its 100% gate (rulings ▸ Hundred-sixth round; [the scroller levers](2026-11-19-r7-scroller-levers.md)). It was 96.3% on 2026-11-19 and 96.8% in handoff 59. The script's docstring still says the scroller's gate is 85%, the figure that ruling replaced.

## fmt, lint, fix and help std

**`ldh fmt --check`**, per game: `target/debug/ldh fmt --check examples/<game>`. Pong, the platformer, Sokoban, the scroller and the adventure exit 0. examples/rpg exited 1 (listing `examples/rpg/rpg.ldh`) and exits 0 after the reformat below. `examples/music` holds no `.ldh` (its art only), so it exits 4 with `source_unreadable`: "every example" means the game folders.

**The rpg reformat.** `target/debug/ldh fmt examples/rpg` rewrote rpg.ldh from 788 lines to 840 (`git diff --stat`: 74 insertions, 22 deletions). Every change is layout: a one-line `if … { a; b }` or `for … { if … { a; b } }` block split one statement a line (15 lines, `git diff examples/rpg/rpg.ldh | grep -c -E '^-.*\{.*;.*\}'`), the `classes` and `foe_kinds` tables' numeric columns right-aligned, two call continuations re-indented to four spaces (`member_from`, `setup_foes`), and the two `order` array literals (one in `round`, one in test R2) wrapped at the line limit. No token changed; ldh-fmt reparses its own output and refuses if the tree or the tokens differ (gotchas ▸ 2026-11-20). Pins checked: `grep -rn -E 'rpg\.ldh|examples/rpg' crates fixtures scripts examples/rpg/tools` lists the tests that read the file; none pins a line number or a text the reformat moved. `fixtures/parse/s4/rpg.ldh` is a separate, static transcription (not a copy of examples/rpg), `wide_row_texts.rs`'s `rpg.ldh:142` is still `member_from`'s `return`, and the design parts' `rpg.ldh:NNN` citations are dated records of the file at the time. Then `LDH_GBCLI=… cargo test --quiet --workspace --no-fail-fast` passed (20 test binaries, 0 failed), and `python3 -I -B -m unittest discover -s scripts` ran 194 tests, OK. `ldh test --on both examples/rpg` after the reformat gives the same eleven rows as before (compared row by row).

**`ldh lint`**, per game: `target/debug/ldh lint examples/<game>`. Pong and Sokoban exit 0 with no lint. The rest exit 1, which `ldh lint --help` ▸ EXIT defines as "at least one lint": the platformer `L-UNUSED` (sfx `jump_sfx`); the scroller four `L-UNUSED` (frames `hero.fall` and `flag.up`, sfx `jump_sfx`, actor Lift's field `home`); the adventure and the RPG `L-LONG-FILE` (466 and 840 lines, against 400). Each prints its remedy and a `rev` line per file, as 07 ▸ Verbs and ▸ Revisions say. These are lints on the example games, not gate failures; the criterion is that the verb runs as specified.

**`ldh fix`**: `target/debug/ldh fix --dry-run examples/<game>` exits 0 with no edit on all six games (none has a fixable diagnostic). On a scratch program whose `let n` is assigned, `ldh check` reports `error[D-LET-REASSIGNED]` with `fix: fixme.ldh:2 let → var` (exit 1); `ldh fix fixme.ldh` prints `fixme.ldh:2 let → var (D-LET-REASSIGNED)` and the new `rev` (exit 0), the file now reads `var n`, and `ldh check` exits 0.

**`ldh help std`** (exit 0) lists nine modules: std.platformer, std.sound, std.sequencer, std.grid, std.racer, std.bands, std.hw.gb.reg, std.shmup, std.framing. That is `ldh_std::Module::ALL` (`crates/ldh-std/src/lib.rs`, nine entries) and the nine files of `crates/ldh-std/std/`. The page is rendered from those declarations (`crates/ldh-help/src/std_page.rs` iterates `Module::ALL`), as sync rule 3 requires, and `ldh help std grid` prints the module's prose and members. The three modules in `ldh_std::UNEMBEDDED` (std.topdown, std.blocks, std.ui) have no declarations and are not listed.

## Spike Python

`find . -name '*.py' -not -path './target/*' -not -path './.claude/*'` finds none under `spikes/`, which holds only its README (no spike is in progress). The Python that remains is `scripts/` (analysis tooling and its tests, each in scripts/README.md), `examples/rpg/tools/compose_songs.py` (the RPG's song generator) and `crates/ldh/tests/it/shot_game/art.py` (a test game's art). `grep -ln 'spikes/' scripts/*.py` finds nothing, so no script reads a spike folder. Spikes S0 to S16 were retired on 2026-11-20 ([the audit](2026-11-20-python-spike-audit.md), leaf `8XJh4q`).

## Review

`job --db /Users/ben/git/loadhigh/.jobs.db ls nTMObh --status done --leaves --without-label reviewed --no-truncate` listed 46 leaves. Each was traced to its commit (`git log --grep=<id>`, the handoffs' ▸ Commits lines) and the review that covered it (the handoffs' ▸ Reviews tables). The 45 with evidence were labeled with `job --as gate85 … label add … with reviewed`; the same listing afterwards shows only `pcDa8N`.

**Review leaves**, review work themselves: `VvC1Ls` (rv229), `XiETD9` (rv230), `58GyTa` (rv231), `OaNrNm` (rv232), `ZQavke` (rv233), `gzq3tr` (rv234), `V0mdrg` (rv235), `qPlfpc` (rv236), `YE0qS5` (rv237), `Hiltvz` (rv238), `JVluie` (rv239), `XwVSGF` (rv240), `Rc9Hmi` (rv241).

**Design, decision and planning leaves**, with no code, out of review's scope (review.md: review "covers code meant to be kept"): `iDdZnb` (Design the DMG shade table: project/2026-11-21-dmg-shade-table.md), `aOn8hZ` (Audit the Python spikes: 8d784e78, the audit doc, a backlog entry and a README count), `yP6Bsr` (Decide what the Japanese reference game is: no commit), `vzRuYR` (Stage 5 placeholder: 29d7a5ed, the Stage 5 plan).

**Build and fix leaves:**

| Leaf | Commit | Review |
|---|---|---|
| `y0nCst` the Japanese reference game | 585a99ee | rv213 (handoff 66); its fix 6e19c1d6 by rv216 |
| `pidCUv` rv210's findings | 69da06d8 | verified by rv210's probes (handoff 66) |
| `xskPjX` stack overflows, quadratic scene reach | fb4bd107 | rv216 (handoff 67) |
| `YNGEOP` the audit's meaning-keeping fixes | e3f9a63b (and 32071937) | rv217 (handoff 67); 32071937 by rv201 (handoff 64) |
| `AOBOdQ` deletion fixes | e3f9a63b | rv217 (handoff 67) |
| `WdaJy2` rv214's findings in ldh fix | b39dbe3b | fix verified against rv214's probes: the commit adds `crates/ldh-fix/tests/it/rv214_probes.rs`, 13 tests, none ignored, green in this run's suite |
| `IpVz2I` rv216's findings | 6f93a05e | fix verified against rv216's red probes: the commit removes five `#[ignore = "red: rv216 F1/F2/F3"]` in `rv216_probes.rs` |
| `8BFLIo` a sheet padded past 1024 pixels | f181330b (test only; the fix is gbcli b5a231c) | fix verified against rv109's red probe: the 8x640 probe is un-ignored and passes |
| `gbAe6r` rv217's findings | 738512c7 | ver217, all five verified (handoff 70) |
| `sWhV94`, `7mogoL`, `WWqCe0` menu start, stored text in a font, await as a value | 86ff93d2 | rv222 (handoff 69) |
| `mMteOW` phase the pre-release result pass | 1e13492d (scripts/pre-release.sh) | fix verified against rv224 F1's reproduction: the result pass that failed 5 of its guards passed 260 of 260 on the session's run (handoff 69 ▸ Pre-release suite) |
| `6oTqDy` D-PROC-WAITS' remedy | 9acc93f2 (waits78) | rv240 (handoff 73) |
| `ofSWY5` a palette with a built-in's name | 1e5f63d1 | rv240 (handoff 73) |
| `ZouqXa` a palette name's leading character | 160f764e | rv242 (handoff 74) |
| `Rs0iNT` a palette name with a leading underscore (rv240 F4) | 160f764e; its probe un-ignored in ff56942e | rv242 (handoff 74) |
| `D8zEDb` 04 and question 960 (docs) | 273dc01c | rv242 (handoff 74) |
| `wF8Smz`, `9eCP3S`, `wB6JNW` rv240 F1 to F3 | ff56942e | rv242 (handoff 74) |
| `gkIazN` a saved named glyph | 88c66d1e | rv243 (handoff 74) |
| `h99Bqf`, `esb4Vs`, `pGQnBV`, `YQuSo0` save glyphs, Errata 410, doc comments | 48770a9b | rv243 (handoff 74) |
| `93KHGh`, `x8HiA1` a picture in a table cell, a cell 16 edits map | 75628301 (and a2eba456, 05's correction) | rv243 (handoff 74) |

**No evidence: `pcDa8N`** (a race or par in a finally slips past D-FINALLY-EFFECT, suspected). The main thread confirmed it is not a defect and pinned that with two tests in e06fe791 (`crates/ldh-check/tests/it/finally_effect.rs`), with no product code changed. No review lists e06fe791, and the suspicion came from a fixer (fix221), not from a reviewer's red probe, so there is no probe to verify against. It is left unlabeled. A review of e06fe791's two tests, or a ruling that a test-only confirmation is out of scope, would close it.

> **Closed the same session by the integrator:** the main thread read e06fe791's two tests: one asserts D-FINALLY-EFFECT at the inner `wait` of a race and of a par in a finally; the other asserts a race and a par whose branches cannot wait are accepted. Both directions of the suspicion are pinned, with no product change to review, so `pcDa8N` is labeled `reviewed`.

**Stage 5 still has eight open leaves**, which the criterion's "every Stage 5 leaf" does not cover since they are not done: `oKMkVI` (sprite parts' offsets), `VCOSu8` (a general finally), `MXR7Ww` (stored text, the rest), `KJpgLi` (variable fonts, the rest), `bUYajW` (rv232 F1, gbcli), `6oQVhC` (the cell-16 tear flag, suspected), `qMi1ZF` (a cell 16 edits map within the hardware map), `OcJKf2` (a cut body's whole-ring camera jump, rv251). `job --db … ls nTMObh --leaves --no-truncate` lists them. Whether they block closing Stage 5 or move out of it is a call for the integrator.
