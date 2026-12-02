//! The page of `ldh play`: a game on the interpreter in a window.

use crate::exit_codes::ExitCode;
use crate::verb::{Class, Flag, VerbPage, Worked, exit};

pub(crate) fn play_page() -> VerbPage {
    VerbPage {
        verb: "play",
        summary: "play a game on the interpreter in a window",
        usage: "ldh play [PATH] [--scale N] [--fps] [--scene S] [--rand-seed N] \
                [--step-budget N] [--target T] [--]",
        body: "\
PATH is a game directory (default .) or a .ldh file. The game is checked
first, and one with an error does not open a window. It starts at power-on
and runs at the Game Boy's frame rate, 59.7 ticks a second, until the
window closes or Escape is pressed. The picture is the interpreter's: it
shows what the game draws, not the cartridge's timing, so a tick that
would lag on hardware does not lag here (ldh measure and ldh budget say
how the ROM fares). A game's art is converted by gbcli (LDH_GBCLI, else
gbcli on PATH); a game with no art needs no gbcli. There is no sound yet.

Keys: Up, Down, Left, Right are the D-pad.
X is A, Z is B, Enter is Start, Backspace is Select.
Escape quits. A D-pad cannot press opposite directions together, so when
two are down the one pressed last counts, and the other counts again when
it comes up.

If the game stops (a debug check, or a tick past --step-budget), the last
frame stays in the window with the reason in its title; closing the window
prints the reason on stderr and exits with the code ldh run gives it.
--fps puts the tick rate and the slowest recent tick in the title, so a
game that takes longer than a frame to run shows it.",
        class: Class::Act,
        needs: "runs the game in memory and opens a window; changes no file",
        flags: vec![
            Flag {
                name: "--scale N",
                help: "draw each Game Boy pixel N by N screen pixels, 1 to 8 (default 4)",
            },
            Flag {
                name: "--fps",
                help: "show ticks a second and the slowest recent tick in the window title",
            },
            Flag {
                name: "--scene S",
                help: "start in scene S instead of the game's start scene",
            },
            Flag {
                name: "--rand-seed N",
                help: "the default random stream's state at power-on, 1 to 65535",
            },
            Flag {
                name: "--step-budget N",
                help: "the steps one tick may run before it stops (default 4194304)",
            },
            Flag {
                name: "--target T",
                help: "the machine to run for (default: the game's target:); this ldh builds dmg",
            },
        ],
        exits: vec![
            exit(
                ExitCode::Success,
                "the window was closed, or Escape was pressed",
            ),
            exit(ExitCode::No, "a debug check stopped the game"),
            exit(
                ExitCode::Usage,
                "an unknown flag, or a bad value (--scale 0, --rand-seed 0, a scene the \
                 game does not declare)",
            ),
            exit(
                ExitCode::Conflict,
                "budget_exhausted: a tick ran past --step-budget",
            ),
            exit(
                ExitCode::Unreadable,
                "PATH is missing or unreadable or holds no .ldh file, or the game has \
                 errors (check_failed; ldh check lists them), or gbcli refused its art \
                 (build_failed)",
            ),
            exit(
                ExitCode::Environment,
                "the game uses a construct the interpreter does not run yet \
                 (unsupported); gbcli is missing or failed (toolchain_missing); no \
                 window could be opened (io_failed)",
            ),
        ],
        example: Worked {
            command: "ldh play examples/pong --scale 3",
            shows: "opens Pong in a window three times the Game Boy's screen; Enter starts it",
        },
    }
}
