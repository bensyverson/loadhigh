//! How arguments bind (03 ▸ Callables ▸ Arguments; rulings ▸ Thirty-fifth
//! round 4, open question 82): positional arguments first, each binding the
//! parameter at its position, then labeled ones, each binding the parameter
//! it names. A positional argument after a labeled one is D-ARG-ORDER and
//! binds nothing; a parameter bound twice is D-ARG-TWICE.

use ldh_diag::Code;
use ldh_syntax::ast::Arg;

use crate::check::Checker;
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

impl<'a> Checker<'a, '_> {
    /// D-ARG-ORDER at the first positional argument after a labeled one,
    /// and D-ARG-TWICE at each label naming a parameter an earlier argument
    /// binds, for a call of `callee` whose parameters are `params`.
    #[inline(never)]
    pub fn arg_binding(&mut self, callee: &str, params: &[FieldSig<'a>], args: &[Arg<'a>]) {
        if let Some(i) = first_misplaced(args) {
            let label = args[..i]
                .iter()
                .rev()
                .find_map(|a| a.label())
                .map_or("", |l| l.text);
            let (start, end) = args[i].0.range();
            let arg = args[i].0.text();
            self.report(
                Code::ArgOrder,
                start,
                end,
                &[("callee", callee), ("arg", arg), ("label", label)],
            );
        }
        for i in 0..args.len() {
            let Some((_, param)) = names(params, args, i) else {
                continue;
            };
            if param_for(params, args, i).is_some() {
                continue;
            }
            let Some(l) = args[i].label() else { continue };
            self.report(
                Code::ArgTwice,
                l.token.start,
                l.token.end(),
                &[("callee", callee), ("param", param.name)],
            );
        }
    }
}
