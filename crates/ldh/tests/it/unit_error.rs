use ldh::args::UsageError;
use ldh::error::*;
use ldh::sources::LoadError;
use ldh_check::{ListError, TargetError};
use ldh_help::ExitCode;
use ldh_help::Verb;

#[test]
fn every_usage_and_load_error_has_a_code_a_message_and_a_remedy() {
    let errors: Vec<CliError> = vec![
        UsageError::UnknownVerb {
            word: "frob".into(),
        }
        .into(),
        UsageError::UnknownFlag {
            verb: Verb::Check,
            flag: "--x".into(),
        }
        .into(),
        UsageError::ExtraArgument {
            verb: Verb::Check,
            arg: "b".into(),
        }
        .into(),
        UsageError::MissingValue {
            verb: Verb::Check,
            flag: "--target".into(),
        }
        .into(),
        UsageError::NotUtf8 {
            arg: "\"\\xFF\"".into(),
        }
        .into(),
        UsageError::UnknownTarget {
            given: "nes".into(),
        }
        .into(),
        LoadError::Missing { path: "p".into() }.into(),
        LoadError::NotLdh { path: "p".into() }.into(),
        LoadError::NotUtf8 { path: "p".into() }.into(),
        LoadError::Unreadable {
            path: "p".into(),
            why: "denied".into(),
        }
        .into(),
        LoadError::List(ListError::NoSources { dir: "p".into() }).into(),
        LoadError::List(ListError::LinkLoop {
            link: "p/l".into(),
            target: "p".into(),
        })
        .into(),
        TargetError::NotDeclared {
            given: ldh_target::Target::Dmg,
            declared: ldh_target::Target::Dmg,
        }
        .into(),
        CliError::not_built(Verb::Run),
    ];
    for e in errors {
        let text = e.text();
        assert!(
            text.starts_with(&format!("ldh: {}: ", e.code.name())),
            "{text}"
        );
        assert_eq!(text.lines().count(), 2, "{text}");
        assert!(text.contains("\nremedy: "), "{text}");
        assert!(!e.remedy.is_empty() && !e.message.is_empty(), "{text}");
        assert_eq!(e.exit, e.exit_code().code());
    }
}

#[test]
fn usage_errors_exit_2_and_load_errors_4_but_a_file_that_is_not_ldh_is_usage() {
    let e: CliError = UsageError::UnknownVerb { word: "x".into() }.into();
    assert_eq!(e.exit_code(), ExitCode::Usage);
    let e: CliError = LoadError::Missing { path: "x".into() }.into();
    assert_eq!(e.exit_code(), ExitCode::Unreadable);
    let e: CliError = LoadError::NotLdh { path: "x".into() }.into();
    assert_eq!(e.exit_code(), ExitCode::Usage);
}
