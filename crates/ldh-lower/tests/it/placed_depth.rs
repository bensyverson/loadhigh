//! Procs lowered in place (question 908 (a); placed.rs) nest as deep as
//! their calls: a chain of them is lowered on a test thread's 2 MiB stack
//! up to the limit, and refused by name past it, rather than overflowing
//! (the rv28 stack probe's 500-deep chain).

use ldh_lower::LowerError;

use crate::support::lower_text;

/// `depth` procs, each calling the next in an assignment, the last going
/// to a scene.
fn chain(depth: usize) -> String {
    let mut s = String::from("game T { target: dmg, edition: 1 }\nvar v: u8 = 0\n");
    for i in 0..depth {
        let call = if i + 1 == depth {
            "goto U".to_owned()
        } else {
            format!("v = p{}()", i + 1)
        };
        s += &format!("proc p{i}() -> u8 {{\n  {call}\n  return 1\n}}\n");
    }
    s += "scene S {\n  on press a { v = p0() }\n  loop { yield }\n}\nscene U {\n  loop { yield }\n}\nstart S\n";
    s
}

#[test]
fn a_chain_of_placed_procs_to_the_limit_lowers() {
    let p = lower_text("p", &chain(24)).expect("builds");
    assert!(
        p.routines.iter().all(|r| !r.name.starts_with('p')),
        "no routine"
    );
}

#[test]
fn a_chain_past_the_limit_is_refused_by_name_not_overflowed() {
    match lower_text("p", &chain(400)) {
        Err(LowerError::Unsupported { what, .. }) => {
            assert!(what.contains("nested more than 24 deep"), "{what}");
        }
        other => panic!("{other:?}"),
    }
}
