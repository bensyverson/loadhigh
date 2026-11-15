use ldh::*;
use ldh_help::ExitCode;
use std::ffi::OsString;

fn r(args: &[&str]) -> Output {
    let args: Vec<OsString> = args.iter().map(OsString::from).collect();
    run(&args)
}

#[test]
fn the_primer_and_help_go_to_stdout_with_exit_0() {
    let o = r(&[]);
    assert_eq!(o.stdout, ldh_help::primer());
    assert_eq!((o.stderr.as_str(), o.exit), ("", ExitCode::Success));
    let o = r(&["help", "check"]);
    assert_eq!(o.stdout, ldh_help::help(&["check"]).unwrap().text());
}

#[test]
fn a_help_error_goes_to_stderr_and_with_json_to_stdout_as_well() {
    let o = r(&["help", "trap"]);
    assert_eq!((o.stdout.as_str(), o.exit), ("", ExitCode::Usage));
    assert!(
        o.stderr
            .starts_with("ldh: bad_request: no help topic `trap`\n"),
        "{}",
        o.stderr
    );
    let o = r(&["help", "trap", "--json"]);
    assert_eq!(o.exit, ExitCode::Usage);
    assert!(o.stderr.starts_with("ldh: bad_request: "), "{}", o.stderr);
    assert!(
        o.stdout
            .starts_with("{\"ok\":false,\"error\":{\"code\":\"bad_request\""),
        "{}",
        o.stdout
    );
}

#[test]
fn usage_and_not_built_errors_go_to_stderr_with_exit_2_and_a_remedy() {
    for args in [&["frob"][..], &["measure"][..], &["check", "a", "b"][..]] {
        let o = r(args);
        assert_eq!(
            (o.stdout.as_str(), o.exit),
            ("", ExitCode::Usage),
            "{args:?}"
        );
        assert!(o.stderr.contains("\nremedy: "), "{}", o.stderr);
    }
}

#[test]
fn a_missing_check_path_is_exit_4_on_stderr() {
    let o = r(&["check", "/nonexistent/ldh/path"]);
    assert_eq!((o.stdout.as_str(), o.exit), ("", ExitCode::Unreadable));
    assert!(
        o.stderr
            .starts_with("ldh: source_unreadable: no file or directory"),
        "{}",
        o.stderr
    );
}
