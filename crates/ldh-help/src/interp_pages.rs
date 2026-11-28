//! The pages of the verbs that run a game on the interpreter: `ldh run`,
//! `ldh trace` and `ldh test` (07 ▸ Verbs, ▸ `ldh test`).

use crate::exit_codes::ExitCode;
use crate::verb::{Class, Flag, VerbPage, Worked, exit};

const LOGIC_TICKS: Flag = Flag {
    name: "--logic-ticks N",
    help: "how many logic ticks to run",
};
const KEYS: Flag = Flag {
    name: "--keys TOKENS",
    help: "hold buttons: 'START@30 -START@31', each @N a logic tick from 0",
};
const KEYS_FILE: Flag = Flag {
    name: "--keys-file FILE",
    help: "more key tokens from a file, after --keys; # starts a comment",
};
const SCENE: Flag = Flag {
    name: "--scene S",
    help: "start in scene S instead of the game's start scene",
};
const RAND_SEED: Flag = Flag {
    name: "--rand-seed N",
    help: "the default random stream's state at power-on, 1 to 65535",
};
const ALLOW_DEBUG: Flag = Flag {
    name: "--allow-debug",
    help: "exit 0 even if a debug check stopped the run",
};
const STEP_BUDGET: Flag = Flag {
    name: "--step-budget N",
    help: "the steps one tick may run before it stops (default 4194304)",
};
const WALL_GUARD: Flag = Flag {
    name: "--wall-guard SECONDS",
    help: "stop after this much host time, 1 to 3600 (default 60)",
};
const TARGET: Flag = Flag {
    name: "--target T",
    help: "the machine to run for (default: the game's target:); this ldh builds dmg",
};

const BUDGETS: &str = "budget_exhausted: a tick ran past --step-budget (reproducible); \
                       wall_guard: the run took longer than --wall-guard (not reproducible)";
const UNREADABLE: &str = "PATH is missing or unreadable or holds no .ldh file, \
                          or the game has errors (check_failed; ldh check lists them)";
const UNSUPPORTED: &str = "the game uses a construct the interpreter does not run yet";

pub(crate) fn run_page() -> VerbPage {
    VerbPage {
        verb: "run",
        summary: "run a game on the interpreter and say where it got to",
        usage: "ldh run [PATH] [--logic-ticks N] [--keys TOKENS] [--keys-file FILE] [--scene S] \
                [--rand-seed N] [--trace FILE] [--shot FILE] [--shot-scale N] [--on interp|rom] \
                [--state] \
                [--allow-debug] [--step-budget N] [--wall-guard SECONDS] [--target T] [--json] [--]",
        body: "\
PATH is a game directory (default .) or a .ldh file. The game is checked
first, and one with an error does not run. It starts at power-on in its
start scene, or in --scene S, and runs N logic ticks (default 600).
--keys holds buttons: START@30 presses Start from logic tick 30 and
-START@31 lets it go from tick 31. Ticks count from 0, and each @N is a
logic tick, not a frame; otherwise the tokens are gbcli's. It prints the
ticks it ran and the scene it ended in. A debug check (an overflow, an
index out of bounds, a checked as that does not fit, a while past its
max) stops the run in its tick, or at power-on, and prints a line
saying which. What ran before a stop prints at exit 3 and 5 too. --state
prints the compared state at the end, one row per field, as raw values
(px and fx in 256ths, a bool 0 or 1) under the names a trace uses. A
key event at or past the last tick is never read; a warning on stderr
names it. --shot writes the screen after the last tick as a PNG of the
four shades, its sprites, tiles and font converted by gbcli (LDH_GBCLI,
else gbcli on PATH); a game with no art needs no gbcli. The interpreter
draws a canvas blank in that PNG, though the run keeps its pixels (read
them with ink_at). A game that stamps a sprite onto a canvas needs gbcli
for any run, since the stamp draws from the converted art. To see a
canvas, or what the cartridge itself shows, write --on rom --shot FILE:
the game is built as ldh measure builds it and played in gbcli for the
ticks and keys given (the @N of a key is a logic tick, as above), and the
screen is written as a PNG, with a fingerprint of its pixels that two
runs of one picture share. A picture drawn in the last ticks may still be
on its way to the screen (a canvas's trickle sends about 7 tiles a tick),
so run a few ticks past the last key. --on rom takes --shot and no
interpreter flag (--trace, --state, --scene, --rand-seed, --allow-debug,
--step-budget).",
        class: Class::Act,
        needs: "runs the game in memory; --on rom builds and runs a ROM in a temporary folder; changes no file but --trace's and --shot's",
        flags: vec![
            Flag {
                name: "--logic-ticks N",
                help: "how many logic ticks to run (default 600)",
            },
            KEYS,
            KEYS_FILE,
            SCENE,
            RAND_SEED,
            Flag {
                name: "--trace FILE",
                help: "also write the trace there, one JSON record per tick",
            },
            Flag {
                name: "--shot FILE",
                help: "also write the screen after the last tick there as a PNG",
            },
            Flag {
                name: "--shot-scale N",
                help: "write the shot N times the screen, 1 to 8 (default 1), nearest \
                       neighbour so a glyph or a HUD reads",
            },
            Flag {
                name: "--on interp|rom",
                help: "the machine to play on (default interp); rom builds the ROM, plays it \
                       in gbcli and writes the --shot screen, a canvas included",
            },
            Flag {
                name: "--state",
                help: "print the compared state at the end, one row per field",
            },
            ALLOW_DEBUG,
            STEP_BUDGET,
            WALL_GUARD,
            TARGET,
            Flag {
                name: "--json",
                help: "print {ok, result: {target, logic_ticks, ran, scene, stopped, trace, \
                       shot, state, unapplied_keys}, warnings} as one line; at exit 3 or 5, \
                       ok is false and error sits beside the result",
            },
        ],
        exits: vec![
            exit(
                ExitCode::Success,
                "every tick ran, or a debug check stopped it and --allow-debug was given",
            ),
            exit(ExitCode::No, "a debug check stopped the run"),
            exit(
                ExitCode::Usage,
                "an unknown flag; a bad value (--rand-seed 0, a key token, a scene the \
                 game does not declare); --on rom with no --shot, or with an interpreter \
                 flag; or --sav, which is not built yet",
            ),
            exit(ExitCode::Conflict, BUDGETS),
            exit(
                ExitCode::Unreadable,
                "PATH or --keys-file is missing or unreadable, PATH holds no .ldh file, \
                 the game has errors (check_failed; ldh check lists them), or gbcli \
                 refused its art for --shot (build_failed)",
            ),
            exit(
                ExitCode::Environment,
                "the game uses a construct the interpreter does not run yet (unsupported); \
                 --trace or --shot could not be written (io_failed); the game stamps a \
                 sprite onto a canvas, or --shot or --on rom was given, and gbcli is \
                 missing or failed (toolchain_missing)",
            ),
        ],
        example: Worked {
            command: "ldh run pong --logic-ticks 120 --keys 'START@30 -START@31' --state",
            shows: "presses Start at tick 30, runs 120 ticks, and prints where every field ended",
        },
    }
}

pub(crate) fn trace_page() -> VerbPage {
    VerbPage {
        verb: "trace",
        summary: "the interpreter's trace, one JSON record per logic tick",
        usage: "ldh trace [PATH] --logic-ticks N [--keys TOKENS] [--keys-file FILE] [--scene S] \
                [--rand-seed N] [--allow-debug] [--step-budget N] [--wall-guard SECONDS] \
                [--target T] [--json] [--]",
        body: "\
Runs the game as ldh run does and prints one line of JSON per logic
tick: record k is the state after tick k - 1, its fields sorted by name.
Values are raw: px and fx in 256ths, a bool 0 or 1, an enum its index.
The same input gives the same bytes, so a trace diffs against a saved
one. A debug check, at power-on or in a tick, ends the trace after the
records before it, with the check on stderr; so does an exit 3 or 5,
with its error. A key event at or past the last tick is never read; a
warning on stderr names it.",
        class: Class::Act,
        needs: "runs the game in memory; changes no file",
        flags: vec![
            LOGIC_TICKS,
            KEYS,
            KEYS_FILE,
            SCENE,
            RAND_SEED,
            ALLOW_DEBUG,
            STEP_BUDGET,
            WALL_GUARD,
            TARGET,
            Flag {
                name: "--json",
                help: "print {ok, result: {target, logic_ticks, records, stopped, \
                       unapplied_keys}, warnings} as one line; at exit 3 or 5, ok is false \
                       and error sits beside the result",
            },
        ],
        exits: vec![
            exit(
                ExitCode::Success,
                "every tick ran, or a debug check stopped it and --allow-debug was given",
            ),
            exit(ExitCode::No, "debug_check: a debug check stopped the trace"),
            exit(
                ExitCode::Usage,
                "no --logic-ticks, an unknown flag, or a bad value (--rand-seed 0, a key \
                 token, a scene the game does not declare)",
            ),
            exit(ExitCode::Conflict, BUDGETS),
            exit(
                ExitCode::Unreadable,
                "PATH or --keys-file is missing or unreadable, PATH holds no .ldh file, \
                 or the game has errors (check_failed; ldh check lists them)",
            ),
            exit(ExitCode::Environment, UNSUPPORTED),
        ],
        example: Worked {
            command: "ldh trace pong --logic-ticks 600 --keys 'START@30 -START@31' > idle.jsonl",
            shows: "saves 600 records, one per tick, to diff against a later run",
        },
    }
}

pub(crate) fn test_page() -> VerbPage {
    VerbPage {
        verb: "test",
        summary: "run the game's test blocks on the interpreter, or on the ROM too",
        usage: "ldh test [PATH] [--only ID] [--on interp|rom|both] [--step-budget N] \
                [--wall-guard SECONDS] [--target T] [--json] [--]",
        body: "\
Runs each test block from power-on, in its scene when it names one
(test P3 \"...\" in Play), and prints one row per test: its name, pass,
fail, rom-only or error, and its description. Under a failure come the
statement and both sides' values; under rom-only, the statements only
the ROM measures (expect lag, expect tear, screen), which the
interpreter skips, so the test is not passed; under an error, what
stopped it (a debug check, or a construct the interpreter does not run
yet). The last line counts them; a game with no test block passes, with
a warning on stderr. ldh help tests shows what a test can say.
--on rom builds the game as ldh build does and runs each test on the
ROM in gbcli, the interpreter beside it tick by tick: the test's writes
reach the ROM as pokes, and while the two agree on every field the
layout names, from power-on, the expects read the same values on both.
The first field that differs ends the test as diverged, with its tick
and both values. shown, played, a map's cell, lag, tear and screen (the
screen's map cells, not pixels) are read on the ROM. A test that reads
or writes what the layout does not carry (a var it leaves out, an
array, a reference), calls game code, or reads shown, screen or tear
just before power_cycle is skipped on the ROM with why, never passed;
power_cycle itself runs on both. One the backend cannot build is an
error. --on rom's rows are the ROM's and --on both's the worse of the
two; a skipped row does not fail the run. --std is not built yet.",
        class: Class::Act,
        needs: "runs the game in memory; changes no file",
        flags: vec![
            Flag {
                name: "--only ID",
                help: "run only the test of that name",
            },
            Flag {
                name: "--on interp|rom|both",
                help: "where to run the tests: the interpreter (the default), the built \
                       ROM, or both",
            },
            STEP_BUDGET,
            WALL_GUARD,
            TARGET,
            Flag {
                name: "--json",
                help: "print {ok, result: {target, on, tests, pass, fail, rom_only, error}, \
                       warnings} as one line, with skipped, diverged and each test's rom \
                       on the ROM; at exit 3, ok is false and error sits beside the result",
            },
        ],
        exits: vec![
            exit(
                ExitCode::Success,
                "every test passed, or is rom-only, or was skipped on the ROM",
            ),
            exit(
                ExitCode::No,
                "a test failed, diverged on the ROM, or an error stopped one",
            ),
            exit(
                ExitCode::Usage,
                "an unknown flag, an --only that names no test, or --std, which is not \
                 built yet",
            ),
            exit(
                ExitCode::Conflict,
                "budget_exhausted: a tick, or a test's statements between ticks, ran past \
                 --step-budget (reproducible); wall_guard: the run took longer than \
                 --wall-guard (not reproducible); the rows print first",
            ),
            exit(ExitCode::Unreadable, UNREADABLE),
            exit(
                ExitCode::Environment,
                "the interpreter cannot run the game at all (unsupported); a construct \
                 it does not run inside one test is that test's error; on the ROM, no \
                 gbcli (toolchain_missing)",
            ),
        ],
        example: Worked {
            command: "ldh test pong --only P3",
            shows: "runs test P3 alone; exit 1 if it fails, with both sides' values",
        },
    }
}
