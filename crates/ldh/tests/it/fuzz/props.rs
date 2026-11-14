use ldh_diag::Code;
use ldh_fuzz::Property;
use ldh_fuzz::props::{NOT_YET_BUILT, agree_failure, judge, not_yet_built, run_failure};
use ldh_interp::{DebugCheck, Limit, MISTYPED, OPTIONAL_CHAIN, REFUSED, RunError, Unsupported};

fn unsupported(what: &'static str) -> Result<(), RunError> {
    Err(RunError::Unsupported(Unsupported::new(what, "x")))
}

#[test]
fn the_constructs_not_built_yet_are_named_one_by_one() {
    assert!(not_yet_built(&Unsupported::new(OPTIONAL_CHAIN, "")));
    assert!(not_yet_built(&Unsupported::new("an `await` (stage C)", "")));
    assert!(not_yet_built(&Unsupported::new("a hitbox (part 2)", "")));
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
            source.contains(&quoted) || *what == OPTIONAL_CHAIN,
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
    assert_eq!(run_failure(&unsupported(OPTIONAL_CHAIN)), None);
    let f = run_failure(&unsupported(MISTYPED)).expect("a checker defect");
    assert_eq!(f.property, Property::Runs);
    assert!(f.key.contains(MISTYPED), "{}", f.key);
    assert!(run_failure(&unsupported("a malformed expression")).is_some());
}

#[test]
fn the_checkers_agree_on_the_codes_shadow_mode_compares() {
    use Code::*;
    assert_eq!(agree_failure(&[TypeMismatch], &[TypeMismatch]), None);
    assert_eq!(
        agree_failure(&[TypeMismatch, TypeMismatch], &[TypeMismatch]),
        None
    );
    assert_eq!(agree_failure(&[UnknownName], &[]), None, "no judge's code");
    let f = agree_failure(&[TypeMismatch], &[]).expect("a difference");
    assert_eq!(f.property, Property::Agree);
    assert_eq!(f.key, "agree: only today D-TYPE-MISMATCH");
    let f = agree_failure(&[Narrowing], &[LiteralRange, MixedTypes]).expect("a difference");
    assert_eq!(
        f.key,
        "agree: only today D-NARROWING; only the elaborator D-LITERAL-RANGE D-MIXED-TYPES"
    );
}

const RUNS: &str = "game G { target: dmg, edition: 1 }\nvar n: u8 = 0\nscene A {\n  every frame { n += 1 }\n  loop { yield }\n}\nstart A\n";

#[test]
fn an_accepted_program_that_runs_breaks_nothing() {
    let j = judge(RUNS);
    assert!(j.parsed && j.accepted && j.typed && j.ran, "{j:?}");
    assert_eq!(j.failures, []);
}

#[test]
fn a_refused_program_both_checkers_refuse_breaks_nothing() {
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
    let src = RUNS.replace("var n", "actor K 8x8 hitbox 4x4 {}\nvar n");
    let j = judge(&src);
    assert!(j.accepted && j.typed && !j.ran, "{j:?}");
    assert_eq!(j.failures, []);
}

/// A program today's checker accepts that has no typed AST:
/// `pool.first`, which no part defines (scripts/untyped_survey.py's
/// `today` class).
#[test]
fn an_accepted_program_with_no_typed_ast_breaks_property_1() {
    // `pool.first` was the example until rulings ▸ Seventy-ninth round 2
    // defined it; an `i8` in a `v2`'s component is still one (leaf Ibf7CR).
    let src = "game G { target: dmg, edition: 1 }\nactor Rock 8x8 {}\nscene A {\n  spawn Rock(pos: ((72 as i8), 112))\n  loop { yield }\n}\nstart A\n";
    let j = judge(src);
    assert!(j.accepted && !j.typed, "{j:?}");
    let f = &j.failures[0];
    assert_eq!(f.property, Property::Runs);
    assert!(f.key.starts_with("untyped: "), "{}", f.key);
    assert!(
        !f.key.contains("Rock"),
        "the key leaves the program's names out: {}",
        f.key
    );
}

/// One defect met at many sites has one key: the code, the type expected
/// and the kind of position, not the site's own words. The minimized find
/// of the first long run: an `i8` in a `v2`'s component.
#[test]
fn an_untyped_program_is_keyed_by_its_reasons_class() {
    let src = "game G { target: dmg, edition: 1 }\nactor Hero 16x16 {}\nscene Play {\n  spawn Hero(pos: ((72 as i8), 112))\n  loop { yield }\n}\nstart Play\n";
    let j = judge(src);
    assert!(j.accepted && !j.typed, "{j:?}");
    assert_eq!(
        j.failures[0].key,
        "untyped: D-TYPE-MISMATCH expected px in component"
    );
}
