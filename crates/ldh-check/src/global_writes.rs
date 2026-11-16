//! The templates written into top-level `var`s through `inout` parameters
//! (review rv136 F1), for the rules that follow a stored template to where
//! its holes are read (template_walk.rs): D-VAR-NOT-STARTED
//! (start_walk.rs) and D-SCENE-NOT-CURRENT (scene_current_calls.rs).
//!
//! A `fn` cannot write a top-level `var` (D-FN-IMPURE), but a top-level
//! initializer or a default can pass one, or one's field, to a `fn`'s
//! `inout` parameter: `var A: u8 = put(&G, "<{later}>")`. Where the `fn`
//! fills that parameter from another (shown_params.rs ▸
//! [`ShownParams::fills`]), the `var` holds the argument passed to the
//! other from the call on, a template stored as an initializer stores one,
//! its holes read where the `var` is shown. A write in a top-level
//! initializer takes effect at the end of its call, in declaration order
//! (04 ▸ Power-on), so an initializer shows the templates written before
//! it and the `var`'s own; a write in a default runs wherever the default
//! does, so it counts wherever the `var` is shown. A body that may run
//! anywhere, a `fn` or a default, shows every template written into the
//! `var`. A `fn` may leave its `inout` parameter as it was, so a write
//! adds to what the `var` may hold and never replaces it.
//!
//! Each initializer and default is read once, and each call's arguments
//! once, so the writes cost time in proportion to the program.

use std::collections::HashMap;

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{ItemKind, Node, Place};

use crate::arg_binding::param_for;
use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::shown_params::{ShownParams, fn_call};
use crate::start_reach::Defaults;
use crate::symbols::Def;

/// A point in declaration order: a file and an offset in it.
pub(crate) type When = (usize, usize);

/// One call that writes a template into a top-level `var`.
pub(crate) struct Write<'a> {
    /// The `var` written: the base of the place passed (`Q` in `&Q.t`).
    pub global: &'a str,
    pub file: usize,
    /// The call's range.
    pub at: (usize, usize),
    /// Where it takes effect in declaration order, the end of its call in
    /// a top-level initializer; none for one in a default.
    pub when: Option<When>,
    /// The write of the same `var` that takes effect before this one, in
    /// a top-level initializer.
    pub before: Option<usize>,
    /// Each argument the call writes into the `var`, read as a stored
    /// template is.
    pub args: Vec<Node<'a>>,
    /// Each top-level `var` passed by place to a parameter the call
    /// writes into it (`H` in `sw(&G, &H)`).
    pub places: Vec<&'a str>,
    /// Each parameter default left out that the call writes into it, by
    /// its index in [`Defaults::list`].
    pub defaults: Vec<usize>,
}

/// Every write into a top-level `var` the program's initializers and
/// defaults make.
pub(crate) struct Writes<'a> {
    pub list: Vec<Write<'a>>,
    /// Each `var`'s writes in top-level initializers, in the order they
    /// take effect.
    ordered: HashMap<&'a str, Vec<usize>>,
    /// Each `var`'s writes in defaults.
    unordered: HashMap<&'a str, Vec<usize>>,
}

impl<'a> Writes<'a> {
    pub fn collect(
        program: &CheckedProgram<'a>,
        defaults: &Defaults<'a>,
        shown: &ShownParams<'a>,
    ) -> Self {
        let mut list = Vec::new();
        if shown.writes_back() {
            for (file, parse) in program.files.iter().enumerate() {
                for item in parse.file().items() {
                    if !matches!(item.kind, ItemKind::Var | ItemKind::Const) {
                        continue;
                    }
                    if let Some(init) = item.binding().and_then(|b| b.init()) {
                        writes_under(
                            program,
                            defaults,
                            shown,
                            file,
                            init.syntax(),
                            true,
                            &mut list,
                        );
                    }
                }
            }
            for d in &defaults.list {
                writes_under(program, defaults, shown, d.file, d.expr, false, &mut list);
            }
        }
        let mut ordered: HashMap<&'a str, Vec<usize>> = HashMap::new();
        let mut unordered: HashMap<&'a str, Vec<usize>> = HashMap::new();
        for (k, w) in list.iter().enumerate() {
            let into = if w.when.is_some() {
                &mut ordered
            } else {
                &mut unordered
            };
            into.entry(w.global).or_default().push(k);
        }
        for ks in ordered.values_mut() {
            ks.sort_by_key(|&k| list[k].when);
            for pair in ks.windows(2) {
                list[pair[1]].before = Some(pair[0]);
            }
        }
        Writes {
            list,
            ordered,
            unordered,
        }
    }

    /// The latest write of `global` in a top-level initializer that takes
    /// effect at or before `at`, or with `at` none the latest of all.
    pub fn as_of(&self, global: &str, at: Option<When>) -> Option<usize> {
        let ks = self.ordered.get(global)?;
        let n = match at {
            Some(at) => ks.partition_point(|&k| self.list[k].when.is_some_and(|w| w <= at)),
            None => ks.len(),
        };
        n.checked_sub(1).map(|i| ks[i])
    }

    /// The writes of `global` in defaults.
    pub fn unordered(&self, global: &str) -> &[usize] {
        self.unordered.get(global).map_or(&[], Vec::as_slice)
    }
}

/// The top-level `var` at the base of place `p` in `file`, if it is one.
fn global_base<'a>(program: &CheckedProgram<'a>, file: usize, p: Place<'a>) -> Option<&'a str> {
    let res = program.resolutions.get(&NodeKey::of(file, p.0));
    (res == Some(&Resolution::Item(Def::Var)))
        .then(|| p.0.words().next().map(|w| w.text))
        .flatten()
}

/// Adds each write the calls under `n` in `file` make to `list`, ordered
/// when `n` is a top-level initializer. A call in a hole runs where the
/// template is shown, never before the initializer, so it is taken to
/// write there too: what it writes is held no earlier than it could be.
fn writes_under<'a>(
    program: &CheckedProgram<'a>,
    defaults: &Defaults<'a>,
    shown: &ShownParams<'a>,
    file: usize,
    n: Node<'a>,
    ordered: bool,
    list: &mut Vec<Write<'a>>,
) {
    for d in n.node.descendants() {
        let call = Node::new(d, n.source);
        if call.kind() != NodeKind::CallExpr {
            continue;
        }
        let Some((name, args)) = fn_call(program, file, call) else {
            continue;
        };
        let fills = shown.fills(name);
        if fills.is_empty() {
            continue;
        }
        let Some(sig) = program.symbols.callables.get(name) else {
            continue;
        };
        let bound: Vec<Option<usize>> = (0..args.len())
            .map(|i| param_for(&sig.params, &args, i).map(|(q, _)| q))
            .collect();
        // Indexed so one call costs its fill pairs, not their product
        // with the arguments (review rv138 F2).
        let mut fills_to: Vec<Vec<usize>> = vec![Vec::new(); sig.params.len()];
        for &(to, q) in fills {
            if let Some(v) = fills_to.get_mut(to) {
                v.push(q);
            }
        }
        let mut args_of: Vec<Vec<usize>> = vec![Vec::new(); sig.params.len()];
        for (j, b) in bound.iter().enumerate() {
            if let Some(v) = b.and_then(|q| args_of.get_mut(q)) {
                v.push(j);
            }
        }
        for (i, arg) in args.iter().enumerate() {
            let Some(o) = bound[i] else { continue };
            if !sig.params[o].marked || !arg.is_ref() {
                continue;
            }
            let Some(global) = arg.place().and_then(|p| global_base(program, file, p)) else {
                continue;
            };
            let mut w = Write {
                global,
                file,
                at: call.range(),
                when: ordered.then_some((file, call.range().1)),
                before: None,
                args: Vec::new(),
                places: Vec::new(),
                defaults: Vec::new(),
            };
            for &q in &fills_to[o] {
                let mut given = false;
                for from in args_of[q].iter().map(|&j| &args[j]) {
                    given = true;
                    if from.is_ref() {
                        w.places
                            .extend(from.place().and_then(|p| global_base(program, file, p)));
                    } else if let Some(v) = from.value() {
                        w.args.push(v.syntax());
                    }
                }
                if !given {
                    let left_out = defaults.params(name).and_then(|ps| ps.get(q).copied());
                    w.defaults.extend(left_out.flatten());
                }
            }
            list.push(w);
        }
    }
}
