//! `ldh fix`'s page (07 ▸ Verbs: `fix`; 08 ▸ `ldh fix`; leaf RMwCla).

use crate::exit_codes::ExitCode;
use crate::verb::{Class, Flag, VerbPage, Worked, exit};

pub(crate) fn fix_page() -> VerbPage {
    VerbPage {
        verb: "fix",
        summary: "apply the fixes ldh check and ldh lint print",
        usage: "ldh fix [PATH] [--only CODE]... [--all] [--dry-run] [--rev [FILE=]h-...]... \
                [--target T] [--json] [--]",
        body: "\
PATH is a game directory (default .) or one .ldh file, as ldh check reads
it. Each fix: line of ldh check, and of ldh lint once the game checks, is
applied, every edit of one diagnostic together; then the game is checked
again, and a fix that would add an error is skipped and its file kept.
Where two fixes overlap, the one ldh check prints first is applied and
the other skipped. A suggestion: line can change a value, so it is
applied only with --all; without it, fix says how many were left. Each
edit prints as FILE:LINE OLD → NEW (CODE), a skipped one saying why; then
rev FILE h-... for each file written. Files are written only after every
edit is settled, each replaced by a rename. Run it again after a fix that
uncovers more.",
        class: Class::Act,
        needs: "rewrites the game's files; --dry-run changes none",
        flags: vec![
            Flag {
                name: "--only CODE",
                help: "apply this code's edits alone (repeatable); suggestions still need --all",
            },
            Flag {
                name: "--all",
                help: "apply suggestions too: edits that can change a value",
            },
            Flag {
                name: "--dry-run",
                help: "write nothing; print the report and a unified diff",
            },
            Flag {
                name: "--rev [FILE=]h-...",
                help: "refuse, writing nothing, if FILE changed since ldh check printed this \
                       rev (repeatable; FILE= may be left out when PATH is one file)",
            },
            Flag {
                name: "--target T",
                help: "the machine to check for (default: the game's target:); this ldh builds dmg",
            },
            Flag {
                name: "--json",
                help: "print {ok, result: {target, dry_run, applied, skipped, \
                       suggestions_left, changed, files, diff?}, warnings} as one line",
            },
        ],
        exits: vec![
            exit(
                ExitCode::Success,
                "the fixes were applied or skipped, or there were none; errors may remain",
            ),
            exit(
                ExitCode::Usage,
                "an unknown flag, more than one PATH, a file that is not .ldh, an --only \
                 code with no fix, or a --rev that names no file of the game",
            ),
            exit(
                ExitCode::Conflict,
                "rev_mismatch: a file changed since its --rev, and nothing was written",
            ),
            exit(
                ExitCode::Unreadable,
                "PATH is missing or unreadable, or holds no .ldh file",
            ),
            exit(
                ExitCode::Environment,
                "io_failed: a file could not be written (the message names any file \
                 already rewritten)",
            ),
        ],
        example: Worked {
            command: "ldh fix --dry-run .",
            shows: "each fix the game's diagnostics carry, and the diff, with no file written",
        },
    }
}
