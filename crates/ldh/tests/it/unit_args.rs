use ldh::args::*;
use ldh_help::Verb;
use ldh_target::Target;
use std::ffi::OsString;

fn p(args: &[&str]) -> Result<Command, UsageError> {
    let args: Vec<OsString> = args.iter().map(OsString::from).collect();
    parse(&args)
}

fn help(words: &[&str], json: bool) -> Command {
    Command::Help {
        words: words.iter().map(|w| w.to_string()).collect(),
        json,
    }
}

fn check(f: impl FnOnce(&mut CheckArgs)) -> Result<Command, UsageError> {
    let mut a = CheckArgs::default();
    f(&mut a);
    Ok(Command::Check(a))
}

#[test]
fn bare_and_help_flags_give_the_primer() {
    assert_eq!(p(&[]), Ok(Command::Primer));
    assert_eq!(p(&["--help"]), Ok(Command::Primer));
    assert_eq!(p(&["-h"]), Ok(Command::Primer));
}

#[test]
fn help_takes_words_and_json_anywhere() {
    assert_eq!(p(&["help"]), Ok(help(&[], false)));
    assert_eq!(
        p(&["help", "recipes", "jump"]),
        Ok(help(&["recipes", "jump"], false))
    );
    assert_eq!(p(&["help", "--json", "codes"]), Ok(help(&["codes"], true)));
    assert_eq!(p(&["help", "codes", "--json"]), Ok(help(&["codes"], true)));
    assert_eq!(p(&["HELP", "codes"]), Ok(help(&["codes"], false)));
}

#[test]
fn recipes_and_schema_alias_their_help_forms_and_version_is_a_verb() {
    assert_eq!(p(&["recipes"]), Ok(help(&["recipes"], false)));
    assert_eq!(
        p(&["recipes", "jump", "--json"]),
        Ok(help(&["recipes", "jump"], true))
    );
    assert_eq!(p(&["schema", "ir"]), Ok(help(&["schema", "ir"], false)));
    assert_eq!(p(&["--version"]), Ok(Command::Version { json: false }));
    assert_eq!(
        p(&["version", "--json"]),
        Ok(Command::Version { json: true })
    );
}

#[test]
fn verb_help_is_help_on_the_verb() {
    assert_eq!(p(&["check", "--help"]), Ok(help(&["check"], false)));
    assert_eq!(p(&["check", "x.ldh", "-h"]), Ok(help(&["check"], false)));
    assert_eq!(p(&["help", "--help"]), Ok(help(&["help"], false)));
    assert_eq!(
        p(&["check", "--json", "--help"]),
        Ok(help(&["check"], true))
    );
}

#[test]
fn check_takes_one_path_and_its_flags() {
    assert_eq!(p(&["check"]), check(|_| {}));
    assert_eq!(
        p(&["check", "--deny-warnings", "pong", "--json", "--color"]),
        check(|a| {
            a.path = Some("pong".into());
            a.deny_warnings = true;
            a.json = true;
            a.color = true;
        })
    );
    assert_eq!(
        p(&["check", "--target", "dmg"]),
        check(|a| a.target = Some(Target::Dmg))
    );
}

#[test]
fn after_a_double_dash_every_argument_is_the_path() {
    assert_eq!(
        p(&["check", "--", "-x.ldh"]),
        check(|a| a.path = Some("-x.ldh".into()))
    );
    assert_eq!(
        p(&["check", "--", "--help"]),
        check(|a| a.path = Some("--help".into()))
    );
    assert_eq!(p(&["help", "--", "--json"]), Ok(help(&["--json"], false)));
}

#[test]
fn check_refuses_a_second_path_an_unknown_flag_a_bad_target_and_a_missing_value() {
    assert_eq!(
        p(&["check", "a", "b"]),
        Err(UsageError::ExtraArgument {
            verb: Verb::Check,
            arg: "b".into()
        })
    );
    assert_eq!(
        p(&["check", "--nope"]),
        Err(UsageError::UnknownFlag {
            verb: Verb::Check,
            flag: "--nope".into()
        })
    );
    assert_eq!(
        p(&["check", "--target", "nes"]),
        Err(UsageError::UnknownTarget {
            given: "nes".into()
        })
    );
    assert_eq!(
        p(&["check", "--target"]),
        Err(UsageError::MissingValue {
            verb: Verb::Check,
            flag: "--target".into()
        })
    );
    assert_eq!(
        p(&["help", "--nope"]),
        Err(UsageError::UnknownFlag {
            verb: Verb::Help,
            flag: "--nope".into()
        })
    );
}

#[test]
fn an_unbuilt_verb_is_not_built_whatever_follows() {
    assert_eq!(
        p(&["oracle", "g.ldh", "--logic-ticks", "9"]),
        Ok(Command::NotBuilt(Verb::Oracle))
    );
    assert_eq!(p(&["new", "--help"]), Ok(Command::NotBuilt(Verb::New)));
}

#[test]
fn an_unknown_verb_or_leading_flag_is_a_usage_error() {
    assert_eq!(
        p(&["frob"]),
        Err(UsageError::UnknownVerb {
            word: "frob".into()
        })
    );
    assert_eq!(
        p(&["--json"]),
        Err(UsageError::UnknownVerb {
            word: "--json".into()
        })
    );
}

#[cfg(unix)]
#[test]
fn an_argument_that_is_not_utf8_is_a_usage_error() {
    use std::os::unix::ffi::OsStrExt;
    let bad = std::ffi::OsStr::from_bytes(b"\xff.ldh").to_owned();
    assert_eq!(
        parse(&[OsString::from("check"), bad]),
        Err(UsageError::NotUtf8 {
            arg: "\"\\xFF.ldh\"".into()
        })
    );
}

#[test]
fn json_is_wanted_anywhere_before_a_double_dash() {
    let w = |args: &[&str]| wants_json(&args.iter().map(OsString::from).collect::<Vec<_>>());
    assert!(w(&["check", "x", "--json"]));
    assert!(w(&["frob", "--json"]));
    assert!(!w(&["check", "--", "--json"]));
}
