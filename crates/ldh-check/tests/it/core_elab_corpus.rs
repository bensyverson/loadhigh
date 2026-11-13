//! The elaborator over whole programs (design part 12 ▸ The typed AST):
//! every corpus program today's checker accepts yields a typed AST, with
//! no diagnostic and no checker defect (leaf VCYufn's criterion, and leaf
//! KVxl2Z's gVG once the two inferences that stay were built), but for the
//! programs [`KNOWN`] lists.

use std::path::Path;

use ldh_check::core_lang::debug::elaborated;

fn sources_in(dir: &str) -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(dir);
    let mut paths: Vec<_> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "ldh"))
        .collect();
    paths.sort();
    paths
        .into_iter()
        .map(|p| {
            (
                p.display().to_string(),
                std::fs::read_to_string(&p).unwrap(),
            )
        })
        .collect()
}

fn corpus() -> Vec<(String, String)> {
    [
        "fixtures/programs",
        "fixtures/parse/s4",
        "fixtures/parse/design",
        "fixtures/parse/checker",
    ]
    .into_iter()
    .flat_map(sources_in)
    .collect()
}

/// The programs that do not yield a typed AST yet, by the end of their
/// path, each with a reason it gives, none of them a statement or
/// declaration form of leaf VCYufn's nor an inference of leaf KVxl2Z's:
/// expression forms and members the expression leaves left as defects
/// (part 12 Revision 6), types ldh-ir cannot say, and two differences to
/// classify. A ratchet: a program that starts yielding one must leave it.
const KNOWN: &[(&str, &str)] = &[
    // Programs that needed an inference, and now stop at other defects.
    ("blocks.ldh", "the name shapes"),
    ("s4/pong.ldh", "the built-in shown with these arguments"),
    ("round3-battle.ldh", "the name spells"),
    ("round3-blocks.ldh", "a std module's member"),
    ("rpg.ldh", "the name classes"),
    ("topdown.ldh", "a std module's member"),
    ("plat.ldh", "a std module's member"),
    ("platformer.ldh", "a std module's member"),
    ("raster.ldh", "a std module's member"),
    ("round3-respawn.ldh", "a std module's member"),
    ("shmup.ldh", "no type for the root Actor field frame"),
    ("sokoban.ldh", "a written type ldh-ir cannot say: Cell"),
    (
        "05-kernel-racer.L408.ldh",
        "the built-in sin with these arguments",
    ),
    ("05-kernel-sequencer.L115.ldh", "a std module's member"),
    ("05-kernel-sequencer.L600.ldh", "a std module's member"),
    // `pool Protocol` and a module's protocol: ldh-ir's `Type::Pool`
    // names a kind only.
    ("05-kernel-shmup.L135.ldh", "a parameter with no type: into"),
    (
        "ThirtyFirstRound.a_pool_type_takes_a_path.ldh",
        "a parameter with no type: into",
    ),
    (
        "ThirtyFirstRound.a_proc_may_kill_through_a_pool_parameter.ldh",
        "a parameter with no type: into",
    ),
    // A font no declaration names, which today's checker accepts.
    (
        "Fonts.text_and_the_message_box_name_their_font.ldh",
        "a font that is no font",
    ),
    // `Dir` into `Dir?` (03:41 allows `Dir?`): fit refuses it.
    (
        "TwelfthRound.optional_dir.ldh",
        "expected Dir? in return of current_dir",
    ),
    ("TwelfthRound.registers_through_a_use.ldh", "the place reg"),
    (
        "TwentyEighthRound.a_dot_touching_a_reserved_word_starts_a_member.3.ldh",
        "is on an enum",
    ),
];

#[test]
fn every_clean_corpus_program_yields_a_typed_ast() {
    let mut failures = Vec::new();
    let mut known_failing = Vec::new();
    let mut typed = 0;
    let mut refused_by_judges: Vec<String> = Vec::new();
    for (path, src) in corpus() {
        let parse = ldh_syntax::check(&path, &src);
        if !parse.errors().is_empty() {
            continue;
        }
        // "Checks clean" is `ldh check`'s verdict: under shadow mode that
        // includes the judges' diagnostics, which the probe's `old_clean`
        // leaves out.
        let parses = [parse];
        let refused = ldh_check::check(&parses)
            .diagnostics
            .iter()
            .any(|d| d.severity == ldh_diag::Severity::Error);
        let p = elaborated(&parses);
        if refused && p.old_clean {
            // Refused by a judge alone (shadow mode): not clean, so a
            // known program here is neither typed nor failing.
            refused_by_judges.push(path.clone());
        }
        if !p.old_clean || refused {
            continue;
        }
        if p.program.is_some() {
            typed += 1;
            continue;
        }
        let name = path.rsplit('/').next().unwrap_or(&path).to_owned();
        let known = KNOWN.iter().find(|(n, _)| path.ends_with(&format!("/{n}")));
        let why: Vec<String> = p
            .defects
            .iter()
            .chain(&p.diags)
            .chain(&p.earlier)
            .cloned()
            .collect();
        match known {
            Some((n, reason)) if why.iter().any(|w| w.contains(reason)) => {
                known_failing.push((*n).to_owned());
            }
            _ => failures.push(format!("{name}: {why:?}")),
        }
    }
    let fixed: Vec<&str> = KNOWN
        .iter()
        .map(|(n, _)| *n)
        .filter(|n| !known_failing.iter().any(|k| k == n))
        .filter(|n| {
            !refused_by_judges
                .iter()
                .any(|p| p.ends_with(&format!("/{n}")))
        })
        .collect();
    assert!(
        failures.is_empty() && fixed.is_empty(),
        "{typed} typed; not typed and not known:\n{}\nknown, now typed or failing otherwise (drop from KNOWN): {fixed:?}",
        failures.join("\n")
    );
}
