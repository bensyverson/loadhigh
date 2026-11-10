//! Checking a game's sources as one program for one target: parse every
//! file, run the checker only when all of them parse, promote warnings when
//! asked, and settle the target from the manifest and `--target` (07 ▸
//! Verbs). The pure half of `ldh check`, so a web editor or an LSP checks a
//! game as the CLI does; which files make the game is [`crate::source_files`].

use ldh_diag::{Diagnostic, Severity};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::ItemKind;
use ldh_target::Target;

/// The target a game with no `target:` in its manifest is checked for:
/// edition 1 builds exactly one.
pub const DEFAULT_TARGET: Target = Target::Dmg;

/// One source file: its name in diagnostics, and its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFile {
    pub name: String,
    pub text: String,
}

/// How to check: the target asked for, if any, and whether warnings count
/// as errors.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CheckOptions {
    pub target: Option<Target>,
    pub deny_warnings: bool,
}

/// What checking a game's sources found.
#[derive(Debug, Clone)]
pub struct SourcesReport {
    /// The target the game was checked for.
    pub target: Target,
    /// In file order, then source order; a denied warning is an error here.
    pub diagnostics: Vec<Diagnostic>,
}

impl SourcesReport {
    /// Whether any diagnostic is an error: the check's answer is no.
    pub fn has_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error)
    }
}

/// Why the target could not be settled (07 ▸ Verbs ▸ `--target T`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TargetError {
    /// `--target` names a target the manifest does not declare.
    NotDeclared { given: Target, declared: Target },
    /// The manifest's `target:` is no target this toolchain builds.
    UnknownInManifest { file: String, written: String },
}

/// Checks `sources` as one game. A file with syntax errors reports those;
/// the checker runs only when every file parses, so a broken parse never
/// cascades into type errors. The target is the manifest's `target:`
/// (else [`DEFAULT_TARGET`]); a `--target` must agree with it.
pub fn check_sources(
    sources: &[SourceFile],
    options: &CheckOptions,
) -> Result<SourcesReport, TargetError> {
    let parses: Vec<ldh_syntax::Parse> = sources
        .iter()
        .map(|s| ldh_syntax::check(&s.name, &s.text))
        .collect();
    let target = resolve_target(&parses, options.target)?;
    let syntax: Vec<Diagnostic> = parses.iter().flat_map(|p| p.errors().to_vec()).collect();
    let mut diagnostics = if syntax.is_empty() {
        crate::check(&parses).diagnostics
    } else {
        syntax
    };
    if options.deny_warnings {
        for d in &mut diagnostics {
            if d.severity == Severity::Warning {
                d.severity = Severity::Error;
            }
        }
    }
    Ok(SourcesReport {
        target,
        diagnostics,
    })
}

fn resolve_target(
    parses: &[ldh_syntax::Parse],
    given: Option<Target>,
) -> Result<Target, TargetError> {
    let declared = match parses
        .iter()
        .find_map(|p| manifest_target(p).map(|t| (p, t)))
    {
        None => None,
        Some((parse, written)) => {
            Some(
                written
                    .parse::<Target>()
                    .map_err(|_| TargetError::UnknownInManifest {
                        file: parse.file_name().to_owned(),
                        written: written.to_owned(),
                    })?,
            )
        }
    };
    match (given, declared) {
        (Some(given), Some(declared)) if given != declared => {
            Err(TargetError::NotDeclared { given, declared })
        }
        (given, declared) => Ok(declared.or(given).unwrap_or(DEFAULT_TARGET)),
    }
}

/// The text of the `target:` field of the file's `game` manifest, if any.
fn manifest_target(parse: &ldh_syntax::Parse) -> Option<&str> {
    let source = parse.source();
    let game = parse.file().items().find(|i| i.kind == ItemKind::Game)?;
    game.syntax()
        .nodes()
        .filter(|n| n.kind == NodeKind::FieldInit)
        .find(|n| {
            n.significant_tokens()
                .next()
                .is_some_and(|t| t.text(source) == "target")
        })
        .and_then(|n| n.nodes().next())
        .map(|value| value.text(source).trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLEAN: &str = "game Demo { target: dmg, edition: 1 }\nvar count: u8 = 0\nscene Play {\n  wait press a\n  count = count + 1\n  goto Play\n}\nstart Play\n";
    const WARNING: &str = "game Demo { target: dmg, edition: 1 }\nvar count: u8 = 0\nscene Play {\n  wait press a\n  goto Play\n  count = 1\n}\nstart Play\n";
    const TYPE_ERROR: &str = "var hp: u8 = 30\nproc strike(dmg: u8) {\n  hp = hp - dmg\n}\n";

    fn src(name: &str, text: &str) -> SourceFile {
        SourceFile {
            name: name.into(),
            text: text.into(),
        }
    }

    fn codes(r: &SourcesReport) -> Vec<(&str, Severity)> {
        r.diagnostics
            .iter()
            .map(|d| (d.code.name(), d.severity))
            .collect()
    }

    fn check(sources: &[SourceFile], options: CheckOptions) -> SourcesReport {
        check_sources(sources, &options).unwrap()
    }

    #[test]
    fn a_clean_game_has_no_diagnostics_and_an_error_is_an_error() {
        let r = check(&[src("g.ldh", CLEAN)], CheckOptions::default());
        assert!(
            r.diagnostics.is_empty() && !r.has_errors(),
            "{:?}",
            codes(&r)
        );
        let r = check(&[src("g.ldh", TYPE_ERROR)], CheckOptions::default());
        assert_eq!(codes(&r), [("D-NARROWING", Severity::Error)]);
        assert!(r.has_errors());
    }

    #[test]
    fn a_warning_is_no_error_unless_denied() {
        let r = check(&[src("g.ldh", WARNING)], CheckOptions::default());
        assert_eq!(codes(&r), [("W-UNREACHABLE", Severity::Warning)]);
        assert!(!r.has_errors());
        let denied = CheckOptions {
            deny_warnings: true,
            ..CheckOptions::default()
        };
        let r = check(&[src("g.ldh", WARNING)], denied);
        assert_eq!(codes(&r), [("W-UNREACHABLE", Severity::Error)]);
        assert!(r.has_errors());
    }

    #[test]
    fn syntax_errors_report_alone_and_files_check_together() {
        let r = check(
            &[src("a.ldh", TYPE_ERROR), src("b.ldh", "var = \n")],
            CheckOptions::default(),
        );
        assert!(!r.diagnostics.is_empty());
        assert!(r.diagnostics.iter().all(|d| d.primary.file == "b.ldh"));
        let r = check(
            &[
                src("a.ldh", "var hp: u8 = 30\n"),
                src("b.ldh", "proc heal() {\n  hp = hp + 1\n}\n"),
            ],
            CheckOptions::default(),
        );
        assert!(r.diagnostics.is_empty(), "{:?}", codes(&r));
    }

    #[test]
    fn the_target_is_the_manifests_and_a_flag_must_agree() {
        let r = check(&[src("g.ldh", CLEAN)], CheckOptions::default());
        assert_eq!(r.target, Target::Dmg);
        let dmg = CheckOptions {
            target: Some(Target::Dmg),
            ..CheckOptions::default()
        };
        assert_eq!(check(&[src("g.ldh", CLEAN)], dmg).target, Target::Dmg);
        // No manifest: the flag, else the default.
        let lib = src("lib.ldh", "var hp: u8 = 30\n");
        assert_eq!(check(std::slice::from_ref(&lib), dmg).target, Target::Dmg);
        assert_eq!(
            check(&[lib], CheckOptions::default()).target,
            DEFAULT_TARGET
        );
    }

    #[test]
    fn a_manifest_target_this_toolchain_does_not_build_is_an_error() {
        let nes = CLEAN.replace("target: dmg", "target: nes");
        assert_eq!(
            check_sources(&[src("g.ldh", &nes)], &CheckOptions::default()).unwrap_err(),
            TargetError::UnknownInManifest {
                file: "g.ldh".into(),
                written: "nes".into()
            }
        );
    }
}
