# ldh's CLI against gbcli and the house rules (2026-11-09)

**The answer.** Most of it matches. `ldh` has the same primer layout, the same verb-class idea, the same exit-code table, the same `remedy:` line, and the same `--json`/`--as`/`--rev` vocabulary as gbcli. It follows most of `agents-md/modules/cli-design.md`. Where it differs, the differences are mostly accidental. The worst are these:

1. **`--ticks N` means a different unit in each tool.** In gbcli it is a budget in 2^23 Hz hardware ticks. In ldh it is logic ticks, about one per frame. The two differ by a factor of about 140,000.
2. **ldh's errors have no stable code.** They also have three different first-line shapes. gbcli always prints `gbcli: CODE: message` with `remedy:` on the next line.
3. **`--json` has different shapes.** gbcli prints its protocol envelope (`{id, ok, rev, result|error, warnings}`). ldh prints a bare result. Errors are routed differently too.
4. **`ldh recipes` and `ldh schema` are unknown verbs**, but gbcli accepts both `gbcli recipes` and `gbcli help recipes`.
5. **Files in output are named differently.** ldh names them relative to the game directory. gbcli names them relative to the working directory.

Nothing in the design documents chose any of these over gbcli's convention. The one deliberate difference is `--json` on help.

**What was audited.** (A) The design: [07-toolchain-cli.md](design/07-toolchain-cli.md) ▸ Verbs (lines 36–78) and ▸ Documentation layers (lines 80–107). (B) The binary as built at HEAD `e59b384`: `cargo build -p ldh`, then `target/debug/ldh`, plus `crates/ldh` and `crates/ldh-help`.

**The references.** (1) `/Users/ben/git/agents-md/modules/cli-design.md`, rule by rule. (2) gbcli as it actually behaves, at `/Users/ben/git/gbcli/target/debug/gbcli`. That build is from 2026-11-09 15:07, and `version --json` reports `"protocol":5`.

> The `target/release/gbcli` binary is stale. It was built on 2026-11-07 23:49 and `version --json` reports `"protocol":1`. Its `help exit-codes` has no `wall_guard`, and its `--dir` text is older. Nothing below relies on it.

**How the commands were run.** Every command ran from an empty scratch directory. A wrapper printed stdout, stderr and the exit status separately.

## Differences

The rows are ordered by how badly each would trip an agent that uses both tools. "Design" means 07 (or 08 where cited). "Binary" means `target/debug/ldh`.

| # | What | gbcli (command that shows it) | ldh (design / binary) | cli-design rule | Deliberate? | Recommendation |
|---|---|---|---|---|---|---|
| 1 | **`--ticks N` unit** | A budget in 2^23 Hz ticks, two per T-cycle: `gbcli run --help` ("--ticks N  tick budget"); unit in `crates/cli/src/help/hardware.rs:18`. Frames are `--frames N` (default 600). The same flag is on `measure --help`. | Logic ticks on `run`, `trace`, `oracle`, `measure` and the primer's first command (07:42, 53, 56–58). `ldh run x --ticks 120` is 2 s of game time; `gbcli run --ticks 120` is about 15 µs. The `@N` in `--keys` is also a tick in ldh (08 D-KEYS-OPPOSING "at tick 12") but a frame in gbcli (`run --help`: "frame offsets"). | Grammar ▸ "a flag that means one thing on one verb means the same on all" (here, across sibling tools) | Accidental: no doc compares them. | **Align ldh.** Open question 1 |
| 2 | **Error shape and codes** | Always `gbcli: CODE: message`, then `remedy: …`, on stderr, with a stable snake_case code: `gbcli frobnicate` → `gbcli: bad_request: unknown command`. `gbcli help exit-codes` lists the codes under each exit number. | No code anywhere. There are three first-line shapes: `ldh: unknown verb …` with a `verbs:` line *before* `remedy:` (`ldh frobnicate`); `ldh check: no flag --bogus`; and no prefix at all for help and not-built errors: `unknown help topic …`, `too many words: …` + `usage:` (`ldh help check extra`), and `ldh run is not built yet …` + `for now:` with no `remedy:`. Sources: `crates/ldh/src/args.rs:147–157`, `sources.rs:144`, `lib.rs:30–35`. 07:143 relays gbcli errors "verbatim", so later one stderr will mix both shapes. | Errors that teach (met in substance); house table ▸ "an agent learns it once" | Accidental: 07 never specifies ldh's error line. | **Align ldh:** `ldh: CODE: message` / `remedy: …` for every CLI error, with codes listed in `ldh help exit-codes`. Reuse gbcli's code names where the meaning is the same (`bad_request`, `toolchain_missing`, `wall_guard`, `budget_exhausted`). Open question 3 |
| 3 | **`--json` shape** | Always the protocol envelope `{"id":"cli","ok":…,"rev"?,"result"\|"error":{code,exit,message,remedy},"warnings"}` (`gbcli version --json`; schema in `gbcli schema` ▸ Response). | A bare result: `ldh check --json` → `{files, errors, warnings, lints}`. `ldh help --json` → a page, or `{"kind":"unknown-topic",…}` with no `code`, `exit` or `remedy`. 07:38 says only "the typed result". | Output ▸ "a stable machine shape" | Accidental: never compared. | **Ask Ben.** Open question 2 |
| 4 | **Errors under `--json`** | Errors from argv parsing print text on stderr only (`gbcli build --bogus --json`, `gbcli frobnicate --json`). An error the op returns prints the JSON line on stdout **and** the text on stderr (`gbcli build --json` in an empty dir). Ruled in gbcli `project/2026-11-06-design.md:971`; code in `crates/cli/src/render/mod.rs:33–41`. | `ldh help --json` prints the error as JSON on stdout, with nothing on stderr (`ldh help nosuch --json`; `lib.rs:48`). `ldh check --json` prints load errors as text only (`ldh check nosuch.ldh --json`). The two verbs disagree with each other. | Output ▸ stdout is the API | help: documented at 07:76, but without reference to gbcli. check: accidental. | **Align ldh** to gbcli's rule: always print the text error on stderr, and also print the JSON on stdout once the verb produces a typed result. |
| 5 | **`recipes`, `schema` as top-level verbs** | Both forms work: `gbcli recipes` = `gbcli help recipes`, and `gbcli schema` = `gbcli help schema`. The primer advertises the top-level forms. | Only `ldh help recipes` and `ldh help schema` work. `ldh recipes` → `ldh: unknown verb`, exit 2, with no hint. The design is ambiguous: 07:43 lists `recipes` and `schema` in the same cell as top-level `doctor` and `version`, while 07:88 and 07:92 say `ldh help recipes`. | Discoverability ▸ "the primer, then the verb's help, then `recipes` … then `schema`" | Not chosen: the [DX note](2026-11-09-help-layer-dx-note.md) discusses recipe *words* and `--json`, not routing. | **Align ldh:** accept `ldh recipes` and `ldh schema` as aliases of the `help` forms, as gbcli does. |
| 6 | **File names in output** | Relative to the working directory: `gbcli new game` prints `created path=game/src/main.asm`; `gbcli build game` prints `file=game/src/bad.asm`. ROM errors give the absolute path. | Relative to the game directory: from the same cwd, `ldh check lgame` prints `src/main.ldh:8:1`, but `ldh check lgame/src/main.ldh` prints `lgame/src/main.ldh:8:1` (07:73). The same file gets two names, and the first cannot be opened from the cwd. This is an open review finding. | Errors that teach ▸ "names the thing by its path" | Documented at 07:73, but without reference to gbcli. | **Align ldh:** name files relative to the cwd, as gbcli does. Keep the game-relative path only in `--json`, if at all. |
| 7 | **`--seed N`** | The RAM seed (power-on RAM contents) for a *new session*, default 0. An existing session refuses another (`gbcli run --help`, SESSION FLAGS). | The game's power-on RNG seed, default 1 (04-semantics:188), on `run` and `oracle` (07:53, 57). Nothing says what `oracle --seed` passes to the ROM side. | Grammar ▸ one meaning per flag | Accidental | **Ask Ben.** Open question 5 |
| 8 | **`measure`** | `measure FROM..TO`: an address span on a session copy, read class; `--ticks` is the hardware budget (`gbcli measure --help`). | `measure <path> [--scene S] [--ticks N]`: a whole-game profile attributed to statements (07:58). That is closer to gbcli's `run --profile`. | Grammar ▸ one shape per verb | Not compared | **Keep and document:** the ldh page says it profiles a whole game and points to `gbcli measure` for a span. Row 1 fixes `--ticks`. |
| 9 | **`build --out`** | `--out FILE`: the ROM, with `.sym`/`.map` beside it (`gbcli build --help`). | `--out dir` (07:55) | Grammar ▸ one meaning per flag | Accidental | **Align ldh:** `--out FILE.gb`, with the `.sym` beside it. If a directory is needed, give it another name (`--out-dir`). |
| 10 | **Warnings stream** | `warning: …` on stderr (`render/mod.rs:43–44`); under `--json`, in `warnings`. | Design 08:15 says "Warnings go to stderr". The binary prints `warning[W-UNREACHABLE]` on **stdout** (`ldh check warn.ldh`; `check.rs:85–91`). | Output ▸ stdout is the API | The binary contradicts 08. | **Ask Ben.** Open question 4 |
| 11 | **`--version` flag** | `gbcli --version` → `gbcli 0.1.0 (SameBoy …)`, exit 0 | `ldh --version` → `ldh: unknown verb --version`, exit 2. `ldh --help` *does* print the primer, so the two flags are inconsistent. | Help never has preconditions | Accidental | **Align ldh:** `--version` = `ldh version`. |
| 12 | **Wall-guard flag** | `--wall-guard SECONDS` (1–3600) on `run`; error `wall_guard`, exit 3 (`gbcli help exit-codes`) | 07:64 has a 60 s guard whose remedy is "raise the guard", but names no flag | Everything terminates | Not yet designed | **Align ldh:** name it `--wall-guard SECONDS`, the same range. |
| 13 | **Battery-save file** | `--sav PATH` on `power-cycle`, and the `sav` verb (`gbcli recipes`) | `run --sram f` (07:53), and the test statement `sram "file"` (07:135) | Grammar ▸ one meaning per flag | Accidental | **Align ldh:** `--sav`. |
| 14 | **PATH optional or required** | `gbcli build [DIR]` defaults to here | 07:38 says the target defaults to `.`, but the table writes `<path>` (required) for `run`, `build`, `trace`, `oracle` and `measure` (07:53–58) | Grammar ▸ one shape per verb class | 07 contradicts itself | **Align 07:** `[path]` everywhere. |
| 15 | **Syntax-error line shape** | n/a | The `ldh check --help` page says every diagnostic is `FILE:LINE:COL in ITEM: error[CODE]`. Syntax errors print no `in ITEM` (`09.ldh:13:5: error[D-ELSE-ON-NEW-LINE]`, `ldh check fixtures/diagnostics/s6`). This is the reviewer's finding, confirmed. | Never a plausible wrong answer (in the doc) | Accidental | Fix the page. |
| 16 | **Machine target flag** | The CLI uses `--gbc`; the protocol field is `target: "dmg"\|"gbc"` (`gbcli build --help`, `gbcli schema`). | `--target T` (07:68) | — | ldh's form matches gbcli's protocol name | **Keep.** Ask gbcli whether `--target dmg\|gbc` could be accepted beside `--gbc`. |
| 17 | **`rev` row** | `rev sN`: per session, no colon | `rev: FILE h-…`: per file (07:70, binary) | Reads carry a revision (both meet it) | ldh's scope is chosen (07:70); the spelling is not | **Keep the scope.** Spell the row `rev FILE h-…` to match gbcli's row grammar (no colon). |
| 18 | **Verb page sections** | USAGE / prose / CLASS / FLAGS (grouped) / **EXAMPLE**. Exit codes go in the prose (`gbcli build --help`). | The same sections plus **EXIT** (`ldh check --help`) | Grammar ▸ "one worked example" (both meet it) | Not compared | **Keep and document:** EXIT is an addition, not a conflict. |
| 19 | **Bare `help`** | `gbcli help` prints the primer | `ldh help` prints the topic list | — | Not compared | Keep. Low risk: both lead to the topics. |
| 20 | **Class names** | `new`, `build` and `assets` are in a `build` class; `act` means "advance the machine" | `new` and `build` are in `act`; `assets show` is in `read` (primer) | Grammar ▸ say which class | Not compared | Keep: different domains. Each page states its class. |

Two smaller observations. `ldh check`'s `fix:` line ends in a trailing space after `delete await` (`ldh check lgame`). Neither tool suggests a near verb for a typo (`gbcli bulid`, `ldh chekc`), but both suggest near help topics.

## cli-design.md, rule by rule

| Rule | Design (07) | Binary | Evidence |
|---|---|---|---|
| One shape per verb class; class in help | **Not met.** `<path>` vs `[path]` (row 14); `--ticks` and `--seed` conflict with the sibling tool (rows 1, 7) | Met | 07:38, 53–58; `ldh check --help` CLASS |
| Bare invocation is a primer; `--help` has one worked example | Met (07:42, 89) | Met: 22 lines (`ldh \| wc -l`); the check page has an EXAMPLE | `ldh`, `ldh check --help` |
| Help never has preconditions | Met (07:43, 82) | Met for what is built (run from an empty dir). `doctor`, `version` and `schema` are not built (exit 2). | `ldh doctor`, `ldh help schema grammar` |
| Bodies from files (`-F`) | Not yet applicable: no free-text input. `--keys-file` exists beside `--keys`. | n/a | 07:53 |
| Names; near misses; never a silent no-op | Met for help (07:94, 96) | Met for topics, codes and recipe words (`ldh help type` → "did you mean"). An unknown verb gives the list but no nearest name. | `ldh help type`, `ldh chekc` |
| Identity `--as` | Met (`--as`/`LDH_AS`, 07:78) | Not yet applicable | — |
| stdout is the API; `--json`; no color | Met (07:38) | **Partly met.** `--json` exists. Warnings go to stdout, against 08:15 (row 10). The JSON shape is not gbcli's (row 3). | `ldh check warn.ldh` |
| A write answers with what it made | Partly met: `fmt` prints the files and `fix` an edit report (07:51–52). What `new` prints is unstated (gbcli's prints `created path=` and `next command=`). | Not yet applicable | `gbcli new game` |
| Read after write is settled | Not yet applicable | n/a | — |
| Reads carry a revision | Met: per file (07:70) | Met: `rev:` per file | `ldh check lgame` |
| Rows over documents | Met (`help codes` and recipe lists one per line, 07:88, 107) | Met | `ldh help recipes` |
| House exit-code table | Met (07:66) | Met (`ldh help exit-codes`), but no codes are listed under each exit as gbcli lists them (row 2) | `ldh help exit-codes` |
| Assertion verbs exit 1 | Met (07:64) | Met: `check` exits 1 on an error and 0 on warnings only | `ldh check warn.ldh` → 0 |
| Everything terminates | Met in principle (07:64). The guard flag is unnamed (row 12). | Not yet applicable | — |
| Errors name the path, what happened, the next command; tested | Met in intent | **Partly met.** `args`/`sources` errors have `remedy:` and tests (`args.rs:299–315`, `sources.rs:228–242`). Help and not-built errors have no `remedy:` line, and none has a code (row 2). | `ldh help check extra`, `ldh run` |
| Consequential destruction refused | Not yet applicable: `new` over an existing dir is unstated | n/a | 07:50 |
| Success messages teach | **Not met:** no verb's ack names a next command | `check` on a clean game prints only revs | `crates/ldh/src/check.rs:129–134` test |
| Never a plausible wrong answer | Met (unbuilt verb is exit 2; rom-only results reported, 07:62, 135) | Met | `ldh run …` → exit 2 |
| Ephemeral by default; state by name; append-only log | Met (`.ldh/events.jsonl`, 07:78) | Not yet applicable | — |
| Stateless over a daemon | Met (spawns `gbcli serve` per run, 07:143) | n/a | — |
| Batches | Not yet applicable: no batch verb | n/a | — |
| Progressive discoverability | Met (07:84–92) | Partly met: `schema` and verb pages are not built; `ldh recipes` misses (row 5) | `ldh recipes` |
| Cheaper sibling of every read | Met (`--state` before `--shot`; `assets show` text before `--png`, 07:49, 53) | n/a | — |
| Deterministic; golden test | Met (07:149) | Met: the primer is compared with `ldh_help::primer()` | `crates/ldh/tests/cli.rs:93` |
| Library + thin executable | Met (07:26, 29) | Met: `main.rs` is 14 lines | `wc -l crates/ldh/src/main.rs` |
| Kick the tires first (DX note) | **Partly met:** there is a DX note for help only, none for the verbs or their flags | — | [DX note](2026-11-09-help-layer-dx-note.md) |
| Tests drive the binary; every error path reads its remedy | Met (07:29) | Partly met: binary tests exist (`tests/cli.rs`), but the not-built test accepts `built verbs:` in place of a remedy (`lib.rs:134`) | — |

## What matches and should stay

- **Primer layout.** Verb classes with a one-line role, then `First:`, `Learn:`, `Help:` and `Exit:` lines, and the same exit summary line (`ldh` vs `gbcli`).
- **Exit table.** The numbers 0–5 mean the same in both tools, and `help exit-codes` is the same command in both.
- **`VERB --help` = `help VERB`.** Both tools have one page per verb with CLASS and EXAMPLE sections.
- **Unknown flag.** Both report it as exit 2, and the remedy points to `VERB --help` (`gbcli build --bogus`, `ldh check --bogus`).
- **Unknown help topic.** Both report it as exit 2, with "did you mean" and the full topic list (`gbcli help budget`, `ldh help type`).
- **`traps` format and dev-loop recipe**, copied from gbcli (DX note).
- **Shared flag names.** `--json`, `--as` (with an env default), `--rev` (refuse if changed), `--keys`/`--keys-file` (gbcli's own `parse_keys`, 07:32), `--shot PATH`, `--png PATH`, `doctor` and `version`.
- **`help --json`.** A chosen improvement (DX note; 07:94).
- **The verb page's EXIT section.** An addition, not a conflict.

## Open questions for Ben

1. **What does ldh call its tick budget?** The options are:
   - (a) Rename it to `--frames N` on every verb, and `@N` stays frames as in gbcli. This is right only if a logic tick is one frame by definition, which holds on the interpreter. On the ROM, `wTicks` lags the frame count when the game lags.
   - (b) Keep the unit and rename the flag `--logic-ticks N`, or something like it.
   - (c) Keep `--ticks` and document the difference.
   - (d) Ask gbcli to rename its hardware tick flag.

   **Recommendation: (a) if a logic tick is a frame by definition, else (b).** (c) is the trap this audit is about. (d) asks a published tool to change for a sibling that has not shipped.
2. **The `--json` shape.** The options are:
   - (a) Use gbcli's envelope `{ok, rev?, result | error:{code,exit,message,remedy}, warnings}` on every verb.
   - (b) Keep bare results, and give errors a fixed `{error:{code,exit,message,remedy}}`.
   - (c) Keep what is built.

   **Recommendation: (a).** An agent that parses one tool's `.ok` and `.error.code` parses both. ldh also relays gbcli errors (07:143), and those already arrive in that shape.
3. **The error-code vocabulary.** The options are:
   - (a) snake_case codes shared with gbcli where the meaning is the same, plus ldh's own (`unknown_verb`, `not_built`, `path_missing`).
   - (b) ldh-only codes.

   **Recommendation: (a).** List them under each exit in `ldh help exit-codes`, as gbcli does. Diagnostics keep their `D-`/`W-`/`L-` codes, which are a separate namespace.
4. **Which stream do warnings go to?** The options are:
   - (a) stderr, as 08:15 and gbcli say.
   - (b) stdout, as built, with 08:15 corrected. For a checker, the diagnostics are the result.

   **Recommendation: (b), with 08 corrected in place.** The decision should be written down, because gbcli's rule points the other way.
5. **What does `--seed` mean?** The options are:
   - (a) Rename ldh's to `--rng-seed`, and keep `--seed` free to mean gbcli's RAM seed if `oracle` ever passes one.
   - (b) Keep `--seed` and document that it is the game's RNG.

   **Recommendation: (a)**, and say on `oracle --help` which seed reaches the ROM.
6. **The base for file names.** The options are:
   - (a) The working directory, as gbcli does.
   - (b) The game directory, as built.

   **Recommendation: (a).** Paths an agent can open from where it stands, which is the same in both tools.
