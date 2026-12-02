//! D-SYNTAX's slips (rulings ▸ Hundred-twenty-first round 8; the
//! diagnostics audit ▸ Spellings and syntax): what other languages teach
//! and LoadHigh writes otherwise, `elif`, `x++`, `x--`, `if x = 1`, `let
//! x == 1`, `===` and `!==`, each reported with its own message and
//! remedy and the fix that writes it LoadHigh's way, which keeps what was
//! meant; and `func`, `def` and `function` heading a declaration, whose
//! edit to `proc` is a suggestion, since `fn` may be what was meant. The
//! parser recovers from each as from any D-SYNTAX. Also the `ldh help`
//! page a D-SYNTAX's remedy names: the construct being parsed.

use ldh_diag::Diagnostic;

use super::Parser;
use crate::error::unexpected;
use crate::syntax_kind::NodeKind as N;
use crate::token::{Token, TokenKind as T};

/// One slip: the text it is shown as, what LoadHigh writes, the remedy,
/// the edit (bytes, then the replacement), and how `ldh fix` takes it.
struct Slip {
    found: &'static str,
    expected: &'static str,
    remedy: &'static str,
    edit: (usize, usize, &'static str),
    shown: (usize, usize),
    applies: Applies,
}

/// How `ldh fix` takes a slip's edit.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Applies {
    /// By default: the edit keeps what was meant.
    Fix,
    /// Only with `--all`: the edit picks one of two meanings.
    Suggestion,
}

impl Parser<'_> {
    /// The `ldh help` page for the construct being parsed: the innermost
    /// open node that one shows, else the primer.
    pub(super) fn help_page(&self) -> &'static str {
        self.builder
            .open_kinds()
            .find_map(page)
            .unwrap_or("ldh help")
    }

    /// The significant token `i` (a `sig` index), if there is one.
    fn sig_token(&self, i: usize) -> Option<Token> {
        self.sig.get(i).map(|&t| self.tokens[t])
    }

    /// D-SYNTAX at the current token as the slip it is, where it is one;
    /// `expected` is what the parser wanted there.
    pub(super) fn slip(&self, expected: &str) -> Option<Diagnostic> {
        let s = self.slip_here(expected)?;
        let (start, end, new) = s.edit;
        let d = unexpected(
            self.span(s.shown.0, s.shown.1),
            &format!("`{}`", s.found),
            s.expected,
            self.help_page(),
        )
        .with_remedy(s.remedy);
        let (span, old) = (self.span(start, end), &self.src[start..end]);
        match s.applies {
            Applies::Fix => d.with_fix(span, old, new),
            Applies::Suggestion => d.with_suggestion(span, old, new),
        }
        .ok()
    }

    fn slip_here(&self, expected: &str) -> Option<Slip> {
        let cur = self.sig_token(self.pos)?;
        let prev = self.pos.checked_sub(1).and_then(|i| self.sig_token(i));
        let next = self.sig_token(self.pos + 1);
        let touches = |a: Option<Token>, b: Token| a.is_some_and(|a| a.end() == b.start);
        let top = self.builder.open_kinds().next();
        // A block's `{` is wanted with the block open, inside its statement.
        let block_of = self
            .builder
            .open_kinds()
            .nth(1)
            .filter(|_| top == Some(N::Block));
        let text = cur.text(self.src);
        let span = (cur.start, cur.end());
        match cur.kind {
            T::Ident
                if text == "elif"
                    && prev.is_some_and(|p| p.kind == T::RBrace)
                    && !self.gap_has_term(self.pos) =>
            {
                Some(Slip {
                    found: "elif",
                    expected: "else if: LoadHigh has no elif",
                    remedy: "write else if",
                    edit: (span.0, span.1, "else if"),
                    shown: span,
                    applies: Applies::Fix,
                })
            }
            T::Plus | T::Minus
                if expected.contains("assignment operator") && self.at_step_slip() =>
            {
                let n = next?;
                let from = prev.map_or(cur.start, |p| p.end());
                let plus = cur.kind == T::Plus;
                Some(Slip {
                    found: if plus { "++" } else { "--" },
                    expected: if plus {
                        "+= 1: LoadHigh has no ++"
                    } else {
                        "-= 1: LoadHigh has no --"
                    },
                    remedy: if plus { "write += 1" } else { "write -= 1" },
                    edit: (from, n.end(), if plus { " += 1" } else { " -= 1" }),
                    shown: (cur.start, n.end()),
                    applies: Applies::Fix,
                })
            }
            T::Eq
                if prev.is_some_and(|p| matches!(p.kind, T::EqEq | T::Neq))
                    && touches(prev, cur) =>
            {
                let p = prev?;
                let eq = p.kind == T::EqEq;
                Some(Slip {
                    found: if eq { "===" } else { "!==" },
                    expected: if eq {
                        "==: LoadHigh has no ==="
                    } else {
                        "!=: LoadHigh has no !=="
                    },
                    remedy: if eq { "write ==" } else { "write !=" },
                    edit: (span.0, span.1, ""),
                    shown: (p.start, cur.end()),
                    applies: Applies::Fix,
                })
            }
            T::Eq
                if expected == "`{`"
                    && (self.cond_end == Some(self.pos)
                        || matches!(block_of, Some(N::WhileStmt))) =>
            {
                Some(Slip {
                    found: "=",
                    expected: "== to compare: = assigns",
                    remedy: "write ==",
                    edit: (span.0, span.1, "=="),
                    shown: span,
                    applies: Applies::Fix,
                })
            }
            T::EqEq if expected == "`=`" && matches!(top, Some(N::LetStmt | N::VarStmt)) => {
                Some(Slip {
                    found: "==",
                    expected: "= to bind: == compares",
                    remedy: "write =",
                    edit: (span.0, span.1, "="),
                    shown: span,
                    applies: Applies::Fix,
                })
            }
            // `func p(` at a declaration's head: a callable, which is
            // `fn` with no side effects and `proc` otherwise.
            T::Ident
                if expected == "a declaration"
                    && matches!(text, "func" | "def" | "function")
                    && next.is_some_and(|n| n.kind == T::Ident)
                    && self
                        .sig_token(self.pos + 2)
                        .is_some_and(|t| t.kind == T::LParen) =>
            {
                Some(Slip {
                    found: match text {
                        "func" => "func",
                        "def" => "def",
                        _ => "function",
                    },
                    expected: "fn or proc: LoadHigh declares a callable with fn or proc",
                    remedy: "write fn for one with no side effects, else proc",
                    edit: (span.0, span.1, "proc"),
                    shown: span,
                    applies: Applies::Suggestion,
                })
            }
            _ => None,
        }
    }

    /// After an `==` or `!=` just taken: a `=` touching it, `===` or
    /// `!==`, is reported as the slip it is and passed over, so the
    /// operand after it parses.
    pub(super) fn equals_slip(&mut self) {
        let prev = self.pos.checked_sub(1).and_then(|i| self.sig_token(i));
        let (Some(p), Some(cur)) = (prev, self.sig_token(self.pos)) else {
            return;
        };
        if !self.at_term()
            && cur.kind == T::Eq
            && matches!(p.kind, T::EqEq | T::Neq)
            && p.end() == cur.start
        {
            self.error("an expression");
            self.bump();
            self.panicking = false;
        }
    }

    /// Whether the current token starts `++` or `--` that ends a
    /// statement: `x++`.
    pub(super) fn at_step_slip(&self) -> bool {
        let (Some(cur), Some(next)) = (self.sig_token(self.pos), self.sig_token(self.pos + 1))
        else {
            return false;
        };
        !self.at_term()
            && matches!(cur.kind, T::Plus | T::Minus)
            && next.kind == cur.kind
            && cur.end() == next.start
            && self.ends_statement(self.pos + 2)
    }

    /// Whether a statement would end before the significant token `i`: a
    /// new line or `;` in the gap (which a `+` before it would otherwise
    /// carry on), a `}`, or the end.
    fn ends_statement(&self, i: usize) -> bool {
        if i >= self.end() || self.sig_token(i).is_some_and(|t| t.kind == T::RBrace) {
            return true;
        }
        let (from, to) = (self.sig[i - 1] + 1, self.sig[i]);
        self.tokens[from..to]
            .iter()
            .any(|t| matches!(t.kind, T::Newline | T::Semi))
    }
}

/// The `ldh help` page that shows `kind`'s construct, where one does; a
/// statement or expression any body holds has none, so the body's own
/// construct names it.
fn page(kind: N) -> Option<&'static str> {
    Some(match kind {
        N::WaitStmt
        | N::RaceStmt
        | N::ParStmt
        | N::YieldStmt
        | N::SuspendStmt
        | N::AwaitStmt
        | N::WaitExpr
        | N::AwaitExpr => "ldh help waiting",
        N::TextStmt | N::Speed | N::Font | N::MessagesDecl | N::MenuSrc | N::MenuOpt => {
            "ldh help text"
        }
        N::Handler | N::Trigger | N::EmitStmt | N::Event => "ldh help events",
        N::SpawnStmt
        | N::KillStmt
        | N::SpawnExpr
        | N::Actor
        | N::Pool
        | N::Protocol
        | N::ProtoField
        | N::Conforms => "ldh help actors",
        N::GotoStmt | N::CutStmt | N::Scene | N::StartItem | N::SceneMap => "ldh help scenes",
        N::PlayStmt | N::MusicStmt | N::Sfx | N::SfxTone | N::Song | N::VoicesDecl => {
            "ldh help sound"
        }
        N::Map
        | N::MapOpt
        | N::LegendEntry
        | N::MapDecl
        | N::MapOf
        | N::Sprite
        | N::SpriteOverride
        | N::SpritePart
        | N::PartShift
        | N::ShiftEntry
        | N::Anims
        | N::AnimDef
        | N::Tiles
        | N::Animtiles
        | N::Animframes
        | N::Picture
        | N::Canvas
        | N::AnimStmt
        | N::SpritesDecl
        | N::Prop
        | N::HudDecl
        | N::HudOverlay => "ldh help drawing",
        N::Palette | N::Tilepal => "ldh help palettes",
        N::Raster | N::RasterDecl | N::Band => "ldh help raster",
        N::Test | N::TestBlock | N::TestStmt => "ldh help tests",
        N::Record
        | N::Union
        | N::Variant
        | N::Enum
        | N::Table
        | N::Row
        | N::Cell
        | N::Const
        | N::Var
        | N::Type => "ldh help types",
        N::AsmItem | N::AsmParams | N::AsmParam | N::AsmBody => "ldh help hardware",
        N::Fn | N::Proc | N::Task | N::Effect => "ldh help scripts",
        _ => return None,
    })
}
