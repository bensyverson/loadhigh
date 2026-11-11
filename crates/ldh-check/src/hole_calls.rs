//! A proc call inside a template hole (03 ▸ Templates; 03 ▸ Where a proc
//! may be called): a hole is an expression, so `"{rand(0, 3)}"` is
//! D-PROC-IN-EXPRESSION, reported at the call inside the string. The
//! parser keeps a string whole, so a hole is lexed here; the effect pass
//! never sees inside one, so it reports nothing twice. No fix is offered:
//! where a hole is evaluated against the rest of its statement is not
//! something the effect facts read, so a hoist's meaning cannot be checked
//! (08 ▸ Style guide 5).

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::TokenKind;

use crate::check::Checker;
use crate::symbols::Def;

/// The clause of 08's D-PROC-IN-EXPRESSION remedy that promises the fix.
const FIX_CLAIM: &str = " (fix hoists it)";

/// D-PROC-IN-EXPRESSION's remedy without its promise of a fix, for a site
/// where none is attached (08's wording for that case).
pub(crate) fn without_fix_claim(d: Diagnostic) -> Diagnostic {
    match d.remedy.as_deref().map(|r| r.replacen(FIX_CLAIM, "", 1)) {
        Some(r) => d.with_remedy(r),
        None => d,
    }
}

impl<'a> Checker<'a, '_> {
    /// `{Mood}`: a simple hole holding only an enum's or union's name, which
    /// no local or field hides, is D-TYPE-AS-VALUE (rulings ▸ Fortieth
    /// round 14). Other holes are only lexed, so a rule that needs a hole's
    /// types (D-UNION-EQUALITY in `{a == .Idle}`) does not run in one.
    pub(crate) fn hole_type_as_value(&mut self, name: &str, start: usize) {
        if self.local(name).is_some() || self.owner_field(name).is_some() {
            return;
        }
        if let Some(def @ (Def::Enum | Def::Union)) = self.syms.def(name) {
            self.type_as_value_at(def, name, start, start + name.len());
        }
    }

    /// Reports each proc call in the hole whose text, braces excluded, is
    /// `inner`, starting at byte `at` of the file.
    pub fn hole_proc_calls(&mut self, inner: &str, at: usize) {
        let (tokens, _) = ldh_syntax::lex(inner);
        let code: Vec<_> = tokens.iter().filter(|t| !t.kind.is_trivia()).collect();
        for (i, t) in code.iter().enumerate() {
            let opens = code.get(i + 1).is_some_and(|n| n.kind == TokenKind::LParen);
            let qualified = i > 0 && code[i - 1].kind == TokenKind::Dot;
            if t.kind != TokenKind::Ident || !opens || qualified {
                continue;
            }
            let name = &inner[t.start..t.end()];
            if !self.is_proc(name) {
                continue;
            }
            // The call runs to the parenthesis closing its argument list.
            let mut depth = 0usize;
            let mut end = None;
            for c in &code[i + 1..] {
                match c.kind {
                    TokenKind::LParen => depth += 1,
                    TokenKind::RParen => {
                        depth -= 1;
                        if depth == 0 {
                            end = Some(c.end());
                            break;
                        }
                    }
                    _ => {}
                }
            }
            let Some(end) = end else { continue };
            self.report_hole_call(name, &inner[t.start..end], inner, at + t.start, at + end);
        }
    }

    /// Whether bare `name`, called where the check stands, is a proc: a
    /// declared `proc`, or the built-in `rand` (03: no exception).
    fn is_proc(&self, name: &str) -> bool {
        if self.local(name).is_some() || self.owner_field(name).is_some() {
            return false;
        }
        match self.syms.def(name) {
            Some(d) => d == Def::Proc,
            None => name == "rand",
        }
    }

    fn report_hole_call(
        &mut self,
        callee: &str,
        call: &str,
        inner: &str,
        start: usize,
        end: usize,
    ) {
        let local = self.fresh_local(callee);
        let hole = format!("{{{inner}}}");
        let d = self.diagnostic(
            Code::ProcInExpression,
            start,
            end,
            &[("call", call), ("expr", &hole), ("local", &local)],
        );
        self.out.diags.push(without_fix_claim(d));
    }

    /// A name for the remedy's local that the file does not spell: the
    /// callee's first letter, then that letter numbered.
    fn fresh_local(&self, callee: &str) -> String {
        let first = callee
            .chars()
            .next()
            .filter(char::is_ascii_alphabetic)
            .map_or('v', |c| c.to_ascii_lowercase());
        let src = self.parse.source();
        let spelled = |w: &str| {
            src.split(|c: char| !(c.is_alphanumeric() || c == '_'))
                .any(|x| x == w)
        };
        (1..)
            .map(|n| match n {
                1 => first.to_string(),
                n => format!("{first}{n}"),
            })
            .find(|w| !spelled(w))
            .expect("some numbered name is free")
    }
}
