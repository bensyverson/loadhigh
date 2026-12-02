//! The verbs of 07 ▸ Verbs: their names and classes, which this `ldh` has
//! built, and the page `ldh <verb> --help` (= `ldh help <verb>`) shows for
//! a built one. The executable parses its verb with [`Verb::from_name`], so
//! the primer, the pages and the parser share this one list.

use serde::Serialize;

use crate::exit_codes::ExitCode;
use crate::page::ExitCodeRow;

/// A verb's class (07 ▸ Verbs): what it may touch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Class {
    Help,
    Read,
    Act,
}

impl Class {
    pub const ALL: &'static [Class] = &[Class::Help, Class::Read, Class::Act];

    pub const fn word(self) -> &'static str {
        match self {
            Class::Help => "help",
            Class::Read => "read",
            Class::Act => "act",
        }
    }

    /// One line on what the class's verbs may touch.
    pub const fn gloss(self) -> &'static str {
        match self {
            Class::Help => "no game, build or network needed",
            Class::Read => "look at a game without changing it",
            Class::Act => "make, change, run or build a game",
        }
    }
}

macro_rules! verbs {
    ($($variant:ident = $name:literal, $class:ident;)*) => {
        /// One verb of `ldh <verb>`.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Verb {
            $($variant,)*
        }

        impl Verb {
            /// Every verb, in 07's table order.
            pub const ALL: &'static [Verb] = &[$(Verb::$variant,)*];

            /// The word typed after `ldh`.
            pub const fn name(self) -> &'static str {
                match self {
                    $(Verb::$variant => $name,)*
                }
            }

            pub const fn class(self) -> Class {
                match self {
                    $(Verb::$variant => Class::$class,)*
                }
            }
        }
    };
}

verbs! {
    Help = "help", Help;
    Doctor = "doctor", Help;
    Version = "version", Help;
    Check = "check", Read;
    Lint = "lint", Read;
    Budget = "budget", Read;
    Ir = "ir", Read;
    Assets = "assets", Read;
    New = "new", Act;
    Fmt = "fmt", Act;
    Fix = "fix", Act;
    Run = "run", Act;
    Play = "play", Act;
    Test = "test", Act;
    Build = "build", Act;
    Trace = "trace", Act;
    Oracle = "oracle", Act;
    Measure = "measure", Act;
}

impl Verb {
    /// The verb `name` names, read without case.
    pub fn from_name(name: &str) -> Option<Verb> {
        Verb::ALL
            .iter()
            .copied()
            .find(|v| v.name().eq_ignore_ascii_case(name))
    }

    /// Whether this `ldh` runs the verb. One that is not built says so,
    /// with exit 2, rather than pretending (07 ▸ Verbs).
    pub const fn is_built(self) -> bool {
        matches!(
            self,
            Verb::Help
                | Verb::Version
                | Verb::Check
                | Verb::Run
                | Verb::Play
                | Verb::Test
                | Verb::Trace
                | Verb::Ir
                | Verb::Build
                | Verb::Measure
                | Verb::Budget
                | Verb::Fmt
                | Verb::Fix
                | Verb::Lint
        )
    }

    /// The flags 07 ▸ Verbs gives a built verb that this `ldh` has not
    /// built yet, each with its value where only that value is unbuilt
    /// (`--on rom`). The parser refuses each as `not_built`, and a recipe
    /// that passes one says so.
    pub const fn flags_not_built(self) -> &'static [&'static str] {
        match self {
            // The battery save.
            Verb::Run => &["--sav"],
            // The backend, and the standard library's own tests.
            Verb::Test => &["--std"],
            // One scene's or one script's LIR alone.
            Verb::Ir => &["--scene", "--script"],
            // OAM, VRAM, the write queue and the static cycle bound.
            Verb::Budget => &["--oam", "--vram", "--writes", "--cycles"],
            // A file's revision, refused when it changed (07 ▸ Revisions).
            Verb::Fmt => &["--rev"],
            _ => &[],
        }
    }

    /// The verbs this `ldh` runs, in table order.
    pub fn built() -> Vec<&'static str> {
        Verb::ALL
            .iter()
            .filter(|v| v.is_built())
            .map(|v| v.name())
            .collect()
    }

    /// The verb's page, `None` while the verb is not built.
    pub(crate) fn page(self) -> Option<VerbPage> {
        match self {
            Verb::Check => Some(check_page()),
            Verb::Help => Some(help_page()),
            Verb::Version => Some(crate::version_page::version_page()),
            Verb::Run => Some(crate::interp_pages::run_page()),
            Verb::Play => Some(crate::play_page::play_page()),
            Verb::Trace => Some(crate::interp_pages::trace_page()),
            Verb::Test => Some(crate::interp_pages::test_page()),
            Verb::Ir => Some(crate::backend_pages::ir_page()),
            Verb::Build => Some(crate::backend_pages::build_page()),
            Verb::Measure => Some(crate::backend_pages::measure_page()),
            Verb::Budget => Some(crate::budget_page::budget_page()),
            Verb::Fmt => Some(crate::fmt_page::fmt_page()),
            Verb::Fix => Some(crate::fix_page::fix_page()),
            Verb::Lint => Some(crate::lint_page::lint_page()),
            _ => None,
        }
    }
}

/// `ldh <verb> --help`: what the verb does, its flags, its exit codes and
/// one worked example.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VerbPage {
    pub verb: &'static str,
    pub summary: &'static str,
    pub usage: &'static str,
    /// The prose, paragraphs separated by a blank line.
    pub body: &'static str,
    pub class: Class,
    /// What the class line says beyond the class's gloss.
    pub needs: &'static str,
    pub flags: Vec<Flag>,
    pub exits: Vec<ExitCodeRow>,
    pub example: Worked,
}

/// One flag of a verb.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Flag {
    pub name: &'static str,
    pub help: &'static str,
}

/// A worked example: a command and what it shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Worked {
    pub command: &'static str,
    pub shows: &'static str,
}

pub(crate) const fn exit(code: ExitCode, meaning: &'static str) -> ExitCodeRow {
    ExitCodeRow {
        code: code.code(),
        meaning,
        errors: Vec::new(),
    }
}

pub(crate) const JSON: Flag = Flag {
    name: "--json",
    help: "print {ok, result | error, warnings} as one line of JSON instead of text",
};

fn check_page() -> VerbPage {
    VerbPage {
        verb: "check",
        summary: "parse and type a game, and print its diagnostics",
        usage: "ldh check [PATH] [--target T] [--deny-warnings] [--color] [--json] [--]",
        body: "\
PATH is a game directory (default .), whose .ldh files, in every folder
but hidden ones and through folder links, are checked together as one
game, or a single .ldh file. Files are named from where ldh runs, so
every name opens from there. Each diagnostic gives the file, line and
column, the item it is in when there is one, its code, the message and a
remedy: FILE:LINE:COL[ in ITEM]: error[CODE]: ... ldh help CODE explains
a code. Then one rev FILE h-... line per file gives its content hash. A
game that declares a font has it converted by gbcli (LDH_GBCLI, else
gbcli on PATH) to report a glyph a literal draws that the font lacks,
D-FONT-MISSING-GLYPH; a game with no font needs no gbcli. A game with no
error is also lowered as ldh build lowers it: what the build will refuse
is W-BUILD-REFUSES (the interpreter runs it; what only its art, emitter
or link would refuse is ldh build's alone). A PATH that starts with - goes
after --.",
        class: Class::Read,
        needs: "never changes a file; needs no build, and gbcli only for a game that declares a font",
        flags: vec![
            Flag {
                name: "--target T",
                help: "the machine to check for (default: the game's target:); this ldh builds dmg",
            },
            Flag {
                name: "--deny-warnings",
                help: "count warnings as errors; they print as error[W-...]",
            },
            Flag {
                name: "--color",
                help: "color the severity labels with ANSI escapes",
            },
            Flag {
                name: "--json",
                help: "print {ok, result: {target, files, errors, warnings, lints}, warnings} as one line",
            },
        ],
        exits: vec![
            exit(ExitCode::Success, "no errors; warnings never change it"),
            exit(ExitCode::No, "at least one error"),
            exit(
                ExitCode::Usage,
                "an unknown flag, more than one PATH, a file that is not .ldh, or a \
                 --target this ldh does not build or the game does not declare",
            ),
            exit(
                ExitCode::Unreadable,
                "PATH is missing or unreadable, holds no .ldh file, or a folder link \
                 loops; or the game's target: is not one this ldh builds",
            ),
        ],
        example: Worked {
            command: "ldh check pong",
            shows: "checks every .ldh file under pong/; exit 1 if any has an error",
        },
    }
}

fn help_page() -> VerbPage {
    VerbPage {
        verb: "help",
        summary: "a topic, a recipe, a code or a verb's page",
        usage: "ldh help [TOPIC | recipes [WORD] | codes | CODE | VERB] [--json]",
        body: "\
ldh help lists the topics. ldh help recipes lists goals, and ldh help
recipes WORD prints the recipes it matches in full; ldh recipes is the
same. ldh help codes lists every diagnostic code, and ldh help CODE (as
ldh help D-LOOP-UNBOUNDED) explains one. ldh help VERB is the same page as
ldh VERB --help. Names are read without case; an unknown one is exit 2
with the nearest names.",
        class: Class::Help,
        needs: "no game, build or network needed",
        flags: vec![JSON],
        exits: vec![
            exit(ExitCode::Success, "the page printed"),
            exit(
                ExitCode::Usage,
                "nothing has that name, or the page is not built yet",
            ),
        ],
        example: Worked {
            command: "ldh help waiting",
            shows: "wait, until, race, par and every, with a checked example",
        },
    }
}
