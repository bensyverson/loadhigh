//! The page of `ldh version`, where how `ldh` is installed and updated is
//! said (07 ▸ `ldh version`).

use crate::exit_codes::ExitCode;
use crate::verb::{Class, JSON, VerbPage, Worked, exit};

pub(crate) fn version_page() -> VerbPage {
    VerbPage {
        verb: "version",
        summary: "which ldh this is, and how to update it",
        usage: "ldh version [--json]    (the same: ldh --version)",
        body: "\
Prints the crate version, which many builds share, then the git commit this
ldh was built from, that commit's date, and its tree: dirty if what it is
built from (Cargo.toml, Cargo.lock, crates/ but their tests and examples)
held uncommitted or untracked changes, else clean. A build outside a git
checkout says unknown, as one installed with Homebrew does.

Installed with Homebrew (brew install bensyverson/tap/ldh)? Run brew update;
brew outdated then lists ldh if a newer release exists, and
brew upgrade ldh installs it. The rest of this page is for a checkout install.

Is it current? In your LoadHigh checkout, CHECKOUT, run
  git -C CHECKOUT log -1 --format=%H
after any git pull you want. The same hash, with tree: clean, is current. A
verb, flag or topic you expected and ldh lacks may mean it is not.

A checkout install goes into ~/.local/bin, which must be on PATH. In the
checkout, the same line installs and updates it:
  cargo install --path crates/ldh --root ~/.local --locked
Add --force if an ldh copied there by hand is in the way.",
        class: Class::Help,
        needs: "no game, build or network needed",
        flags: vec![JSON],
        exits: vec![
            exit(ExitCode::Success, "the version printed"),
            exit(ExitCode::Usage, "an unknown flag, or any argument"),
        ],
        example: Worked {
            command: "ldh version",
            shows: "ldh and its version, then its commit:, date: and tree: lines",
        },
    }
}
