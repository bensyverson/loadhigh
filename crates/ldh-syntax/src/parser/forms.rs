//! Arguments, places, paths, patterns and types: the `args`, `place`,
//! `path`, `pattern` and `type` rules.

use ldh_diag::{Code, Diagnostic};

use super::Parser;
use super::exprs::expr;
use super::items::node;
use crate::syntax_kind::NodeKind as N;
use crate::token::TokenKind as T;

/// `( args? )`, where `args` is `arg ("," arg)* ","? TERM?`.
pub(super) fn args_paren(p: &mut Parser) {
    p.expect(T::LParen, "`(`");
    node(p, N::Args, |p| {
        p.comma_list(T::RParen, false, true, arg);
    });
    p.expect(T::RParen, "`)`");
}

/// `(IDENT ":")? (expr | "&" place)`; `IDENT =` is D-LABEL-SPELLING.
fn arg(p: &mut Parser) {
    node(p, N::Arg, |p| {
        if p.at(T::Ident) && !p.nth_term(1) {
            match p.nth(1) {
                Some(T::Colon) => {
                    p.name();
                    p.bump();
                }
                Some(T::Eq) => {
                    p.name();
                    label_spelling(p);
                }
                _ => {}
            }
        }
        if p.eat(T::Amp) {
            place(p);
        } else {
            expr(p);
        }
    });
}

fn label_spelling(p: &mut Parser) {
    let (start, end) = p.cur_range();
    let label = p.prev_range(1);
    let label = p.source()[label.0..label.1].to_owned();
    let d = Diagnostic::new(
        Code::LabelSpelling,
        p.span(start, end),
        format!("{label} = …: arguments are labeled with :, = assigns"),
    )
    .with_remedy(format!("write {label}: … (ldh fix rewrites it)"))
    .with_fix(p.span(start, end), "=", ":")
    .expect("D-LABEL-SPELLING is fixable");
    p.coded(d);
    p.bump();
}

/// `place: IDENT | place "." IDENT | place QDOT IDENT | place "[" expr "]"`.
pub(super) fn place(p: &mut Parser) {
    let cp = p.checkpoint();
    p.name();
    p.start_at(cp, N::Place);
    loop {
        if p.eat_touching_dot() || p.eat(T::QuestionDot) {
            p.name();
        } else if p.eat(T::LBrack) {
            expr(p);
            p.expect(T::RBrack, "`]`");
        } else {
            break;
        }
    }
    p.finish();
}

/// `path: IDENT ("." IDENT)*`.
pub(super) fn path(p: &mut Parser) {
    node(p, N::Path, |p| {
        p.name();
        while p.eat_touching_dot() {
            p.name();
        }
    });
}

/// `pattern: "_" | path ("(" pattern ("," pattern)* ")")? | LDOT IDENT ("(" … ")")? | "(" pattern ("," pattern)* ")" | literal`.
/// Each parenthesized group in it is a nesting level, counted at its `(`.
pub(super) fn pattern(p: &mut Parser) {
    node(p, N::Pattern, |p| match p.kind() {
        Some(T::LParen) => {
            p.nest(sub_patterns);
        }
        Some(T::Int | T::Hex | T::Bin | T::Fixed | T::String | T::Char) => p.bump(),
        Some(T::Ident) if matches!(p.text(), "_" | "true" | "false" | "none" | "back") => p.bump(),
        Some(T::Ident) => {
            path(p);
            if p.at(T::LParen) {
                p.nest(sub_patterns);
            }
        }
        // `.Heal(t)`, `.down` (rulings ▸ Twenty-fifth round 1). A `.` that
        // touches an operand is a field access, which no pattern starts with.
        Some(T::Dot) if !p.dot_touches_operand() => {
            p.bump();
            p.name();
            if p.at(T::LParen) {
                p.nest(sub_patterns);
            }
        }
        _ => p.error("a pattern"),
    });
}

/// `( pattern ("," pattern)* )`, at the `(`.
fn sub_patterns(p: &mut Parser) {
    p.bump();
    p.comma_list(T::RParen, true, false, pattern);
    p.expect(T::RParen, "`)`");
}

/// `type: path "?"? | "pool" path | type "[" INT "]" | "ring" "<" type "," INT ">" | text | map | …`.
pub(super) fn ty(p: &mut Parser) {
    let cp = p.checkpoint();
    p.start(N::Type);
    match p.text() {
        // A ring is a nesting level, counted at `ring`: the type in it is
        // the only way back in here.
        "ring" if p.at(T::Ident) => {
            p.nest(|p| {
                p.bump();
                p.expect(T::Lt, "`<`");
                ty(p);
                p.expect(T::Comma, "`,`");
                p.expect(T::Int, "an integer");
                if p.at(T::Ge) {
                    p.split_current(1, T::Gt, T::Eq);
                }
                if p.expect(T::Gt, "`>`") {
                    p.mark_type_closer();
                }
            });
        }
        "text" | "map" | "sprite" | "tiles" | "palette" | "sfx" | "song" | "picture" | "font"
        | "canvas"
            if p.at(T::Ident) =>
        {
            p.bump();
        }
        // A pool parameter's type (rulings ▸ Twenty-eighth round 6); never
        // optional, so no `?` follows.
        "pool" if p.at(T::Ident) => {
            p.bump();
            path(p);
        }
        _ => {
            path(p);
            p.eat(T::Question);
        }
    }
    p.finish();
    while p.at(T::LBrack) && p.wrap_fits(cp) {
        p.start_at(cp, N::Type);
        p.bump();
        p.expect(T::Int, "an integer");
        p.expect(T::RBrack, "`]`");
        p.finish();
    }
}
