//! Arguments against parameters: each argument is typed against the
//! parameter it binds (arg_binding.rs ▸ param_for), so an implicit member
//! there has its expected type (rulings ▸ Twenty-fifth round 1), and a value
//! of the wrong kind is D-TYPE-MISMATCH (rulings ▸ Twenty-fourth round 3). A
//! label naming no parameter is D-UNKNOWN-NAME, and too many arguments, or a
//! parameter without a default left unbound, D-ARG-COUNT; the binding
//! rule's own errors are arg_binding.rs's.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{Arg, Node};

use crate::arg_binding::{first_misplaced, param_for};
use crate::builtins;
use crate::check::Checker;
use crate::program::Resolution;
use crate::symbols::{Def, FieldSig};
use crate::ty::Ty;

impl<'a> Checker<'a, '_> {
    /// The parameters a call to `name` binds: a callable's, a record's
    /// fields for a construction, or a built-in's with a fixed signature
    /// (builtins.rs ▸ signature); None for anything else (another built-in,
    /// a member of a module ldh-std does not embed, a local), whose
    /// arguments have no expected type here.
    #[inline(never)]
    pub fn params_of(&self, name: &str) -> Option<Vec<FieldSig<'a>>> {
        if self.local(name).is_some() || self.owner_field(name).is_some() {
            return None;
        }
        let Some(def) = self.syms.def(name) else {
            return builtins::signature(name).map(|(params, _)| params);
        };
        match def {
            d if d.is_callable() => self.syms.callable(name).map(|c| c.params.clone()),
            Def::Record => self.syms.records.get(name).cloned(),
            _ => None,
        }
    }

    /// The type of a call to built-in `name` at `node`: `rand` by
    /// [`Checker::rand_type`] with its expected type `rand_want`; one with a
    /// fixed signature has its arguments counted (D-ARG-COUNT) and gives
    /// its result; the rest are typed by [`builtins::call_type`]. Out of
    /// line, so `call`'s frame stays small (expr.rs ▸ MAX_EXPR_DEPTH).
    #[inline(never)]
    pub(crate) fn builtin_call(
        &mut self,
        node: Node<'a>,
        name: &str,
        args: &[Arg<'a>],
        arg_types: &[Ty],
        rand_want: Option<Ty>,
    ) -> Ty {
        if name == "rand" {
            return self.rand_type(arg_types, rand_want);
        }
        match builtins::signature(name) {
            Some((params, ret)) => {
                self.arg_count(node, name, &params, args);
                if matches!(name, "tile_at" | "settile" | "props_at") {
                    self.array_as_map(name, args);
                }
                match name {
                    "tile_at" => self.tile_at_type(&params, args, arg_types),
                    "settile" => {
                        self.settile_tile(&params, args, arg_types);
                        ret
                    }
                    _ => ret,
                }
            }
            None => {
                if self.none_builtin_args(name, args) {
                    return Ty::Unknown;
                }
                builtins::call_type(name, arg_types)
            }
        }
    }

    /// Types the arguments of a call to `callee`, whose parameters are
    /// `params` (None: no expected types), reporting D-TYPE-MISMATCH for a
    /// value argument of the wrong kind and D-UNKNOWN-NAME for a label that
    /// names no parameter, and the binding rule's D-ARG-ORDER and
    /// D-ARG-TWICE. An `inout` argument is a place, typed and checked as
    /// one an assignment writes.
    pub fn typed_args(
        &mut self,
        callee: &str,
        params: Option<&[FieldSig<'a>]>,
        args: &[Arg<'a>],
    ) -> Vec<Ty> {
        if let Some(ps) = params {
            self.arg_binding(callee, ps, args);
        }
        let mut out = Vec::with_capacity(args.len());
        for (i, a) in args.iter().enumerate() {
            if let Some(ps) = params {
                self.label(callee, ps, *a);
            }
            if a.place().is_some() {
                out.push(self.ref_argument(args, i));
                continue;
            }
            let Some(v) = a.value() else {
                out.push(Ty::Unknown);
                continue;
            };
            let param = params.and_then(|ps| param_for(ps, args, i)).map(|(_, p)| p);
            let want = param.map_or(Ty::Unknown, |p| p.ty.clone());
            let it = i == 1 && self.open_it(callee, &out);
            let got = self.expr_expecting(v, &want);
            if it {
                self.it_elems.pop();
            }
            self.checked_argument(&want, &got, v, param.map(|p| p.name));
            out.push(got);
        }
        out
    }

    /// Before the predicate of built-in `any(pool, pred)` or `all(…)`, whose
    /// first argument typed `typed[0]`: names the pool's element `it` (03:48;
    /// a pool's or a protocol's live actors are an array of unknown length,
    /// expr.rs ▸ def_value), or an array's, a copy of each element (rulings
    /// ▸ Sixty-seventh round 4 (6)), and returns true, for the caller to
    /// close it. False for any other call, and where the pool has no element
    /// type.
    #[inline(never)]
    fn open_it(&mut self, callee: &str, typed: &[Ty]) -> bool {
        if !matches!(callee, "any" | "all") || self.syms.def(callee).is_some() {
            return false;
        }
        let Some(Ty::Array(elem, len)) = typed.first() else {
            return false;
        };
        if len.is_none() && !matches!(**elem, Ty::Kind(_) | Ty::Protocol(_)) {
            return false;
        }
        if !elem.is_known() {
            return false;
        }
        self.it_elems.push((**elem).clone());
        true
    }

    /// Argument `v`, typed `got`, of parameter `param` of `callee`, which
    /// expects `want`: D-OPTIONAL-RESULT for a chain's optional value, also
    /// where no parameter is known (`min`, `max`, `clamp`, `rand`: review
    /// rv33 F3), or else D-TYPE-MISMATCH. Out of line, as the reports below
    /// are.
    #[inline(never)]
    fn checked_argument(
        &mut self,
        want: &Ty,
        got: &Ty,
        v: ldh_syntax::ast::Expr<'a>,
        param: Option<&str>,
    ) {
        if self.optional_result(got, v) || param.is_none() {
            return;
        }
        // A literal takes the parameter's type, which must hold it, as a
        // place's does (04 §6; review rv36 S1: `rotated(vel, 300)` with a
        // `u8` angle checked clean).
        if matches!(got, Ty::IntLit(_) | Ty::FixedLit)
            && matches!(want, Ty::Int(_) | Ty::Fx | Ty::Px)
        {
            self.value_into(want, got, v);
            return;
        }
        if self.no_pool_argument(want, got) {
            return;
        }
        self.refused_value(want, got, v);
    }

    /// D-UNKNOWN-NAME for argument `a`'s label when it names none of
    /// `params`, as `callee.label`. Out of line, as are the other reports
    /// here, so the frames of the recursion over nested calls stay small
    /// (expr.rs ▸ MAX_EXPR_DEPTH).
    #[inline(never)]
    pub(crate) fn label(&mut self, callee: &str, params: &[FieldSig<'a>], a: Arg<'a>) {
        let Some(l) = a.label() else { return };
        if params.iter().any(|p| p.name == l.text) {
            return;
        }
        let qualified = format!("{callee}.{}", l.text);
        let near = crate::nearest::closest(l.text, params.iter().map(|p| p.name));
        let nearest: Vec<String> = near.iter().map(|n| format!("{callee}.{n}")).collect();
        self.report_unknown(
            &qualified,
            &nearest.join(", "),
            l.token.start,
            l.token.end(),
        );
    }

    /// A call of declared callable or record `name` (the program's own, or
    /// a std member's qualified name) at `node`, whose callee is `at`: its
    /// resolution, exclusivity and argument count, and its type.
    #[inline(never)]
    pub fn declared_call(
        &mut self,
        node: Node<'a>,
        at: Option<Node<'a>>,
        name: &'a str,
        args: &[Arg<'a>],
    ) -> Ty {
        match self.syms.def(name) {
            Some(def) if def.is_callable() => {
                // The callee, for the effect pass to find.
                if let Some(at) = at {
                    let key = self.key(at);
                    self.out.resolutions.insert(key, Resolution::Item(def));
                }
                self.exclusivity(node, name, args);
                let Some(sig) = self.syms.callable(name) else {
                    return Ty::Unknown;
                };
                let (params, ret) = (sig.params.clone(), sig.ret.clone());
                self.arg_count(node, name, &params, args);
                ret
            }
            Some(Def::Record) => {
                if let Some(fields) = self.syms.records.get(name).cloned() {
                    self.arg_count(node, name, &fields, args);
                }
                Ty::Record(name.to_owned())
            }
            _ => Ty::Unknown,
        }
    }

    /// D-ARG-COUNT: more arguments than `params`, or a parameter without a
    /// default that no argument binds. After a misplaced positional
    /// argument (D-ARG-ORDER) an unbound parameter is not reported, since
    /// that argument may have been meant for it.
    #[inline(never)]
    pub(crate) fn arg_count(
        &mut self,
        node: Node<'a>,
        callee: &str,
        params: &[FieldSig<'a>],
        args: &[Arg<'a>],
    ) {
        let (start, end) = node.range();
        if args.len() > params.len() {
            let n = params.len();
            let takes = format!("{n} argument{}", if n == 1 { "" } else { "s" });
            let passes = args.len().to_string();
            self.report(
                Code::ArgCount,
                start,
                end,
                &[("callee", callee), ("takes", &takes), ("passes", &passes)],
            );
            return;
        }
        if first_misplaced(args).is_some() {
            return;
        }
        let bound: Vec<&str> = args
            .iter()
            .enumerate()
            .filter_map(|(i, _)| param_for(params, args, i).map(|(_, p)| p.name))
            .collect();
        let missing: Vec<String> = params
            .iter()
            .filter(|p| !p.defaulted && !bound.contains(&p.name))
            .map(|p| match p.ty {
                // A built-in parameter whose type the call decides
                // (`settile`'s tile) or the design does not state.
                Ty::Unknown => p.name.to_owned(),
                _ => format!("{}: {}", p.name, p.ty),
            })
            .collect();
        if missing.is_empty() {
            return;
        }
        let d = Diagnostic::from_catalog_also(
            Code::ArgCount,
            self.parse.span(start, end),
            &[("callee", callee), ("params", &missing.join(", "))],
        )
        .expect("08's second wording for D-ARG-COUNT");
        let d = if self.label.is_empty() {
            d
        } else {
            d.with_item(self.label.clone())
        };
        self.out.diags.push(d);
    }

    /// Types `args[i]`, an `&x` argument, as the place an assignment
    /// writes. Out of line, with no more arguments than the call needs:
    /// `typed_args` is on the nested-call recursion (tests/depth.rs).
    #[inline(never)]
    pub(crate) fn ref_argument(&mut self, args: &[Arg<'a>], i: usize) -> Ty {
        let Some(p) = args[i].place() else {
            return Ty::Unknown;
        };
        // `&x` lends x to be written, so x must be writable, as an
        // assignment's place must.
        let ty = self.place(p, true);
        if self.lent_through_chain(p) {
            return Ty::Unknown;
        }
        ty
    }
}
