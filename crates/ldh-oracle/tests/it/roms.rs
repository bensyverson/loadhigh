//! Criterion 1UH: the interpreter's trace and the spike ROM's agree at
//! every tick boundary through gbcli, for one order case and one Pong
//! case, and a deliberately mutated program diverges with its first tick
//! and field named. Each test builds its ROM from the spike's source as
//! setup, and is skipped, saying why, where gbcli or RGBDS is absent.
//! The DAS case takes about 0.4 s and stays in the warm suite; Pong's is
//! the pre-release suite's (`scripts/pre-release.sh`).

use ldh_ir::TraceRecord;
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};
use ldh_oracle::{FieldValue, Scope, compare};

use crate::support::{Case, build_rom, case, gbcli, interpret, mutate, program_source, workdir};

/// The ROM's trace of `c` and what its layout lets a comparison see, or
/// None when the test must skip. `test` names the calling test, whose
/// workdir, session store and session are its own, so tests run in
/// parallel.
pub fn rom_trace(test: &str, c: &Case) -> Option<(Vec<TraceRecord>, Scope)> {
    let Some(bin) = gbcli() else {
        eprintln!(
            "skipped {}: no gbcli (set LDH_GBCLI, or run `cargo build` in a gbcli checkout beside this one)",
            c.name
        );
        return None;
    };
    let work = workdir(test, &c.name);
    let rom = build_rom(&bin, &work, c)?;
    let sym = std::fs::read_to_string(rom.with_extension("sym")).expect("the ROM's .sym");
    let plan = Plan::new(&c.layout, &Symbols::parse(&sym)).expect("the case's layout");
    let mut serve = Serve::start(&bin, &work, Some((&format!("{test}-{}", c.name), &rom)))
        .expect("gbcli serve");
    let records = run_rom(&mut serve, &plan, &c.input)
        .unwrap_or_else(|e| panic!("{}: {e}\nremedy: {}", c.name, e.remedy()));
    assert_eq!(records.len(), c.input.ticks as usize);
    Some((records, plan.scope()))
}

/// Asserts the interpreter on the case's own program agrees with the ROM
/// at every boundary, then that the program with `mutation` applied
/// diverges first at `want`: tick, path, interpreter's value, ROM's.
fn agrees_then_mutant_diverges(name: &str, mutation: (&str, &str), want: (u32, &str, i64, i64)) {
    let c = case(name);
    let Some((rom, scope)) = rom_trace("mutant", &c) else {
        return;
    };
    let source = program_source(&c);
    let same = compare(&interpret(&c, &source), &rom, &scope, "rom");
    assert!(same.agrees(), "{name}:\n{same}");
    assert!(same.fields > 0);
    let mutant = interpret(&c, &mutate(&source, mutation.0, mutation.1));
    let differ = compare(&mutant, &rom, &scope, "rom");
    let first = differ
        .first()
        .unwrap_or_else(|| panic!("{name}: the mutant agrees:\n{differ}"));
    let (tick, path, ours, theirs) = want;
    assert_eq!(
        (
            first.tick,
            first.path.as_str(),
            first.interpreter.clone(),
            first.other.clone()
        ),
        (
            tick,
            path,
            Some(FieldValue::Int(ours)),
            Some(FieldValue::Int(theirs))
        ),
        "{name}:\n{differ}"
    );
    let report = differ.to_string();
    let line = format!("first divergence: tick {tick}, {path}: interpreter {ours}, rom {theirs}");
    assert!(report.contains(&line), "{report}");
}

/// The DAS order case: a held Right repeats after 16 ticks. Pressed at
/// tick 5, the first repeat is tick 21's, record 22; waiting 15 moves it
/// to record 21, where `seen` and `x` both differ (by name, `seen` first).
#[test]
fn das_agrees_with_its_rom_and_a_shorter_wait_diverges_at_tick_21() {
    agrees_then_mutant_diverges(
        "das",
        ("wait 16", "wait 15"),
        (21, "scene_fields.seen", 2, 1),
    );
}

/// Beyond the criterion: every frozen case but the platformer's agrees
/// with its spike ROM (the platformer's are plat_roms.rs's, since S7's
/// ROM keeps an animation counter the ruling replaced).
#[test]
#[ignore = "pre-release: 24 ROM builds and about 4,000 gbcli requests"]
fn prerelease_every_pong_and_order_case_agrees_with_its_rom() {
    let dir = crate::support::repo().join("fixtures/traces");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| !n.starts_with("plat-") && dir.join(n).join("trace.jsonl").exists())
        .collect();
    names.sort();
    assert_eq!(names.len(), 24, "{names:?}");
    let mut disagree = Vec::new();
    for name in &names {
        let c = case(name);
        let Some((rom, scope)) = rom_trace("every", &c) else {
            return;
        };
        let v = compare(&interpret(&c, &program_source(&c)), &rom, &scope, "rom");
        if !v.agrees() {
            disagree.push(format!("{name}:\n{v}"));
        }
    }
    assert!(disagree.is_empty(), "{}", disagree.join("\n"));
}

/// Pong under pong-score (its pokes included). The frozen trace's ball
/// first moves at record 92; serving after 59 ticks moves it to record 91.
#[test]
#[ignore = "pre-release: 600 gbcli requests and two 600-tick interpreter runs, about 1.8 s alone"]
fn prerelease_pong_score_agrees_with_its_rom_and_an_early_serve_diverges_at_tick_91() {
    agrees_then_mutant_diverges(
        "pong-score",
        ("wait 60", "wait 59"),
        (91, "actors.Ball[0].moving", 1, 0),
    );
}
