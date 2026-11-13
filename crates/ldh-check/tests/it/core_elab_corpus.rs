//! The elaborator over whole programs (design part 12 ▸ The typed AST):
//! every corpus program today's checker accepts yields a typed AST, with
//! no diagnostic and no checker defect (leaf VCYufn's criterion, and leaf
//! KVxl2Z's gVG once the two inferences that stay were built), but for the
//! programs [`KNOWN`] lists. Defects and the elaborator's own error
//! diagnostics are pinned apart (review rv48 F4): a program today's checker
//! accepts that draws any elaborator error not in [`KNOWN_DIAGNOSTICS`]
//! fails, however many defects it also gives.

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
/// path, each with a defect it gives: expression forms and members the
/// expression leaves left as defects (part 12 Revision 6), types ldh-ir
/// cannot say, and differences to classify (leaf Gq9lnJ's report lists
/// which need a design decision). A ratchet: a program that starts
/// yielding one must leave it.
const KNOWN: &[(&str, &str)] = &[
    // Members of std modules ldh-std does not embed (std.blocks,
    // std.topdown, std.bands, std.shmup), which have no declarations to
    // merge (03 ▸ How `use std.m` resolves).
    ("blocks.ldh", "a written type ldh-ir cannot say: Playfield"),
    ("round3-blocks.ldh", "a std module's member"),
    ("topdown.ldh", "a std module's member"),
    ("raster.ldh", "a std module's member"),
    ("shmup.ldh", "a std module's member"),
    // std.grid, embedded (leaf 1Kvtb8): its bodies walk a protocol as a
    // set (`for p in Pushable`, `any(Blocking, …)`), which the elaborator
    // does not build yet, and an imported record's construction
    // (`Cell(x: 1, y: 1)` after `use std.grid { Cell }`) is a record with
    // no fields to it.
    ("rpg.ldh", "not yet elaborated: the name Pushable"),
    ("sokoban.ldh", "not yet elaborated: the name Pushable"),
    ("round3-battle.ldh", "the name spells"),
    // `settile`'s tile is typed by its map's tileset (03 ▸ Tile kinds and
    // frames, Revision 39), which the elaborator does not follow yet.
    ("plat.ldh", "no type for parameter tile of settile"),
    ("platformer.ldh", "no type for parameter tile of settile"),
    // `sin(x, 32)`: a second argument no part designs (05 ▸ Math tables,
    // Revision 38).
    (
        "05-kernel-racer.L408.ldh",
        "the built-in sin with these arguments",
    ),
    // Sprite parts (04 §7 ▸ Sprite parts): `lead.trick = .shades`.
    (
        "05-kernel-sequencer.L115.ldh",
        "a written type ldh-ir cannot say: lead.Who",
    ),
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
    // A font no declaration names, which today's checker accepts
    // (rulings ▸ Sixty-fourth round 2: refused).
    (
        "Fonts.text_and_the_message_box_name_their_font.ldh",
        "a font that is no font",
    ),
    ("TwelfthRound.registers_through_a_use.ldh", "the place reg"),
];

/// More defects, each a program's, beside [`KNOWN`]'s (review rv47): the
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
    // A scene's `map` naming no map, now an expression its name resolves
    // in (leaf Gq9lnJ), and `sprites cycle keep` naming no kind.
    ("Parse.scene_declares_its_map.ldh", "well is not declared"),
    (
        "ThirtyFifthRound.voices_sits_beside_the_other_settings.ldh",
        "stage1 is not declared",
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
        "stage1 is not declared",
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
        "room is not declared",
    ),
    (
        "TwentySixthRound.raster_sits_beside_the_other_settings.ldh",
        "stage1 is not declared",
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

/// The elaborator's error diagnostics on programs today's checker accepts,
/// each a difference for the convergence leaf (Uvu80N) to classify, by the
/// program and a part of the message (review rv48 F4). Every one a program
/// gives must be listed, and every one listed given.
const KNOWN_DIAGNOSTICS: &[(&str, &str)] = &[
    // `grid.slide(self, d, 16, none)` and `clear(fixed)`: a callee the
    // elaborator does not build yet, whose arguments are then typed with
    // no parameter to expect them (a std module's member; `clear` of a
    // layer). Diagnostics an upstream defect causes.
    ("rpg.ldh", "D-ANNOTATION-NEEDED [none]"),
    ("rpg.ldh", "D-TYPE-AS-VALUE [fixed]"),
    ("shmup.ldh", "D-TYPE-AS-VALUE [fixed]"),
    // `pal = if flash > 0 { flash_pal } else { none }`: spike s4's gap G44
    // ("the sprite's own palette"), which no part designs.
    ("shmup.ldh", "expected palette in field pal, found none"),
    // An `i16` into a `px` component, refused as shmup's `u8` below is
    // (rulings ▸ Fifty-ninth round 2), now that blocks.ldh's scene fields
    // type (leaf Gq9lnJ); today's checker accepts it. Only without shadow
    // mode: under it a judge refuses blocks.ldh, so it is not clean.
    ("blocks.ldh", "expected px in component x of (((Play.px"),
    ("blocks.ldh", "expected px in component y of (((Play.px"),
    ("blocks.ldh", "expected px in component x of (112"),
    ("blocks.ldh", "expected px in component y of (112"),
    // A `u8` into a `px` place, refused by rulings ▸ Fifty-ninth round 2;
    // today's checker accepts it.
    (
        "shmup.ldh",
        "expected px in component x of (x, -16), found u8",
    ),
    ("shmup.ldh", "expected px in argument x0 of Dart, found u8"),
    // `e is.x` on an enum, refused by rulings ▸ Sixty-fifth round 1; today's
    // checker accepts it.
    (
        "TwentyEighthRound.a_dot_touching_a_reserved_word_starts_a_member.3.ldh",
        "D-TYPE-MISMATCH [e is.x] expected a union in an is test, found E (e)",
    ),
];

/// The number of defects each of [`KNOWN`]'s programs gives that gives
/// more kinds than its listed one: a program that picks up another defect,
/// or loses one, changes it (review rv47). Defects only; diagnostics are
/// [`KNOWN_DIAGNOSTICS`]'s.
const REASON_COUNTS: &[(&str, usize)] = &[
    ("plat.ldh", 3),
    ("platformer.ldh", 4),
    ("raster.ldh", 5),
    ("shmup.ldh", 19),
    ("sokoban.ldh", 24),
    ("05-kernel-sequencer.L115.ldh", 45),
    ("blocks.ldh", 39),
    ("round3-battle.ldh", 4),
    ("round3-blocks.ldh", 49),
    ("rpg.ldh", 63),
    ("topdown.ldh", 20),
];

/// Whether a program that yields no typed AST gives only the defects the
/// lists give it (or as many as [`REASON_COUNTS`] says), and every defect
/// listed for it: each program's whole defect list is pinned (review
/// rv47).
fn only_known(path: &str, defects: &[String]) -> bool {
    let listed: Vec<&str> = KNOWN
        .iter()
        .chain(ALSO_KNOWN)
        .filter(|(n, _)| ends_at(path, n))
        .map(|(_, r)| *r)
        .collect();
    let each_given = listed.iter().all(|r| defects.iter().any(|w| w.contains(r)));
    let each_listed = match REASON_COUNTS.iter().find(|(n, _)| ends_at(path, n)) {
        Some((_, count)) => defects.len() == *count,
        None => defects.iter().all(|w| listed.iter().any(|r| w.contains(r))),
    };
    each_given && each_listed
}

/// The elaborator errors of `path` that [`KNOWN_DIAGNOSTICS`] does not
/// list, and the listed ones it does not give.
fn unlisted_diagnostics(path: &str, diags: &[String]) -> Vec<String> {
    let listed: Vec<&str> = KNOWN_DIAGNOSTICS
        .iter()
        .filter(|(n, _)| ends_at(path, n))
        .map(|(_, d)| *d)
        .collect();
    let errors: Vec<&str> = diags
        .iter()
        .filter(|d| d.starts_with("D-"))
        .map(String::as_str)
        .collect();
    unmatched(&listed, &errors)
}

/// `errors` against `listed`, one entry each (review rv49 S2): each error
/// takes the first entry not yet taken that its text contains, so a
/// program giving one listed error twice gives an unlisted one. The errors
/// no entry took, and the entries no error took.
fn unmatched(listed: &[&str], errors: &[&str]) -> Vec<String> {
    let mut taken = vec![false; listed.len()];
    let mut out = Vec::new();
    for d in errors {
        match (0..listed.len()).find(|&i| !taken[i] && d.contains(listed[i])) {
            Some(i) => taken[i] = true,
            None => out.push(format!("unlisted: {d}")),
        }
    }
    out.extend(
        listed
            .iter()
            .zip(&taken)
            .filter(|(_, t)| !**t)
            .map(|(l, _)| format!("listed, not given: {l}")),
    );
    out
}

#[test]
fn a_listed_diagnostic_given_twice_is_once_unlisted() {
    let listed = ["D-A [x]", "D-B"];
    assert_eq!(
        unmatched(&listed, &["D-A [x] one", "D-B two", "D-A [x] three"]),
        vec!["unlisted: D-A [x] three"]
    );
    assert_eq!(
        unmatched(&listed, &["D-B two"]),
        vec!["listed, not given: D-A [x]"]
    );
    assert!(unmatched(&listed, &["D-B two", "D-A [x] one"]).is_empty());
}

/// The entries of [`KNOWN_DIAGNOSTICS`] and [`REASON_COUNTS`] the run
/// never checked: a program no longer clean, or now typed (a count), or
/// gone, whose entry would otherwise stand unread (review rv49 S2).
/// `clean` and `counted` are the paths the run checked each list against;
/// `refused_by_judges` (shadow mode) are exempt, as for [`KNOWN`].
fn stale_entries(
    clean: &[String],
    counted: &[String],
    refused_by_judges: &[String],
) -> Vec<String> {
    let seen =
        |paths: &[String], n: &str| paths.iter().chain(refused_by_judges).any(|p| ends_at(p, n));
    let mut out: Vec<String> = KNOWN_DIAGNOSTICS
        .iter()
        .filter(|(n, _)| !seen(clean, n))
        .map(|(n, d)| format!("KNOWN_DIAGNOSTICS {n}: {d}"))
        .collect();
    out.extend(
        REASON_COUNTS
            .iter()
            .filter(|(n, _)| !seen(counted, n))
            .map(|(n, c)| format!("REASON_COUNTS {n}: {c}")),
    );
    out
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
    let (mut clean, mut counted) = (Vec::new(), Vec::new());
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
        clean.push(path.clone());
        let name = path.rsplit('/').next().unwrap_or(&path).to_owned();
        let stray = unlisted_diagnostics(&path, &p.diags);
        if !stray.is_empty() {
            failures.push(format!("{name}: {stray:?}"));
        }
        if p.program.is_some() {
            typed += 1;
            continue;
        }
        let defects: Vec<String> = p.defects.iter().chain(&p.earlier).cloned().collect();
        counted.push(path.clone());
        let keys = listed_keys(&path);
        if only_known(&path, &defects) {
            known_failing.extend(keys.into_iter().map(str::to_owned));
        } else {
            failures.push(format!("{name} ({} defects): {defects:?}", defects.len()));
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
    failures.extend(
        stale_entries(&clean, &counted, &refused_by_judges)
            .into_iter()
            .map(|s| format!("stale (its program was not checked against it): {s}")),
    );
    assert!(
        failures.is_empty() && fixed.is_empty(),
        "{typed} typed, {} known not to be; not typed and not known (or giving more than KNOWN, ALSO_KNOWN and KNOWN_DIAGNOSTICS list):\n{}\nknown, now typed or failing otherwise (drop from KNOWN): {fixed:?}",
        known_failing.len(),
        failures.join("\n")
    );
}
