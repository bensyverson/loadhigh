//! The runs: a bounded one in the warm suite, a long one in the pre-release
//! suite, and the campaign's own behavior on a planted failure.

use ldh_fuzz::props::Judged;
use ldh_fuzz::{Campaign, Failure, Property, SeedProgram};

/// Each defect the fuzzer found that is filed and not yet fixed: its key
/// and its leaf. A case failing with one is counted, not reported; the
/// report lists a known key no case met, to prune once its leaf is done.
/// Filed from the first long runs (2026-11-13, seeds 1 to 3); each leaf
/// holds its keys' minimized reproducers.
const KNOWN: &[(&str, &str)] = &[
    // zZ1Nse's spawn into a pool of another kind, refused by the elaborator
    // alone until the cut-over; the place's first word is `_` where the
    // program names something `a`.
    ("untyped: D-TYPE-MISMATCH expected _ in a", "kVipam"),
    ("untyped: D-TYPE-MISMATCH expected _ in _", "kVipam"),
    // Refusals only the elaborator gives, rightly; today's checker accepts
    // and the cut-over deletes it (leaf WqA48L's among them, 2026-11-13).
    ("untyped: D-TEST-ONLY in _", "XHcnsT"),
    ("untyped: D-NARROWING to uN array", "XHcnsT"),
    ("untyped: D-TYPE-MISMATCH expected bool in _", "XHcnsT"),
    ("untyped: D-TYPE-MISMATCH expected bool in N", "XHcnsT"),
    ("untyped: D-TYPE-MISMATCH expected a number in _", "XHcnsT"),
    ("untyped: D-TYPE-MISMATCH expected _ number in _", "XHcnsT"),
    ("untyped: D-LITERAL-RANGE in the", "XHcnsT"),
    ("untyped: D-LITERAL-RANGE in _", "XHcnsT"),
    (
        "untyped: D-TYPE-MISMATCH expected an unsigned integer in game",
        "XHcnsT",
    ),
    (
        "agree: only today D-LITERAL-RANGE D-MIXED-TYPES; only the elaborator D-TYPE-MISMATCH",
        "XHcnsT",
    ),
    ("untyped: D-LITERAL-RANGE in argument", "1ftNZw"),
    ("untyped: D-NARROWING to iN argument", "1ftNZw"),
    ("untyped: D-NARROWING to uN argument", "1ftNZw"),
    // An argument's narrowing where the program names something `to`, so
    // the key loses its position (std/sound.ldh's `pan(v, to: Pan)`).
    ("untyped: D-NARROWING", "1ftNZw"),
    (
        "untyped: D-TYPE-MISMATCH expected _ number in argument",
        "1ftNZw",
    ),
    (
        "untyped: D-TYPE-MISMATCH expected a number in argument",
        "1ftNZw",
    ),
    ("untyped: D-TYPE-MISMATCH expected uN in argument", "1ftNZw"),
    (
        "untyped: D-TYPE-MISMATCH expected bool in condition",
        "YpSpxz",
    ),
    (
        "untyped: D-TYPE-MISMATCH expected bool in operand",
        "YpSpxz",
    ),
    ("untyped: D-LITERAL-RANGE in _._", "Ibf7CR"),
    ("untyped: D-TYPE-MISMATCH expected fx in field", "Ibf7CR"),
    ("untyped: D-TYPE-MISMATCH expected fx in let", "Ibf7CR"),
    ("untyped: D-TYPE-MISMATCH expected fx in var", "Ibf7CR"),
    (
        "untyped: D-TYPE-MISMATCH expected px in component",
        "Ibf7CR",
    ),
    ("untyped: D-TYPE-MISMATCH expected px in field", "Ibf7CR"),
    ("untyped: D-TYPE-MISMATCH expected px in let", "Ibf7CR"),
    ("untyped: D-TYPE-MISMATCH expected uN in field", "Ibf7CR"),
    (
        "untyped: D-TYPE-MISMATCH expected an integer in an",
        "NkoiJO",
    ),
    (
        "untyped: D-TYPE-MISMATCH expected an integer in count",
        "NkoiJO",
    ),
    (
        "untyped: D-TYPE-MISMATCH expected an unsigned integer in _",
        "NkoiJO",
    ),
    (
        "untyped: D-TYPE-MISMATCH expected an unsigned integer in count",
        "NkoiJO",
    ),
    ("untyped: D-NARROWING to uN return", "lBcvbB"),
    ("untyped: D-NARROWING to iN return", "lBcvbB"),
    ("untyped: D-TYPE-MISMATCH expected uN in return", "lBcvbB"),
    ("untyped: D-MIXED-TYPES", "9sRz5N"),
    (
        "untyped: D-TYPE-MISMATCH expected _ number in operand",
        "9sRz5N",
    ),
    (
        "untyped: D-TYPE-MISMATCH expected a number in operand",
        "9sRz5N",
    ),
    ("untyped: D-TYPE-MISMATCH expected vN in operand", "9sRz5N"),
    ("untyped: D-ANNOTATION-NEEDED", "npJ5ln"),
    ("untyped: D-TYPE-AS-VALUE", "npJ5ln"),
    ("untyped: D-UNKNOWN-NAME", "npJ5ln"),
    ("agree: only the elaborator D-LITERAL-RANGE", "87r6cT"),
    ("agree: only the elaborator D-MIXED-TYPES", "87r6cT"),
    ("agree: only the elaborator D-NARROWING", "87r6cT"),
    (
        "agree: only the elaborator D-NARROWING D-TYPE-MISMATCH",
        "87r6cT",
    ),
    ("agree: only the elaborator D-TYPE-MISMATCH", "87r6cT"),
    ("agree: only today D-DIVIDE-BY-ZERO", "ksV9gO"),
    (
        "agree: only today D-MIXED-TYPES; only the elaborator D-LITERAL-RANGE",
        "ksV9gO",
    ),
    (
        "agree: only today D-MIXED-TYPES; only the elaborator D-NARROWING",
        "ksV9gO",
    ),
    (
        "agree: only today D-MIXED-TYPES; only the elaborator D-NARROWING D-TYPE-MISMATCH",
        "ksV9gO",
    ),
    (
        "agree: only today D-MIXED-TYPES; only the elaborator D-TYPE-MISMATCH",
        "ksV9gO",
    ),
    ("agree: only today D-NARROWING", "ksV9gO"),
    (
        "agree: only today D-NEGATE-UNSIGNED; only the elaborator D-LITERAL-RANGE",
        "ksV9gO",
    ),
    ("agree: only today D-TYPE-MISMATCH", "ksV9gO"),
    (
        "agree: only today D-TYPE-MISMATCH; only the elaborator D-MIXED-TYPES",
        "ksV9gO",
    ),
];

fn known() -> Vec<String> {
    KNOWN.iter().map(|(k, _)| (*k).to_owned()).collect()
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
#[ignore = "pre-release: thousands of cases over every seed, minutes"]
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
        // As each run ends, for `--nocapture`: a run takes minutes.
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
