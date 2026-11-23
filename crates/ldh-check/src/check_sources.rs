//! Checking a game's sources as one program for one target: parse every
//! file, run the checker only when all of them parse, promote warnings when
//! asked, and settle the target from the manifest and `--target` (07 ▸
//! Verbs). The pure half of `ldh check`, so a web editor or an LSP checks a
//! game as the CLI does; which files make the game is [`crate::source_files`].

use ldh_diag::{Diagnostic, Severity};
use ldh_syntax::ast::{Item, ItemKind, Name, Node};
use ldh_syntax::{NodeKind, SyntaxElement, SyntaxNode, TokenKind};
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
}

/// A game's sources parsed for one target, kept so that the check's typed
/// AST can be read by a caller above the checker (ldh-interp's constant
/// pass, for `ldh check`) without parsing or checking the game again.
pub struct ParsedGame {
    /// One parse per source, in the order given.
    pub parses: Vec<ldh_syntax::Parse>,
    /// The target the game is checked for.
    pub target: Target,
    deny_warnings: bool,
}

/// What [`ParsedGame::check`] found: [`check_sources`]' report, and the
/// checked program when every file parsed and the checker ran.
pub struct GameCheck<'a> {
    pub report: SourcesReport,
    /// The checker's own result, its severities unpromoted; `None` when a
    /// file has syntax errors, which then report alone.
    pub checked: Option<crate::Checked<'a>>,
}

/// Parses `sources` and settles the target, as [`check_sources`] does;
/// [`ParsedGame::check`] then checks them.
pub fn parse_game(
    sources: &[SourceFile],
    options: &CheckOptions,
) -> Result<ParsedGame, TargetError> {
    let parses: Vec<ldh_syntax::Parse> = sources
        .iter()
        .map(|s| ldh_syntax::check(&s.name, &s.text))
        .collect();
    let target = resolve_target(&parses, options.target)?;
    Ok(ParsedGame {
        parses,
        target,
        deny_warnings: options.deny_warnings,
    })
}

impl ParsedGame {
    /// Checks the game once: a file with syntax errors reports those, and
    /// the checker runs only when every file parses.
    pub fn check(&self) -> GameCheck<'_> {
        let mut syntax: Vec<Diagnostic> = self
            .parses
            .iter()
            .flat_map(|p| p.errors().to_vec())
            .collect();
        crate::syntax_suggestions::attach(&self.parses, &mut syntax);
        let (mut diagnostics, checked) = if syntax.is_empty() {
            let checked = crate::check(&self.parses);
            let mut ds = checked.diagnostics.clone();
            ds.extend(crate::game_warnings(&checked));
            ds.sort_by(|a, b| {
                (&a.primary.file, a.primary.start).cmp(&(&b.primary.file, b.primary.start))
            });
            (ds, Some(checked))
        } else {
            (syntax, None)
        };
        if self.deny_warnings {
            for d in &mut diagnostics {
                if d.severity == Severity::Warning {
                    d.severity = Severity::Error;
                }
            }
        }
        GameCheck {
            report: SourcesReport {
                target: self.target,
                diagnostics,
            },
            checked,
        }
    }
}

/// Checks `sources` as one game. A file with syntax errors reports those;
/// the checker runs only when every file parses, so a broken parse never
/// cascades into type errors. The target is the manifest's `target:`
/// (else [`DEFAULT_TARGET`]); a `--target` must agree with it. A `target:`
/// this toolchain does not build is the checker's D-UNKNOWN-TARGET, and the
/// game is then checked for the flag's target or the default.
pub fn check_sources(
    sources: &[SourceFile],
    options: &CheckOptions,
) -> Result<SourcesReport, TargetError> {
    Ok(parse_game(sources, options)?.check().report)
}

fn resolve_target(
    parses: &[ldh_syntax::Parse],
    given: Option<Target>,
) -> Result<Target, TargetError> {
    let declared = parses
        .iter()
        .find_map(manifest_target)
        .and_then(|written| written.parse::<Target>().ok());
    match (given, declared) {
        (Some(given), Some(declared)) if given != declared => {
            Err(TargetError::NotDeclared { given, declared })
        }
        (given, declared) => Ok(declared.or(given).unwrap_or(DEFAULT_TARGET)),
    }
}

/// The text of the `target:` field of the file's `game` manifest, if any.
fn manifest_target(parse: &ldh_syntax::Parse) -> Option<&str> {
    let game = parse.file().items().find(|i| i.kind == ItemKind::Game)?;
    target_value(&game).map(|v| v.text().trim())
}

/// The value of manifest `game`'s `target:` field, if it has one.
pub(crate) fn target_value<'a>(game: &Item<'a>) -> Option<Node<'a>> {
    field_value(game, "target")
}

/// The value of manifest `game`'s field `field`, if it has one.
pub(crate) fn field_value<'a>(game: &Item<'a>, field: &str) -> Option<Node<'a>> {
    let source = game.source_text();
    game.syntax()
        .nodes()
        .filter(|n| n.kind == NodeKind::FieldInit)
        .find(|n| field_name(n, source) == Some(field))
        .and_then(|n| n.nodes().next())
        .map(|value| Node::new(value, source))
}

/// The names of manifest `game`'s fields, in source order.
pub(crate) fn field_names<'a>(game: &Item<'a>) -> Vec<Name<'a>> {
    let source = game.source_text();
    game.syntax()
        .nodes()
        .filter(|n| n.kind == NodeKind::FieldInit)
        .filter_map(|n| n.significant_tokens().next())
        .map(|token| Name {
            text: token.text(source),
            token,
        })
        .collect()
}

/// Whether manifest `game`'s first field `field` is followed by the `,` or
/// `}` that ends it; a field the parser stopped inside is not.
pub(crate) fn field_closed(game: &Item<'_>, field: &str) -> bool {
    let source = game.source_text();
    let mut after = game.syntax().children().iter().skip_while(|c| {
        !matches!(c, SyntaxElement::Node(n)
            if n.kind == NodeKind::FieldInit && field_name(n, source) == Some(field))
    });
    after.next();
    let next = after.find_map(|c| match c {
        SyntaxElement::Token(t) if t.kind.is_trivia() => None,
        SyntaxElement::Token(t) => Some(Some(t.kind)),
        SyntaxElement::Node(_) => Some(None),
    });
    matches!(next, Some(Some(TokenKind::Comma | TokenKind::RBrace)))
}

/// The name a field initializer starts with.
fn field_name<'a>(init: &SyntaxNode, source: &'a str) -> Option<&'a str> {
    init.significant_tokens().next().map(|t| t.text(source))
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLEAN: &str = "game Demo { target: dmg, edition: 1 }\nvar count: u8 = 0\nscene Play {\n  wait press a\n  count = count + 1\n  goto Play\n}\nstart Play\n";
    const WARNING: &str = "game Demo { target: dmg, edition: 1 }\nvar count: u8 = 0\nscene Play {\n  wait press a\n  goto Play\n  count = 1\n}\nstart Play\n";
    // `hp - dmg` with two `u8`s is a `u8` under the hard line (rulings ▸
    // Fifty-second round 1), so the narrowing stores a wider value.
    const TYPE_ERROR: &str = "var hp: u8 = 30\nproc strike(total: u16) {\n  hp = total\n}\n";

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
    fn a_manifest_target_this_toolchain_does_not_build_is_a_diagnostic() {
        // Rulings ▸ Twenty-ninth round 5: a positioned diagnostic with the
        // rest, not an error that stops the check.
        let nes = CLEAN.replace("target: dmg", "target: nes");
        let r = check(&[src("g.ldh", &nes)], CheckOptions::default());
        assert_eq!(codes(&r), [("D-UNKNOWN-TARGET", Severity::Error)]);
        assert!(r.has_errors());
        assert_eq!(r.target, DEFAULT_TARGET);
        let dmg = CheckOptions {
            target: Some(Target::Dmg),
            ..CheckOptions::default()
        };
        let r = check(&[src("g.ldh", &nes)], dmg);
        assert_eq!(codes(&r), [("D-UNKNOWN-TARGET", Severity::Error)]);
        assert_eq!(r.target, Target::Dmg);
    }
}
