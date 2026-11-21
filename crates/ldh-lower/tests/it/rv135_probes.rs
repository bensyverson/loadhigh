//! Review rv135's lowering probes of the backend fixes 6015404f,
//! 6b057906, 310a34e8 and 0352478d: what ends.rs refuses, and which
//! corpus programs the new refusals reach.

use crate::support::repo;

// A non-optional reference held across a wait where its kind can be
// killed is refused by the checker ("s: Shot is held across wait 2, and
// Shot can be killed"), so a `for` item cannot outlive its actor.

/// Every corpus program (fixtures/parse/s4, fixtures/programs) that checks, and
/// what the lowering says of it: none may be refused by a refusal leaf
/// Xzv78R or ups71l added (question 710's references, a `recycle`
/// spawn, signed or fixed-point division, a four-byte product).
#[test]
fn rv135_no_corpus_program_meets_the_new_refusals() {
    let new = [
        "question 710",
        "a task holding a reference",
        "a spawn into a `recycle` pool",
        "`/` or `%` of a fixed-point",
        "a `*` product wider",
        "K5's generation check",
    ];
    let mut hit = Vec::new();
    for dir in ["fixtures/parse/s4", "fixtures/programs"] {
        let mut paths: Vec<_> = std::fs::read_dir(repo().join(dir))
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|x| x == "ldh"))
            .collect();
        paths.sort();
        for path in paths {
            let text = std::fs::read_to_string(&path).unwrap();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let parses = vec![ldh_syntax::check(&name, &text)];
            let checked = ldh_check::check(&parses);
            if checked.runnable().is_none() {
                continue;
            }
            let r = std::panic::catch_unwind(|| ldh_lower::lower(&checked).map(|_| ()));
            let said = match r {
                Ok(Ok(())) => "lowers".to_owned(),
                Ok(Err(e)) => e.to_string(),
                Err(_) => "PANICS".to_owned(),
            };
            eprintln!("{dir}/{name}: {said}");
            if said == "PANICS" || new.iter().any(|w| said.contains(w)) {
                hit.push(format!("{dir}/{name}: {said}"));
            }
        }
    }
    assert!(hit.is_empty(), "{hit:#?}");
}
