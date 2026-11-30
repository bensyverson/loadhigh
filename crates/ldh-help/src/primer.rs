//! The primer bare `ldh` prints (07 ▸ Documentation layers: at most 40
//! lines), in gbcli's layout: what it is, the verbs by class, the first
//! command, where every other door is, and the exit codes (the DX note of
//! 2026-11-09).

use std::fmt::Write;

use crate::exit_codes::ExitCode;
use crate::render::wrapped_words;
use crate::topic::Topic;
use crate::verb::{Class, Verb};

/// Where the verb lists wrap.
const WIDTH: usize = 78;

/// The first command 07 gives, once `new` and `run` are built; until then
/// the first command is one this `ldh` runs.
const FIRST: &str = "ldh new mygame && ldh run mygame --logic-ticks 120 --shot first.png";
const FIRST_FOR_NOW: &str = "ldh check game.ldh    (or a game directory; default .)";

/// The primer, ending in a newline.
pub fn primer() -> String {
    let mut out = String::from(
        "ldh: LoadHigh, a language for making Game Boy games.\n\n\
         A game is typed state plus scripts that wait across frames. ldh checks it,\n\
         runs it before it is compiled, and builds a ROM through gbcli.\n\n",
    );
    for &class in Class::ALL {
        let mut listed: Vec<String> = Verb::ALL
            .iter()
            .filter(|v| v.class() == class)
            .map(|v| {
                let name = match v {
                    // assets has one subcommand in edition 1 (07 ▸ Verbs).
                    Verb::Assets => "assets show",
                    v => v.name(),
                };
                if v.is_built() {
                    name.to_owned()
                } else {
                    format!("{name} (not built)")
                }
            })
            .collect();
        if class == Class::Read {
            // fmt is an act verb, but `fmt --check` only reads.
            listed.push("fmt --check".to_owned());
        }
        let names: Vec<&str> = listed.iter().map(String::as_str).collect();
        let label = format!("  {:9}  ", class.word());
        wrapped_words(&mut out, &label, &names, ", ", WIDTH);
        let _ = writeln!(out, "{:13}{}", "", class.gloss());
    }
    let _ = writeln!(
        out,
        "\nBuilt so far: {}.\nEvery other verb says it is not built yet (exit 2).\n",
        Verb::built().join(", ")
    );
    let first = if Verb::New.is_built() && Verb::Run.is_built() {
        FIRST
    } else {
        FIRST_FOR_NOW
    };
    let _ = writeln!(out, "First:  {first}");
    out.push_str("Stale?  ldh help version: is this ldh current, and how to update it\n");
    out.push_str("Learn:  ldh help recipes (goal, code, command), ldh help traps\n");
    out.push_str("Help:   ldh VERB --help (one worked example each)\n");
    wrapped_words(
        &mut out,
        "        ldh help TOPIC: ",
        &Topic::names(),
        " ",
        WIDTH,
    );
    out.push_str("        ldh help codes, ldh help CODE (as ldh help D-LOOP-UNBOUNDED)\n");
    let exits: Vec<String> = ExitCode::ALL
        .iter()
        .map(|c| format!("{} {}", c.code(), short(*c)))
        .collect();
    let _ = writeln!(out, "Exit:   {}", exits.join(", "));
    out
}

/// The exit code's word on the primer's one line, as gbcli's primer has it.
fn short(code: ExitCode) -> &'static str {
    match code {
        ExitCode::Success => "ok",
        ExitCode::No => "no",
        ExitCode::Usage => "usage",
        ExitCode::Conflict => "conflict/budget",
        ExitCode::Unreadable => "unreadable",
        ExitCode::Environment => "environment",
    }
}
