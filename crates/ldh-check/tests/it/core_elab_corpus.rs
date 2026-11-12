//! The elaborator over whole programs (design part 12 ▸ The typed AST):
//! every corpus program today's checker accepts, and that needs neither a
//! literal-only local nor an untyped event payload (part 12 ▸ Inference
//! that stays, the inference leaf's), yields a typed AST, with no
//! diagnostic and no checker defect (leaf VCYufn's criterion), but for the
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

/// The programs that do not yield a typed AST yet, each with a reason it
/// gives, none of them a statement or declaration form of leaf VCYufn's:
/// expression forms and members the expression leaves left as defects
/// (part 12 Revision 6), types ldh-ir cannot say, and two differences to
/// classify. A ratchet: a program that starts yielding one must leave it.
const KNOWN: &[(&str, &str)] = &[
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
fn every_clean_corpus_program_without_inference_yields_a_typed_ast() {
    let mut failures = Vec::new();
    let mut known_failing = Vec::new();
    let mut typed = 0;
    for (path, src) in corpus() {
        let parse = ldh_syntax::check(&path, &src);
        if !parse.errors().is_empty() {
            continue;
        }
        let p = elaborated(&[parse]);
        if !p.old_clean || p.inference {
            continue;
        }
        if p.program.is_some() {
            typed += 1;
            continue;
        }
        let name = path.rsplit('/').next().unwrap_or(&path).to_owned();
        let why: Vec<String> = p
            .defects
            .iter()
            .chain(&p.diags)
            .chain(&p.earlier)
            .cloned()
            .collect();
        match KNOWN.iter().find(|(n, _)| *n == name) {
            Some((_, reason)) if why.iter().any(|w| w.contains(reason)) => {
                known_failing.push(name);
            }
            _ => failures.push(format!("{name}: {why:?}")),
        }
    }
    let fixed: Vec<&str> = KNOWN
        .iter()
        .map(|(n, _)| *n)
        .filter(|n| !known_failing.iter().any(|k| k == n))
        .collect();
    assert!(
        failures.is_empty() && fixed.is_empty(),
        "{typed} typed; not typed and not known:\n{}\nknown, now typed or failing otherwise (drop from KNOWN): {fixed:?}",
        failures.join("\n")
    );
}
