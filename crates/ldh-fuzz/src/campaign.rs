//! A run: a fixed number of cases from a fixed seed over seed programs,
//! each failure grouped by key, checked against the seeds' own failures
//! (the known baseline), and minimized.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use crate::minimize::minimize;
use crate::mutate::{Edit, mutate};
use crate::props::{Judged, Property};
use crate::rng::Rng;

/// A program the mutator starts from.
#[derive(Clone, Debug)]
pub struct SeedProgram {
    pub name: String,
    pub source: String,
}

/// A run's settings.
#[derive(Clone, Debug)]
pub struct Campaign {
    pub seed: u64,
    pub cases: u64,
    /// The most calls of the predicate one minimization makes.
    pub minimize_budget: usize,
    /// Keys of defects already filed: seen, counted, not reported.
    pub known: Vec<String>,
}

/// One new failure: its first case, and that case minimized.
#[derive(Clone, Debug)]
pub struct Find {
    pub key: String,
    pub property: Property,
    pub detail: String,
    pub seed_name: String,
    pub case: u64,
    pub edits: Vec<Edit>,
    pub mutant: String,
    pub minimized: String,
    /// How many cases failed with this key.
    pub count: usize,
}

/// What a run found.
#[derive(Clone, Debug, Default)]
pub struct Report {
    pub cases: u64,
    pub parsed: u64,
    pub accepted: u64,
    pub typed: u64,
    pub ran: u64,
    /// Each key the seeds themselves fail with, and those seeds.
    pub baseline: BTreeMap<String, Vec<String>>,
    /// Cases whose failure was a baseline key.
    pub baseline_hits: u64,
    /// Each known key a case failed with, and how often.
    pub known_seen: BTreeMap<String, usize>,
    pub finds: Vec<Find>,
}

impl Campaign {
    /// Runs every case over `seeds`.
    pub fn run(&self, seeds: &[SeedProgram]) -> Report {
        self.run_with(seeds, crate::props::judge)
    }

    /// Runs every case over `seeds`, each judged by `judge`. Case `n`
    /// mutates the seed and makes the edits [`Rng::for_case`] of
    /// (`self.seed`, `n`) picks, so one case is reproduced alone.
    pub fn run_with(&self, seeds: &[SeedProgram], judge: impl Fn(&str) -> Judged) -> Report {
        let mut report = Report {
            cases: self.cases,
            ..Report::default()
        };
        for s in seeds {
            for f in judge(&s.source).failures {
                report
                    .baseline
                    .entry(f.key)
                    .or_default()
                    .push(s.name.clone());
            }
        }
        for v in report.baseline.values_mut() {
            v.dedup();
        }
        if seeds.is_empty() {
            return report;
        }
        let known: BTreeSet<&str> = self.known.iter().map(String::as_str).collect();
        for case in 0..self.cases {
            let mut rng = Rng::for_case(self.seed, case);
            let seed = &seeds[rng.below(seeds.len())];
            let (mutant, edits) = mutate(&seed.source, &mut rng);
            let j = judge(&mutant);
            report.parsed += u64::from(j.parsed);
            report.accepted += u64::from(j.accepted);
            report.typed += u64::from(j.typed);
            report.ran += u64::from(j.ran);
            for f in j.failures {
                if report.baseline.contains_key(&f.key) {
                    report.baseline_hits += 1;
                } else if known.contains(f.key.as_str()) {
                    *report.known_seen.entry(f.key).or_default() += 1;
                } else if let Some(found) = report.finds.iter_mut().find(|x| x.key == f.key) {
                    found.count += 1;
                } else {
                    let key = f.key.clone();
                    let fails = |s: &str| judge(s).failures.iter().any(|g| g.key == key);
                    let minimized = minimize(&mutant, self.minimize_budget, fails);
                    report.finds.push(Find {
                        key: f.key,
                        property: f.property,
                        detail: f.detail,
                        seed_name: seed.name.clone(),
                        case,
                        edits: edits.clone(),
                        mutant: mutant.clone(),
                        minimized,
                        count: 1,
                    });
                }
            }
        }
        report
    }
}

impl Report {
    /// The report as text: the counts, the baseline, the known keys seen
    /// and not seen, and each find with its minimized reproducer.
    pub fn render(&self, campaign: &Campaign) -> String {
        let mut out = String::new();
        let _ = writeln!(
            out,
            "ldh-fuzz: seed {}, {} cases: {} parsed, {} accepted, {} typed, {} ran",
            campaign.seed, self.cases, self.parsed, self.accepted, self.typed, self.ran
        );
        let _ = writeln!(
            out,
            "baseline (the seeds' own failures, {} cases met one):",
            self.baseline_hits
        );
        for (key, seeds) in &self.baseline {
            let _ = writeln!(
                out,
                "  {key}  ({} seeds: {})",
                seeds.len(),
                seeds.join(", ")
            );
        }
        for key in &campaign.known {
            match self.known_seen.get(key) {
                Some(n) => {
                    let _ = writeln!(out, "known, met {n} times: {key}");
                }
                None => {
                    let _ = writeln!(out, "known, not met (fixed?): {key}");
                }
            }
        }
        let _ = writeln!(out, "{} new failures", self.finds.len());
        for f in &self.finds {
            let _ = writeln!(
                out,
                "\n== {:?}: {}\n   {} cases; first case {} (seed {}) from {}; edits: {}",
                f.property,
                f.key,
                f.count,
                f.case,
                campaign.seed,
                f.seed_name,
                f.edits
                    .iter()
                    .map(|e| format!("{:?} {}..{} -> {:?}", e.kind, e.start, e.end, e.text))
                    .collect::<Vec<_>>()
                    .join("; ")
            );
            if !f.detail.is_empty() {
                let _ = writeln!(
                    out,
                    "   detail: {}",
                    f.detail.replace('\n', "\n           ")
                );
            }
            let _ = writeln!(out, "   minimized:\n{}", indent(&f.minimized));
        }
        out
    }
}

fn indent(s: &str) -> String {
    s.lines()
        .map(|l| format!("     | {l}"))
        .collect::<Vec<_>>()
        .join("\n")
}
