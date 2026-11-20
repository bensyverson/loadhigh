//! What the held rules (held.rs, sprites_cycle.rs) cost as scenes and the
//! kinds they share grow (leaf 8aDbVp, suspected by rv179s of fe87684f).
//! Every scene reaches the same chain of kinds, so the text is N scenes
//! plus M kinds and the holds, which the rules must read, are N times M:
//! the cost is linear in that. (It was N times M squared: the object
//! table's sum sorted a scene's kinds by a scan of the declarations and
//! looked each up in a list of those seen.)

use std::time::{Duration, Instant};

/// `scenes` scenes each spawning the head of a chain of `kinds` actors,
/// each of which spawns the next.
fn shared_chain(scenes: usize, kinds: usize) -> String {
    let mut s = String::from("game G { target: dmg, edition: 1 }\n");
    for i in 0..kinds {
        let next = if i + 1 < kinds {
            format!("  spawn K{}()\n", i + 1)
        } else {
            String::new()
        };
        s.push_str(&format!(
            "actor K{i} 8x8 {{\n{next}  loop {{ yield }}\n}}\n"
        ));
    }
    for j in 0..scenes {
        s.push_str(&format!("scene S{j} {{\n  spawn K0()\n  wait 99\n}}\n"));
    }
    s.push_str("start S0\n");
    s
}

fn best(src: &str) -> Duration {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let parses = [parse];
    (0..3)
        .map(|_| {
            let t = Instant::now();
            let _ = ldh_check::check(&parses);
            t.elapsed()
        })
        .min()
        .expect("three runs")
}

/// Four times the kinds is about four times the cost (7 allows for
/// noise); the quadratic version was 14.
#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_scenes_sharing_more_kinds_cost_linearly_in_the_kinds() {
    let a = best(&shared_chain(100, 100)).max(Duration::from_millis(2));
    let b = best(&shared_chain(100, 400));
    eprintln!("100 kinds {a:?} 400 kinds {b:?}");
    assert!(b.as_secs_f64() <= a.as_secs_f64() * 7.0, "{a:?} then {b:?}");
}

/// Four times the scenes and four times the kinds is about sixteen times
/// the holds (28 allows for noise); the cubic version was 50.
#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_scenes_and_shared_kinds_cost_linearly_in_the_holds() {
    let a = best(&shared_chain(100, 100)).max(Duration::from_millis(2));
    let b = best(&shared_chain(400, 400));
    eprintln!("100x100 {a:?} 400x400 {b:?}");
    assert!(
        b.as_secs_f64() <= a.as_secs_f64() * 28.0,
        "{a:?} then {b:?}"
    );
}
