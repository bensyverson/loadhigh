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

/// Reasons any program may give: a declaration the typed AST does not
/// build until its shape is designed, each a recorded defect (review rv47
/// F2; the manifest `game`, whose settings ldh-ir holds as expressions).
const GAP_REASONS: &[&str] = &["a declaration not built: game"];

/// More reasons, each a program's, beside [`KNOWN`]'s (review rv47): the
/// declarations rv47 had built (tables, rasters, a scene's settings, the
/// facts, a field's type) find programs today's checker accepts that are
/// wrong (a name no declaration gives) or that the typed AST cannot say.
/// Kept apart from `KNOWN` so the two lists change apart.
const ALSO_KNOWN: &[(&str, &str)] = &[
    // A union payload of type `foes.Index`, which symbols.rs does not
    // resolve (project/gotchas.md), and a `start` naming no scene.
    (
        "01-language.L154.ldh",
        "a field with no type: target of Action",
    ),
    ("01-language.L154.ldh", "a start that names no scene: Title"),
    (
        "Fonts.text_and_the_message_box_name_their_font.ldh",
        "a setting with no font",
    ),
    // A protocol field of a type no declaration gives.
    (
        "Parse.protocol_declaration.1.ldh",
        "a field with no type: cell of Pushable",
    ),
    (
        "Parse.protocol_field_marked_let_is_read_only.ldh",
        "a field with no type: mood of Talkable",
    ),
    // A scene's `map` naming no map, `sprites cycle keep` naming no kind.
    (
        "Parse.scene_declares_its_map.ldh",
        "a scene's map that is no map: well",
    ),
    (
        "ThirtyFifthRound.voices_sits_beside_the_other_settings.ldh",
        "a scene's map that is no map: stage1",
    ),
    (
        "ThirtyFirstRound.a_scene_may_keep_one_kind_out_of_the_cycle.ldh",
        "a setting with no kind",
    ),
    (
        "ThirtyFirstRound.a_scene_may_keep_several_kinds.ldh",
        "a setting with no kind",
    ),
    (
        "ThirtyFirstRound.sprites_cycle_sits_beside_the_other_settings.ldh",
        "a scene's map that is no map: stage1",
    ),
    (
        "ThirtyFirstRound.sprites_cycle_sits_beside_the_other_settings.ldh",
        "a setting with no kind",
    ),
    (
        "ThirtyFirstRound.the_kept_list_may_wrap_after_a_comma.ldh",
        "a setting with no kind",
    ),
    (
        "TwelfthRound.scene_settings_inside_a_scene_still_parse.ldh",
        "a scene's map that is no map: room",
    ),
    (
        "TwentySixthRound.raster_sits_beside_the_other_settings.ldh",
        "a scene's map that is no map: stage1",
    ),
    // A band reading its own raster as a value.
    (
        "TwelfthRound.raster_names_its_band_and_its_target.1.ldh",
        "not yet elaborated: the name road",
    ),
    // A cell naming nothing declared, and a row of more cells than columns.
    (
        "TwentyEighthRound.a_contextual_keyword_as_a_table_cell_is_a_name.1.ldh",
        "a row of 3 cells in a table of 2 columns",
    ),
    (
        "TwentyEighthRound.a_contextual_keyword_as_a_table_cell_is_a_name.1.ldh",
        "D-UNKNOWN-NAME at is not declared",
    ),
    (
        "TwentyEighthRound.a_contextual_keyword_as_a_table_cell_is_a_name.2.ldh",
        "D-UNKNOWN-NAME at is not declared",
    ),
];

/// The number of reasons each of [`KNOWN`]'s programs gives that gives
/// more kinds than its listed one: a program that picks up another defect,
/// or loses one, changes it (review rv47).
const REASON_COUNTS: &[(&str, usize)] = &[
    ("plat.ldh", 50),
    ("platformer.ldh", 51),
    ("raster.ldh", 8),
    ("round3-respawn.ldh", 10),
    ("shmup.ldh", 34),
    ("sokoban.ldh", 95),
    ("05-kernel-sequencer.L115.ldh", 112),
    // Typed once inference was built (leaf KVxl2Z), then stopped on
    // expression gaps (leaf Gq9lnJ) and the `game` declaration.
    ("blocks.ldh", 169),
    ("s4/pong.ldh", 10),
    ("round3-battle.ldh", 4),
    ("round3-blocks.ldh", 49),
    ("rpg.ldh", 99),
    ("topdown.ldh", 71),
];

/// Whether a program that yields no typed AST gives only the reasons the
/// lists give it (or as many as [`REASON_COUNTS`] says), and every reason
/// listed for it: each program's whole defect list is pinned (review
/// rv47).
fn only_known(path: &str, why: &[String]) -> bool {
    let listed: Vec<&str> = KNOWN
        .iter()
        .chain(ALSO_KNOWN)
        .filter(|(n, _)| ends_at(path, n))
        .map(|(_, r)| *r)
        .collect();
    let each_given = listed.iter().all(|r| why.iter().any(|w| w.contains(r)));
    let each_listed = match REASON_COUNTS.iter().find(|(n, _)| ends_at(path, n)) {
        Some((_, count)) => why.len() == *count,
        None => why
            .iter()
            .all(|w| listed.iter().chain(GAP_REASONS).any(|r| w.contains(r))),
    };
    each_given && each_listed
}

/// Whether `path` names the program a list entry `n` names: by the end of
/// the path, since two corpus programs are called pong.ldh.
fn ends_at(path: &str, n: &str) -> bool {
    path.ends_with(&format!("/{n}"))
}

/// The list entries (of [`KNOWN`] and [`ALSO_KNOWN`]) naming `path`.
fn listed_keys(path: &str) -> Vec<&'static str> {
    let mut keys: Vec<&'static str> = KNOWN
        .iter()
        .chain(ALSO_KNOWN)
        .map(|(n, _)| *n)
        .filter(|n| ends_at(path, n))
        .collect();
    keys.dedup();
    keys
}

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
        let why: Vec<String> = p
            .defects
            .iter()
            .chain(&p.diags)
            .chain(&p.earlier)
            .cloned()
            .collect();
        let keys = listed_keys(&path);
        if only_known(&path, &why) {
            known_failing.extend(keys.into_iter().map(str::to_owned));
        } else {
            failures.push(format!("{name} ({} reasons): {why:?}", why.len()));
        }
    }
    let fixed: Vec<&str> = KNOWN
        .iter()
        .chain(ALSO_KNOWN)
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
        "{typed} typed, {} known not to be; not typed and not known (or giving more than KNOWN, ALSO_KNOWN and GAP_REASONS list):\n{}\nknown, now typed or failing otherwise (drop from KNOWN): {fixed:?}",
        known_failing.len(),
        failures.join("\n")
    );
}
