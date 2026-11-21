//! `ldh fmt`'s page (07 ▸ Verbs: `fmt` and `fmt --check`; 08 ▸ `ldh fmt`;
//! leaf scRfQd).

use crate::exit_codes::ExitCode;
use crate::verb::{Class, Flag, VerbPage, Worked, exit};

pub(crate) fn fmt_page() -> VerbPage {
    VerbPage {
        verb: "fmt",
        summary: "rewrite a game's files in the one canonical form",
        usage: "ldh fmt [PATH] [--check] [--json] [--]",
        body: "\
PATH is a game directory (default .) or one .ldh file, as ldh check reads
it. Each file not in canonical form is rewritten and its name printed:
two spaces a level, one statement a line (a ; splits them), { on its
line, spaces around operators and after commas, table columns aligned, a
line past 100 columns wrapped after an operator or a comma, blank lines
run together. Comments, map literals, strings and the order of fields,
handlers and the script stay as written. --check changes nothing, prints
the files it would change and exits 1 if there is one. A file with a
syntax error, or a field after a handler or the script (D-ORDER), has its
diagnostics printed, and then fmt writes no file at all: it rewrites a
game only when it can format every file. Each file is replaced by a
rename, so a write that fails leaves it as it was.",
        class: Class::Act,
        needs: "rewrites the game's files; --check changes none",
        flags: vec![
            Flag {
                name: "--check",
                help: "change nothing; print the files fmt would change, exit 1 if any",
            },
            Flag {
                name: "--json",
                help: "print {ok, result: {check, changed, errors, warnings, lints}, \
                       warnings} as one line",
            },
        ],
        exits: vec![
            exit(
                ExitCode::Success,
                "formatted, or with --check, every file is already canonical",
            ),
            exit(
                ExitCode::No,
                "--check found a file to change, or a file has a syntax error or D-ORDER \
                 (and nothing was written)",
            ),
            exit(
                ExitCode::Usage,
                "an unknown flag, more than one PATH, a file that is not .ldh, or \
                 --rev (not built yet)",
            ),
            exit(
                ExitCode::Unreadable,
                "PATH is missing or unreadable, or holds no .ldh file",
            ),
            exit(
                ExitCode::Environment,
                "io_failed: a file could not be written (the message names any file \
                 already rewritten); or unsupported: the formatter's own check failed, \
                 and nothing was written",
            ),
        ],
        example: Worked {
            command: "ldh fmt --check examples/pong/pong.ldh",
            shows: "prints nothing and exits 0: Pong is in canonical form",
        },
    }
}
