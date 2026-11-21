//! `ldh lint`'s page (07 ▸ Verbs: `lint [path] [--only CODE] [--deny
//! CODE]`; 08 ▸ Lint catalog; leaf bFbVNK).

use crate::exit_codes::ExitCode;
use crate::verb::{Class, Flag, VerbPage, Worked, exit};

pub(crate) fn lint_page() -> VerbPage {
    VerbPage {
        verb: "lint",
        summary: "report the style and risk lints of a game that checks",
        usage: "ldh lint [PATH] [--only CODE] [--deny CODE] [--target T] [--json] [--]",
        body: "\
PATH is a game directory (default .) or one .ldh file, as ldh check reads
it. Every lint is on but L-EVERY-AWAIT-CADENCE, which is opt-in: it
informs of a choice, not a mistake, and reports only under --only
L-EVERY-AWAIT-CADENCE. Each lint prints as lint[L-...] with its remedy,
as ldh check prints a diagnostic, then one rev FILE h-... line per file.
A lint never changes ldh check's exit code; ldh lint exits 1 on any. A
game with an error reports its errors and no lint: fix those first.
--only and --deny may each be given more than once.",
        class: Class::Read,
        needs: "never changes a file; needs no build",
        flags: vec![
            Flag {
                name: "--only CODE",
                help: "report this lint alone, an opt-in one included (an L- code; ldh help codes lists them)",
            },
            Flag {
                name: "--deny CODE",
                help: "count this lint as an error; it prints as error[L-...]",
            },
            Flag {
                name: "--target T",
                help: "the machine to check for (default: the game's target:); this ldh builds dmg",
            },
            Flag {
                name: "--json",
                help: "print {ok, result: {target, files, errors, warnings, lints}, warnings} \
                       as one line",
            },
        ],
        exits: vec![
            exit(ExitCode::Success, "no lint, and the game checks"),
            exit(ExitCode::No, "at least one lint, or the game has an error"),
            exit(
                ExitCode::Usage,
                "an unknown flag, more than one PATH, a file that is not .ldh, a code that \
                 is not a lint, or a --target this ldh does not build or the game does not \
                 declare",
            ),
            exit(
                ExitCode::Unreadable,
                "PATH is missing or unreadable, holds no .ldh file, or a folder link loops",
            ),
        ],
        example: Worked {
            command: "ldh lint pong --only L-UNUSED",
            shows: "lists each field, local or name under pong/ that nothing reads; exit 0 if none",
        },
    }
}
