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
    // std.topdown), which have no declarations to merge (03 ▸ How `use
    // std.m` resolves). raster.ldh left with std.bands (rulings ▸
    // Sixty-seventh round 4 (2)).
    ("blocks.ldh", "a written type ldh-ir cannot say: Playfield"),
    ("round3-blocks.ldh", "a std module's member"),
    ("topdown.ldh", "a std module's member"),
    // shmup.ldh's std.shmup members type since the module was embedded
    // (leaf 1Kvtb8); its test H6's `oam.drawn_within` left for
    // KNOWN_DIAGNOSTICS when the elaborator refused it (rulings ▸
    // Eightieth round 1).
    // std.grid, embedded (leaf 1Kvtb8), is built through (an awaited
    // `grid.slide`, `any(Pushable, …)`, `Level.map`: leaves Gq9lnJ and
    // NZfZoP, and sokoban types); rpg.ldh types since its `any` over an
    // array, its saves (rulings ▸ Sixty-seventh round 4 (3), (6)) and its
    // test statements `seed` and `power_cycle` (part 12 Revision 31) were
    // built.
    // round3-battle.ldh (`any` over an array), 05-kernel-racer.L412.ldh
    // (`sin`'s second argument, rewritten) and 05-kernel-sequencer.L115.ldh
    // (the save slot) left with rulings ▸ Sixty-seventh round 4.
    // Fonts.text_and_the_message_box_name_their_font.ldh's font that no
    // declaration names left for KNOWN_DIAGNOSTICS when the elaborator
    // refused it as an unknown name (rulings ▸ Sixty-fourth round 2).
];

/// More defects, each a program's, beside [`KNOWN`]'s (review rv47): the
/// declarations rv47 had built (tables, rasters, a scene's settings, the
/// facts, a field's type) find programs today's checker accepts that are
/// wrong (a name no declaration gives) or that the typed AST cannot say.
/// Kept apart from `KNOWN` so the two lists change apart.
const ALSO_KNOWN: &[(&str, &str)] = &[
    // 01-language.L154.ldh (a union payload of type `foes.Index` with no
    // `foes`), Parse.protocol_declaration.1.ldh and
    // Parse.protocol_field_marked_let_is_read_only.ldh (a protocol field
    // of a type no declaration gives) left when both checkers resolved
    // those types: each is D-UNKNOWN-NAME (review rv63 F10).
    // A scene's `map` naming no map, now an expression its name resolves
    // in (leaf Gq9lnJ).
    ("Parse.scene_declares_its_map.ldh", "well is not declared"),
    (
        "ThirtyFifthRound.voices_sits_beside_the_other_settings.ldh",
        "stage1 is not declared",
    ),
    // The ThirtyFirstRound programs whose `sprites cycle keep` names no
    // kind left when today's checker refused that name (D-UNKNOWN-NAME,
    // leaf y10gH7), so they are no longer clean.
    (
        "TwelfthRound.scene_settings_inside_a_scene_still_parse.ldh",
        "room is not declared",
    ),
    (
        "TwentySixthRound.raster_sits_beside_the_other_settings.ldh",
        "stage1 is not declared",
    ),
    // TwelfthRound.raster_names_its_band_and_its_target.1.ldh (a band
    // reading its own raster) left when the band was renamed and `road`
    // made a table (rulings ▸ Seventy-ninth round 1).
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
    // rpg.ldh's `D-ANNOTATION-NEEDED [none]` at `await grid.slide(self, d,
    // 16, none)` went when the awaited std task was built (leaf Gq9lnJ),
    // and shmup.ldh's `pal = … else { none }` when the root `pal` became a
    // `palette?` (rulings ▸ Sixty-seventh round 4 (4)).
    // blocks.ldh's `i16` and shmup.ldh's `u8` into `px` were listed here
    // until the corpus was given `as px` (rulings ▸ Fifty-ninth round 2:
    // an integer value never goes into `px` implicitly).
    // `e is.x` on an enum, refused by rulings ▸ Sixty-fifth round 1; today's
    // checker accepts it.
    (
        "TwentyEighthRound.a_dot_touching_a_reserved_word_starts_a_member.3.ldh",
        "D-TYPE-MISMATCH [e is.x] expected a union in an is test, found E (e)",
    ),
    // A font no declaration names, in a scene's `messages` and two `text`
    // statements: refused as an unknown name (rulings ▸ Sixty-fourth round
    // 2); today's checker accepts it.
    (
        "Fonts.text_and_the_message_box_name_their_font.ldh",
        "D-UNKNOWN-NAME [talk] talk is not declared",
    ),
    (
        "Fonts.text_and_the_message_box_name_their_font.ldh",
        "D-UNKNOWN-NAME [talk] talk is not declared",
    ),
    (
        "Fonts.text_and_the_message_box_name_their_font.ldh",
        "D-UNKNOWN-NAME [talk] talk is not declared",
    ),
    // spike s4's test H6 reads `oam.drawn_within` (gap G42) twice: refused
    // as an unknown name until a drawn-object observable is designed
    // (rulings ▸ Eightieth round 1), a known gap; today's checker types it
    // Unknown and accepts it, and the cut-over (leaf kVipam) drops that.
    (
        "shmup.ldh",
        "D-UNKNOWN-NAME [drawn_within] oam.drawn_within is not declared",
    ),
    (
        "shmup.ldh",
        "D-UNKNOWN-NAME [drawn_within] oam.drawn_within is not declared",
    ),
    // `pool foes.Foe` with no `foes`: refused as a written `foes.Index` is
    // (symbols.rs ▸ resolve_type: the head must exist); today's checker
    // types every pool parameter Unknown and accepts it.
    (
        "ThirtyFirstRound.a_pool_type_takes_a_path.ldh",
        "D-UNKNOWN-NAME [into: pool foes.Foe] foes.Foe is not declared",
    ),
];

/// The number of defects each of [`KNOWN`]'s programs gives that gives
/// more kinds than its listed one: a program that picks up another defect,
/// or loses one, changes it (review rv47). Defects only; diagnostics are
/// [`KNOWN_DIAGNOSTICS`]'s. Leaf qxjUwv lowered eight of them: a `let`,
/// destructuring `let` or `for` whose value is Unknown now leaves its
/// binders reading Unknown, so each later read of such a local is no
/// second defect (`no type for t`) beside the one its value gave (with
/// that poisoning switched off the counts were these again). shmup.ldh's
/// went from 16 to 3 when a pool's `count` was built (review rv61 S1), and
/// to 2 (its two `oam.drawn_within`) when std.shmup was embedded,
/// blocks.ldh and round3-blocks.ldh one each when a stream's `rand` was
/// (leaf hNndjM); shmup.ldh left when `oam.drawn_within` became a
/// diagnostic, and topdown.ldh went from 7 to 6 when `k as Dir` typed (leaf
/// WqA48L).
const REASON_COUNTS: &[(&str, usize)] = &[
    ("blocks.ldh", 26),
    ("round3-blocks.ldh", 24),
    ("topdown.ldh", 6),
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
