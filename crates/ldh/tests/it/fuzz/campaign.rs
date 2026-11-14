//! The runs: a bounded one in the warm suite, a long one in the pre-release
//! suite, and the campaign's own behavior on a planted failure.

use ldh_fuzz::props::Judged;
use ldh_fuzz::{Campaign, Failure, Property, SeedProgram};

/// Each defect the fuzzer found that is filed and not yet fixed: one row
/// per key, `leaf<TAB>key`, grouped by leaf under `#` comments. A case
/// failing with one is counted, not reported; the report lists a known key
/// no case met, to prune once its leaf is done. Each leaf holds its keys'
/// minimized reproducers. A key is one class (crates/ldh-fuzz/src/key.rs):
/// a new class of a known code is reported, not hidden.
const KNOWN: &str = include_str!("known.tsv");

/// KNOWN's rows: (leaf, key).
fn known_rows() -> Vec<(&'static str, &'static str)> {
    KNOWN
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .map(|l| l.split_once('\t').expect("a row is leaf<TAB>key"))
        .collect()
}

fn known() -> Vec<String> {
    known_rows().iter().map(|(_, k)| (*k).to_owned()).collect()
}

#[test]
fn each_known_row_names_one_leaf_and_a_key_once() {
    // Empty once every filed defect is fixed (as after the cut-over).
    let rows = known_rows();
    let mut seen = std::collections::BTreeSet::new();
    for (leaf, key) in &rows {
        assert!(
            leaf.len() == 6 && leaf.chars().all(|c| c.is_ascii_alphanumeric()),
            "not a leaf id: {leaf:?}"
        );
        assert!(!key.is_empty() && key.trim() == *key, "{key:?}");
        assert!(seen.insert(*key), "listed twice: {key}");
    }
}

/// The warm suite's seeds: the hand-written order cases, small and
/// runnable, so most mutants reach the interpreter.
const WARM_SEEDS: &[&str] = &[
    "fixtures/programs/das.ldh",
    "fixtures/programs/event.ldh",
    "fixtures/programs/r13-for.ldh",
    "fixtures/programs/r19-hit.ldh",
    "fixtures/programs/r19-vec.ldh",
    "fixtures/programs/r19-susp.ldh",
];

#[test]
fn a_bounded_run_finds_nothing_new() {
    let campaign = Campaign {
        seed: 0x3c11f,
        cases: 64,
        minimize_budget: 400,
        known: known(),
    };
    let report = campaign.run(&super::corpus::named(WARM_SEEDS));
    let text = report.render(&campaign);
    assert!(report.finds.is_empty(), "{text}");
    assert!(report.parsed * 2 >= report.cases, "{text}");
    assert!(report.accepted > 0 && report.ran > 0, "{text}");
}

#[test]
#[ignore = "pre-release: 4500 cases over every seed, about 35 s"]
fn prerelease_a_long_run_finds_nothing_new() {
    let seeds = super::corpus::seeds();
    let mut text = String::new();
    let mut finds = 0;
    for seed in [1, 2, 3] {
        let campaign = Campaign {
            seed,
            cases: 1500,
            minimize_budget: 2000,
            known: known(),
        };
        let report = campaign.run(&seeds);
        finds += report.finds.len();
        let rendered = report.render(&campaign);
        // As each run ends, for `--nocapture`.
        println!("{rendered}");
        text.push_str(&rendered);
    }
    assert_eq!(finds, 0, "{text}");
}

fn planted_seeds() -> Vec<SeedProgram> {
    let a = "var a: u8 = 1\nvar b: u8 = 2\nfn f() -> u8 {\n  return a + b\n}\nfn g() -> u8 {\n  return a - b\n}\n";
    let b = "var seeded: u8 = 1\nfn h() -> u8 {\n  return seeded * 2\n}\n";
    vec![
        SeedProgram {
            name: "a".into(),
            source: a.into(),
        },
        SeedProgram {
            name: "b".into(),
            source: b.into(),
        },
    ]
}

/// A judge that fails on `*%` anywhere ("planted"), and on the name
/// `seeded` ("seeded"), which seed b already holds.
fn planted_judge(source: &str) -> Judged {
    let mut failures = Vec::new();
    let fail = |key: &str| Failure {
        property: Property::Agree,
        key: key.to_owned(),
        detail: String::new(),
    };
    if source.contains("*%") {
        failures.push(fail("planted"));
    }
    if source.contains("seeded") {
        failures.push(fail("seeded"));
    }
    Judged {
        parsed: true,
        accepted: true,
        failures,
        ..Judged::default()
    }
}

fn planted_campaign(known: Vec<String>) -> Campaign {
    Campaign {
        seed: 9,
        cases: 300,
        minimize_budget: 500,
        known,
    }
}

#[test]
fn a_planted_failure_is_found_once_and_minimized() {
    let report = planted_campaign(Vec::new()).run_with(&planted_seeds(), planted_judge);
    let keys: Vec<&str> = report.finds.iter().map(|f| f.key.as_str()).collect();
    assert_eq!(keys, ["planted"]);
    let find = &report.finds[0];
    assert_eq!(find.minimized.trim(), "*%");
    assert!(find.count >= 1 && find.mutant.contains("*%"));
    assert_eq!(report.baseline.get("seeded"), Some(&vec!["b".to_owned()]));
    assert!(report.baseline_hits > 0);
}

#[test]
fn a_known_key_is_counted_not_reported() {
    let report = planted_campaign(vec!["planted".into()]).run_with(&planted_seeds(), planted_judge);
    assert!(report.finds.is_empty());
    assert!(report.known_seen.get("planted").is_some_and(|n| *n > 0));
}

#[test]
fn one_seed_gives_one_report() {
    let c = Campaign {
        cases: 40,
        ..planted_campaign(Vec::new())
    };
    let a = c.run_with(&planted_seeds(), planted_judge).render(&c);
    let b = c.run_with(&planted_seeds(), planted_judge).render(&c);
    assert_eq!(a, b);
    assert!(a.contains("seed 9") && a.contains("40 cases"), "{a}");
}
