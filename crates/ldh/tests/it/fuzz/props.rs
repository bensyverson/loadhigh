use ldh_fuzz::Property;
use ldh_fuzz::props::{NOT_YET_BUILT, judge, not_yet_built, run_failure};
use ldh_interp::{DebugCheck, Limit, MISTYPED, OPTIONAL_VALUE, REFUSED, RunError, Unsupported};

fn unsupported(what: &'static str) -> Result<(), RunError> {
    Err(RunError::Unsupported(Unsupported::new(what, "x")))
}

#[test]
fn the_constructs_not_built_yet_are_named_one_by_one() {
    assert!(!not_yet_built(&Unsupported::new(OPTIONAL_VALUE, "")));
    assert!(not_yet_built(&Unsupported::new("an `await` (stage C)", "")));
    // Every scene setting runs since `sprites cycle` (question 875), so
    // the interpreter no longer stops on one.
    assert!(!not_yet_built(&Unsupported::new(
        "a scene setting (part 2)",
        ""
    )));
    assert!(!not_yet_built(&Unsupported::new(MISTYPED, "")));
    assert!(!not_yet_built(&Unsupported::new(
        "a malformed expression",
        ""
    )));
    assert!(!not_yet_built(&Unsupported::new(REFUSED, "")));
}

/// Each name is one ldh-interp stops with: a reworded stop would otherwise
/// read as a defect, or a construct built since would stay excluded.
#[test]
fn every_construct_not_built_yet_is_one_the_interpreter_names() {
    let dir = super::corpus::root().join("crates/ldh-interp/src");
    let mut source = String::new();
    for entry in std::fs::read_dir(&dir).expect("ldh-interp's src") {
        let path = entry.expect("an entry").path();
        if path.extension().is_some_and(|x| x == "rs") {
            source.push_str(&std::fs::read_to_string(&path).expect("a source file"));
        }
    }
    assert!(NOT_YET_BUILT.len() > 10);
    for what in NOT_YET_BUILT {
        let quoted = format!("{what:?}");
        assert!(
            source.contains(&quoted),
            "ldh-interp no longer stops with {quoted}"
        );
    }
}

#[test]
fn a_run_fails_only_on_a_stop_that_is_no_debug_check_limit_or_construct_not_built() {
    assert_eq!(run_failure(&Ok(())), None);
    let debug = Err(RunError::Debug {
        tick: 3,
        check: DebugCheck::DivisionByZero,
    });
    assert_eq!(run_failure(&debug), None, "a debug check is the program's");
    let limit = Err(RunError::Limit {
        tick: 1,
        limit: Limit::StepBudget,
        at: "loop".into(),
    });
    assert_eq!(run_failure(&limit), None, "a bound is documented");
    assert_eq!(run_failure(&unsupported("an `await` (stage C)")), None);
    let f = run_failure(&unsupported(MISTYPED)).expect("a checker defect");
    assert_eq!(f.property, Property::Runs);
    assert!(f.key.contains(MISTYPED), "{}", f.key);
    assert!(run_failure(&unsupported("a malformed expression")).is_some());
}

const RUNS: &str = "game G { target: dmg, edition: 1 }\nvar n: u8 = 0\nscene A {\n  every frame { n += 1 }\n  loop { yield }\n}\nstart A\n";

#[test]
fn an_accepted_program_that_runs_breaks_nothing() {
    let j = judge(RUNS);
    assert!(j.parsed && j.accepted && j.typed && j.ran, "{j:?}");
    assert_eq!(j.failures, []);
}

#[test]
fn a_refused_program_breaks_nothing() {
    let j = judge(&RUNS.replace("= 0", "= 300"));
    assert!(j.parsed && !j.accepted && !j.typed && !j.ran, "{j:?}");
    assert_eq!(j.failures, []);
}

#[test]
fn a_program_that_does_not_parse_is_not_judged() {
    let j = judge("scene {");
    assert!(!j.parsed);
    assert_eq!(j.failures, []);
}

#[test]
fn a_construct_not_built_yet_stops_the_run_and_breaks_nothing() {
    // `hud` runs since leaf JOXGM2 and `sprites cycle` since leaf jGCy30;
    // a `say` in a scene with no message box does not.
    let src = RUNS.replace(
        "  loop { yield }\n",
        "  await say(\"HI\")\n  loop { yield }\n",
    );
    let j = judge(&src);
    assert!(j.accepted && j.typed && !j.ran, "{j:?}");
    assert_eq!(j.failures, []);
}

/// A global of a type from a module ldh-std does not embed is a defect of
/// the elaborator's. It was accepted with no typed AST, which broke
/// property 1; since part 12 Revision 65 such a defect is D-CHECKER-GAP
/// (fail closed), so the program is refused and breaks nothing.
#[test]
fn an_elaborator_defect_is_refused_not_accepted_untyped() {
    let src = "game G { target: dmg, edition: 1 }\nuse std.topdown { Talkable }\nactor Npc: Talkable 16x16 {\n  hp: u8 = 1\n}\nvar rocks: Talkable? = none\nscene A {\n  loop { yield }\n}\nstart A\n";
    let j = judge(src);
    assert!(!j.accepted && !j.typed, "{j:?}");
    assert_eq!(j.failures, []);
    let files = vec![ldh_syntax::check("t.ldh", src)];
    let codes: Vec<&str> = ldh_check::check(&files)
        .diagnostics
        .iter()
        .map(|d| d.code.name())
        .collect();
    assert_eq!(codes, ["D-CHECKER-GAP"]);
}
