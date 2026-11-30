//! The pages of the verbs that run the compiler: `ldh ir` (07 ▸ Verbs, the
//! Read row), `ldh build` and `ldh measure` (the Act rows).

use crate::exit_codes::ExitCode;
use crate::verb::{Class, Flag, VerbPage, Worked, exit};

/// `--passes LIST`: ldh-opt's passes over the LIR, for `ldh ir`, `ldh
/// build` and `ldh measure` alike.
pub(crate) fn passes_flag() -> Flag {
    Flag {
        name: "--passes LIST",
        help: "the optimization passes run on the LIR: all (default), none, or \
               names joined by commas (inline,forward)",
    }
}

pub(crate) fn ir_page() -> VerbPage {
    VerbPage {
        verb: "ir",
        summary: "the compiler's LIR for a game: layout, trails, walks and code",
        usage: "ldh ir [PATH] [--target T] [--passes LIST] [--json] [--]",
        body: "\
Checks the game as ldh check does and lowers it to LIR, the compiler's
intermediate form: every byte of state at its address, each owner's
trails with their record shapes (D none, R 2 bytes, T 4), each scene's
walk and emit dispatches, and every script as blocks, after the
optimization passes ldh build runs (--passes none shows the lowering's
own). The text lists the memory and each owner's trails; --json prints
the whole LIR. It is for inspection, not an interchange format, and
changes as the backend grows. A construct the backend does not lower yet
is exit 5, named.",
        class: Class::Read,
        needs: "reads the game; changes no file",
        flags: vec![
            Flag {
                name: "--target T",
                help: "the machine to lower for (default the game's target:; dmg)",
            },
            passes_flag(),
            Flag {
                name: "--json",
                help: "print {ok, result: {target, lir}, warnings} as one line",
            },
        ],
        exits: vec![
            exit(ExitCode::Success, "the game lowered"),
            exit(
                ExitCode::Usage,
                "an unknown flag, or --scene or --script (not built yet)",
            ),
            exit(
                ExitCode::Unreadable,
                "PATH is missing or unreadable, holds no .ldh file, or the game has errors \
                 (check_failed; ldh check lists them)",
            ),
            exit(
                ExitCode::Environment,
                "unsupported: the game uses a construct the backend does not lower yet",
            ),
        ],
        example: Worked {
            command: "ldh ir --json fixtures/programs/r13-wait.ldh",
            shows: "the order case's LIR: Late's three T records at +14, +18 and +22",
        },
    }
}

pub(crate) fn build_page() -> VerbPage {
    VerbPage {
        verb: "build",
        summary: "the game as a Game Boy ROM, built by gbcli",
        usage: "ldh build [PATH] [--out FILE.gb] [--target T] [--passes LIST] [--json] [--]",
        body: "\
Checks the game as ldh check does, lowers it to LIR, runs the optimization
passes over it, emits RGBDS assembly and has gbcli build it. Writes the
ROM, its .sym and the linker's .map beside it as gbcli's --out FILE does,
and FILE.layout.json, the map of every traced field's address that the
oracle reads. With no --out the ROM is named for PATH on disk, never for
the game declaration's name: a folder F gives F/build/F.gb (F is the
folder's own name, so ldh build . in pong/ gives build/pong.gb), and a
single file D/x.ldh gives D/build/x.gb. That build/ folder gets a
build/.gitignore of * (one already there stays), so the ROM never shows as
untracked; a folder named with --out is left as it is. A link error names
an assembly section; each is named for its .ldh line, so the error is
reported there. The cartridge header's title is the game declaration's
name uppercased, cut at 15, or its title: as written (at most 15
characters of printable ASCII). LDH_GBCLI names the gbcli binary, else
gbcli on PATH. A construct the backend does not lower yet is exit 5,
named.",
        class: Class::Act,
        needs: "reads the game; writes the ROM, its .sym and its layout map",
        flags: vec![
            Flag {
                name: "--out FILE.gb",
                help: "the ROM to write; the .sym, .map and .layout.json go beside it",
            },
            Flag {
                name: "--target T",
                help: "the machine to build for (default the game's target:; dmg)",
            },
            passes_flag(),
            Flag {
                name: "--json",
                help: "print {ok, result: {target, rom, sym, layout}, warnings} as one line",
            },
        ],
        exits: vec![
            exit(ExitCode::Success, "the ROM built"),
            exit(ExitCode::Usage, "an unknown flag, or --out with no value"),
            exit(
                ExitCode::Unreadable,
                "PATH is missing or unreadable, the game has errors (check_failed), or \
                 gbcli could not build the ROM (build_failed, at the .ldh line)",
            ),
            exit(
                ExitCode::Environment,
                "unsupported: a construct the backend does not lower yet; or gbcli is \
                 missing or failed (toolchain_missing), or a file could not be written",
            ),
        ],
        example: Worked {
            command: "ldh build fixtures/programs/r13-wait.ldh --out build/wait.gb",
            shows: "build/wait.gb, build/wait.sym and build/wait.layout.json",
        },
    }
}

pub(crate) fn measure_page() -> VerbPage {
    VerbPage {
        verb: "measure",
        summary: "the worst tick per scene on the built ROM, in M-cycles",
        usage: "ldh measure [PATH] [--logic-ticks N] [--keys \"A@10 -A@12 …\"] \
                [--keys-file f] [--target T] [--passes LIST] [--profile T] [--top N] \
                [--deny-warnings] [--wall-guard SECONDS] [--json] [--]",
        body: "\
Builds the game as ldh build does, into a folder of its own, and runs the
ROM in gbcli for --logic-ticks ticks (default 600) under the key script,
whose @N counts logic ticks from 0. A tick's cost is every M-cycle the CPU
ran between the tick before ending and this one ending: its own work, the
VBlank handler and the interrupt. Prints each scene's worst tick and its
share of the 17,556 M-cycle frame. A tick that starts a scene behind the
display-off cut (a goto to the scene already running included) and a
tick that runs with the display off (power-on's first tick, and a new
scene's first tick, which draws its picture) cannot be seen, so each is
listed but never the worst. A cut's body, with the camera's catch-up,
runs between two ticks with the display off: that wait is listed apart,
before the tick it delays, and left out of that tick's cost. A goto X
seamless keeps the display on, so its ticks count like any other. A
tick over the frame is the warning
W-TICK-OVERRAN, never an error, and the report then lists that tick's
costliest routines under the scene (own and with callees, by the
declaration each came from): the ROM runs again with gbcli's profile on
for it: that list, where the cycles went after the inliner has folded
the calls together, is what to read before rewriting anything. Own figures
count the cycles the CPU ran, as the tick does, and add up to it (in a tick
that follows a cut, to it and the cut's wait, whose routines are listed). With
callees also counts a wait in HALT inside, and counts a callee again in
each caller, so it is no sum; a line no call enters (runtime start-up,
0 calls) has none (no inclusive_m in --json). --profile T lists the costliest
routines of any tick, in the frame or over it, which is how to read a tick
that is close to the frame without passing it; --top N sets how many rows
each list shows (default 8). Choose keys
that drive the costly paths: the figure covers only the ticks that ran,
and a scene the keys never reach is \"not reached\". A script that visits
every action is long, so keep it beside the game as keys.txt, one event
or several a line, # starting a comment, and write ldh measure . --keys-file
keys.txt (ldh run and ldh trace read the same file, and a quoted string of
forty events is harder on a shell than a file). This is the authoritative
cycle figure; gbcli measure FROM..TO times one address span.",
        class: Class::Act,
        needs: "reads the game; builds and runs a ROM in a temporary folder",
        flags: vec![
            Flag {
                name: "--logic-ticks N",
                help: "the ticks to run and measure (default 600)",
            },
            Flag {
                name: "--keys \"…\"",
                help: "key events, [-]BUTTON@TICK; repeatable",
            },
            Flag {
                name: "--keys-file f",
                help: "key events from a file, after --keys",
            },
            Flag {
                name: "--target T",
                help: "the machine to build for (default the game's target:; dmg)",
            },
            passes_flag(),
            Flag {
                name: "--profile T",
                help: "list tick T's costliest routines, over the frame or not",
            },
            Flag {
                name: "--top N",
                help: "how many routines each list shows (default 8)",
            },
            Flag {
                name: "--deny-warnings",
                help: "exit 1 when a tick overran the frame",
            },
            Flag {
                name: "--wall-guard SECONDS",
                help: "gbcli's host-time guard on each request, 1-3600 (default 60)",
            },
            Flag {
                name: "--json",
                help: "print {ok, result: {target, logic_ticks, frame_m, scenes, top, \
                       profile?, unapplied_keys}, warnings} as one line",
            },
        ],
        exits: vec![
            exit(
                ExitCode::Success,
                "measured; a tick over the frame is a warning",
            ),
            exit(ExitCode::No, "--deny-warnings and a tick overran the frame"),
            exit(
                ExitCode::Usage,
                "an unknown flag or key event, or --scene (not built yet)",
            ),
            exit(
                ExitCode::Conflict,
                "a tick ran past 120 frames on the ROM (budget_exhausted), or gbcli's \
                 wall guard fired (wall_guard)",
            ),
            exit(
                ExitCode::Unreadable,
                "PATH is missing or unreadable, the game has errors (check_failed), or \
                 gbcli could not build, load or read the ROM (build_failed)",
            ),
            exit(
                ExitCode::Environment,
                "unsupported: a construct the backend does not lower yet; io_failed; or \
                 gbcli is missing or failed (toolchain_missing)",
            ),
        ],
        example: Worked {
            command: "ldh measure fixtures/programs/r19-scenes.ldh --logic-ticks 30 \
                      --keys \"SELECT@10 -SELECT@11\"",
            shows: "scene A's worst tick, 737 M-cycles (4.2%), and tick 10's change to B, exempt",
        },
    }
}
