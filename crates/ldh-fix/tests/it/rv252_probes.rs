//! Review rv252's probes of ad4eba78 (D-TEST-WAITS, and D-TASK-NEVER-WAITS
//! withheld at a record's default a start reaches).

use ldh_diag::Code;

use crate::support::{file, fix_one, fixed_clean, fixes_of};

const GAME: &str = "game P { target: dmg, edition: 1 }\nvar n: u8 = 0\n\
                    scene S {\n  loop { yield }\n}\nstart S\n";

/// F1: a wait form written without `await` in a test is D-WAIT-WITHOUT-AWAIT,
/// whose fix inserts `await`; since D-TEST-WAITS, `ldh fix` then skips it
/// ("would introduce D-TEST-WAITS"). A fix offered must apply and check
/// clean, so in a test it should be withheld (the remedy naming the move).
#[test]
#[ignore = "red probe: rv252 F1, D-WAIT-WITHOUT-AWAIT's fix in a test introduces D-TEST-WAITS"]
fn a_wait_form_without_await_in_a_test_offers_no_fix() {
    for body in [
        "  say \"HI\"\n",
        "  fade out 4\n",
        "  let c = menu [\"A\", \"B\"]\n",
    ] {
        let src = format!("{GAME}test T \"x\" in S {{\n{body}}}\n");
        assert_eq!(
            fixes_of(Code::WaitWithoutAwait, &src),
            0,
            "{src}\n{:?}",
            fix_one(&src, &ldh_fix::FixOptions::default()).skipped
        );
    }
}

const HEAD: &str = "game P { target: dmg, edition: 1 }\ntask t() -> u8 {\n  return 3\n}\n\
                    record R {\n  a: u8 = t()\n}\n";

const SCENE: &str = "scene S {\n  wait 1\n}\nstart S\n";

fn task_never_waits_fixes(files: &[(&str, &str)]) -> (usize, Vec<String>) {
    let sources: Vec<_> = files.iter().map(|(n, t)| file(n, t)).collect();
    let checked = ldh_check::check_sources(&sources, &ldh_check::CheckOptions::default())
        .expect("the target settles");
    let d: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.code == Code::TaskNeverWaits)
        .collect();
    assert_eq!(d.len(), 1, "{:#?}", checked.diagnostics);
    let r = ldh_fix::fix(&sources, &ldh_fix::FixOptions::default()).expect("settles");
    (
        d[0].fixes.len(),
        r.skipped.iter().map(|s| format!("{s:?}")).collect(),
    )
}

/// Green guards (passed on their first run): the start-reach set holds a
/// record default reached through another record's default, through a
/// union payload's default, through a parameter's default a `var`'s start
/// leaves out, and across files; and a start that gives the field keeps the
/// conversion, which applies clean.
#[test]
fn the_start_reach_holds_nested_payload_parameter_and_cross_file_defaults() {
    for rest in [
        format!("{HEAD}record Q {{\n  r: R = R()\n}}\nvar g: Q\n{SCENE}"),
        format!("{HEAD}union U {{\n  A(r: R = R()),\n  B\n}}\nvar g: U = .A()\n{SCENE}"),
        format!("{HEAD}fn mk(r: R = R()) -> u8 {{\n  return r.a\n}}\nvar g: u8 = mk()\n{SCENE}"),
        format!("{HEAD}fn mk() -> R {{\n  return R()\n}}\nvar g: R = mk()\n{SCENE}"),
    ] {
        let (fixes, skipped) = task_never_waits_fixes(&[("a.ldh", &rest)]);
        assert_eq!((fixes, skipped.len()), (0, 0), "{rest}\n{skipped:?}");
    }
    let (fixes, skipped) =
        task_never_waits_fixes(&[("a.ldh", HEAD), ("b.ldh", &format!("var g: R\n{SCENE}"))]);
    assert_eq!((fixes, skipped.len()), (0, 0), "{skipped:?}");

    fixed_clean(
        Code::TaskNeverWaits,
        &format!("{HEAD}record Q {{\n  r: R = R()\n}}\nvar g: Q = Q(r: R(a: 1))\n{SCENE}"),
    );
    fixed_clean(
        Code::TaskNeverWaits,
        &format!("{HEAD}var g: R = R(a: 1)\nscene S {{\n  let r = R()\n  wait 1\n}}\nstart S\n"),
    );
}
