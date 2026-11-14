//! The mutations of optional and pool forms, which rewrite a few tokens
//! together rather than one for one of its kind.

use ldh_syntax::TokenKind::{
    Arrow, Colon, Comma, Dot, Ident, LBrack, LParen, Newline, Question, QuestionDot, RBrack, RParen,
};

use crate::mutate::Site;
use crate::tokens::{Toks, type_name, value_name};

fn site(start: usize, end: usize, choices: Vec<String>) -> Site {
    Site {
        start,
        end,
        choices,
    }
}

fn one(text: impl Into<String>) -> Vec<String> {
    vec![text.into()]
}

/// `T` and `T?` after `:` or `->`, `.` and `?.`, a value and `none`, and a
/// name given a default with `??`.
pub(crate) fn optional_sites(toks: &Toks<'_>) -> Vec<Site> {
    let mut out = Vec::new();
    for (i, t) in toks.all.iter().enumerate() {
        let prev = toks.prev(i).map(|(_, p)| p);
        let next = toks.all.get(i + 1);
        match t.kind {
            Ident if type_name(t) => {
                let typed = prev.is_some_and(|p| matches!(p.kind, Colon | Arrow));
                let plain = next.is_none_or(|n| n.kind != Question);
                if typed && plain {
                    out.push(site(t.start, t.end, one(format!("{}?", t.text))));
                }
            }
            Question if prev.is_some_and(|p| p.kind == Ident) => {
                out.push(site(t.start, t.end, one("")));
            }
            Dot => {
                let receiver =
                    prev.is_some_and(|p| value_name(&p) || matches!(p.kind, RParen | RBrack));
                let field = toks.next(i).is_some_and(|(_, n)| value_name(&n));
                if receiver && field {
                    out.push(site(t.start, t.end, one("?.")));
                }
            }
            QuestionDot => out.push(site(t.start, t.end, one("."))),
            Ident if t.text == "none" => out.push(site(t.start, t.end, one("0"))),
            _ => {}
        }
        if toks.atom(i) {
            let mut choices = one("none");
            let ends = toks
                .next_on_line(i)
                .is_none_or(|n| matches!(n.kind, Newline | RParen | Comma));
            if value_name(t) && ends {
                choices.push(format!("{} ?? 0", t.text));
            }
            out.push(site(t.start, t.end, choices));
        }
    }
    out
}

/// A pool's `recycle` added or removed, `spawn K` given a pool or losing
/// one, and the kind a pool or a pool parameter names swapped.
pub(crate) fn pool_sites(toks: &Toks<'_>) -> Vec<Site> {
    let pools = toks.declared_after("pool");
    let kinds: Vec<&str> = toks.declared_after("actor");
    let protocols = toks.declared_after("protocol");
    let mut out = Vec::new();
    for (i, t) in toks.all.iter().enumerate() {
        if t.kind != Ident {
            continue;
        }
        match t.text {
            "pool" => pool_word(toks, i, &kinds, &protocols, &mut out),
            "spawn" => spawn_word(toks, i, &pools, &mut out),
            _ => {}
        }
    }
    out
}

/// After `pool`: a declaration `pool p: K[n] (recycle)?`, or a parameter's
/// type `: pool K`.
fn pool_word(toks: &Toks<'_>, i: usize, kinds: &[&str], protocols: &[&str], out: &mut Vec<Site>) {
    let others = |of: &str, extra: &[&str]| -> Vec<String> {
        kinds
            .iter()
            .chain(extra)
            .filter(|k| **k != of)
            .map(|k| (*k).to_owned())
            .collect()
    };
    let parameter = toks.prev(i).is_some_and(|(_, p)| p.kind == Colon);
    if parameter {
        if let Some((_, k)) = toks.next(i).filter(|(_, k)| type_name(k)) {
            let mut extra: Vec<&str> = protocols.to_vec();
            extra.push("Actor");
            out.push(site(k.start, k.end, others(k.text, &extra)));
        }
        return;
    }
    // pool NAME : KIND [ N ]
    let Some((n1, _)) = toks.next(i).filter(|(_, n)| n.kind == Ident) else {
        return;
    };
    let Some((c, _)) = toks.next(n1).filter(|(_, c)| c.kind == Colon) else {
        return;
    };
    let Some((k, kind)) = toks.next(c).filter(|(_, k)| type_name(k)) else {
        return;
    };
    out.push(site(kind.start, kind.end, others(kind.text, &[])));
    let Some((r, close)) = toks
        .next(k)
        .filter(|(_, b)| b.kind == LBrack)
        .and_then(|(b, _)| toks.next(b))
        .and_then(|(n, _)| toks.next(n))
        .filter(|(_, r)| r.kind == RBrack)
    else {
        return;
    };
    match toks.next_on_line(r) {
        Some(w) if w.kind == Ident && w.text == "recycle" => {
            out.push(site(close.end, w.end, one("")));
        }
        _ => out.push(site(close.start, close.end, one("] recycle"))),
    }
}

/// After `spawn K` or `spawn K(…)`: ` in p` added for each declared pool,
/// or removed.
fn spawn_word(toks: &Toks<'_>, i: usize, pools: &[&str], out: &mut Vec<Site>) {
    let Some((k, kind)) = toks.next(i).filter(|(_, k)| type_name(k)) else {
        return;
    };
    let mut last = (k, kind);
    if let Some((open, _)) = toks.next(k).filter(|(_, o)| o.kind == LParen) {
        let mut depth = 0usize;
        let mut j = open;
        while j < toks.all.len() {
            match toks.all[j].kind {
                LParen => depth += 1,
                RParen => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                _ => {}
            }
            j += 1;
        }
        let Some(close) = toks.all.get(j) else { return };
        last = (j, *close);
    }
    let (end_ix, end_tok) = last;
    let into = toks
        .next(end_ix)
        .filter(|(_, w)| w.kind == Ident && w.text == "in")
        .and_then(|(w, _)| toks.next(w))
        .filter(|(_, p)| p.kind == Ident);
    match into {
        Some((_, p)) => out.push(site(end_tok.end, p.end, one(""))),
        None if !pools.is_empty() => {
            let choices = pools
                .iter()
                .map(|p| format!("{} in {p}", end_tok.text))
                .collect();
            out.push(site(end_tok.start, end_tok.end, choices));
        }
        None => {}
    }
}
