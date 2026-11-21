//! How arguments bind (03 ▸ Callables ▸ Arguments; rulings ▸ Thirty-fifth
//! round 4, open question 82): positional arguments first, each binding the
//! parameter at its position, then labeled ones, each binding the parameter
//! it names. A positional argument after a labeled one is D-ARG-ORDER and
//! binds nothing; a parameter bound twice is D-ARG-TWICE.

use ldh_diag::Diagnostic;
use ldh_syntax::Parse;
use ldh_syntax::ast::Arg;

use crate::symbols::FieldSig;

/// The parameter `args[i]` binds, with its index in `params`: the one its
/// label names, or else the one at its position, unless a labeled argument
/// comes before it, or an earlier argument binds that parameter already
/// (D-ARG-TWICE), when it binds nothing. Every rule that pairs an argument
/// with a parameter binds through this.
pub(crate) fn param_for<'p, 'a>(
    params: &'p [FieldSig<'a>],
    args: &[Arg<'_>],
    i: usize,
) -> Option<(usize, &'p FieldSig<'a>)> {
    let (p, param) = names(params, args, i)?;
    // An earlier argument names `p` by its position (positional arguments
    // come first, so it is argument `p`) or by its label.
    let by_position = p < i && args[p].label().is_none() && !misplaced(args, p);
    let by_label = args[..i]
        .iter()
        .any(|a| a.label().is_some_and(|l| l.text == param.name));
    (!by_position && !by_label).then_some((p, param))
}

/// The parameter `args[i]` names by its label or position, whether or not
/// an earlier argument names it too.
fn names<'p, 'a>(
    params: &'p [FieldSig<'a>],
    args: &[Arg<'_>],
    i: usize,
) -> Option<(usize, &'p FieldSig<'a>)> {
    match args.get(i)?.label() {
        Some(l) => params.iter().enumerate().find(|(_, p)| p.name == l.text),
        None if misplaced(args, i) => None,
        None => params.get(i).map(|p| (i, p)),
    }
}

/// Whether `args[i]`, a positional argument, follows a labeled one.
fn misplaced(args: &[Arg<'_>], i: usize) -> bool {
    args[..i].iter().any(|a| a.label().is_some())
}

/// The index of the first positional argument that follows a labeled one.
pub(crate) fn first_misplaced(args: &[Arg<'_>]) -> Option<usize> {
    (0..args.len()).find(|&i| args[i].label().is_none() && misplaced(args, i))
}

/// D-ARG-ORDER's fix (rulings ▸ Hundred-twenty-first round 8): each
/// positional argument after a labeled one labeled with the parameter at
/// its position, the one it binds (`g(a: 1, 2)` → `g(a: 1, b: 2)`), as
/// the byte each label is inserted at and the label. None unless that
/// reading is the only one: for each such argument, no label names its
/// parameter and every parameter before it is bound, so no earlier
/// parameter left to its default could be the one meant.
pub(crate) fn order_fix(params: &[FieldSig<'_>], args: &[Arg<'_>]) -> Option<Vec<(usize, String)>> {
    let first_label = args.iter().position(|a| a.label().is_some())?;
    let labeled = |name: &str| {
        args.iter()
            .any(|a| a.label().is_some_and(|l| l.text == name))
    };
    let mut out = Vec::new();
    for i in (0..args.len()).filter(|&i| args[i].label().is_none() && misplaced(args, i)) {
        let param = params.get(i)?;
        let bound = |j: usize| {
            j < first_label
                || labeled(params[j].name)
                || (args.get(j).is_some_and(|a| a.label().is_none()))
        };
        if labeled(param.name) || !(0..i).all(bound) {
            return None;
        }
        out.push((args[i].0.range().0, format!("{}: ", param.name)));
    }
    (!out.is_empty()).then_some(out)
}

/// `d`, a D-ARG-ORDER of the call with `args` against `params` in
/// `parse`, with [`order_fix`]'s labels where it has them.
pub(crate) fn with_order_fix(
    d: Diagnostic,
    parse: &Parse,
    params: &[FieldSig<'_>],
    args: &[Arg<'_>],
) -> Diagnostic {
    let Some(labels) = order_fix(params, args) else {
        return d;
    };
    let mut out = d.clone();
    for (at, label) in labels {
        match out.with_fix(parse.span(at, at), "", label) {
            Ok(with) => out = with,
            Err(_) => return d,
        }
    }
    out
}
