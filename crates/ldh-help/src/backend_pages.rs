//! The pages of the verbs that run the compiler: `ldh ir` (07 ▸ Verbs, the
//! Read row).

use crate::exit_codes::ExitCode;
use crate::verb::{Class, Flag, VerbPage, Worked, exit};

pub(crate) fn ir_page() -> VerbPage {
    VerbPage {
        verb: "ir",
        summary: "the compiler's LIR for a game: layout, trails, walks and code",
        usage: "ldh ir [PATH] [--target T] [--json] [--]",
        body: "\
Checks the game as ldh check does and lowers it to LIR, the compiler's
intermediate form: every byte of state at its address, each owner's
trails with their record shapes (D none, R 2 bytes, T 4), each scene's
walk and emit dispatches, and every script as blocks. The text lists the
memory and each owner's trails; --json prints the whole LIR. It is for
inspection, not an interchange format, and changes as the backend grows.
A construct the backend does not lower yet is exit 5, named.",
        class: Class::Read,
        needs: "reads the game; changes no file",
        flags: vec![
            Flag {
                name: "--target T",
                help: "the machine to lower for (default the game's target:; dmg)",
            },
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
