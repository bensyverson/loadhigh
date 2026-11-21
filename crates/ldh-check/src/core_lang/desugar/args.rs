//! Calls, constructions and spawns: arguments put in parameter order, a
//! left-out one filled with its default's reference, a spawn's written
//! arguments each resolved to its field (part 12 ▸ The sugar table), and
//! `clamp(v, lo, hi)` made `min(max(v, lo), hi)`. The binding rule is
//! arg_binding.rs's, so the Core binds as today's checker does, and the
//! surface errors are reported in its words: D-ARG-ORDER, D-ARG-TWICE,
//! D-ARG-COUNT, and D-UNKNOWN-NAME for a label naming no parameter.

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{Hidden, Origin, Sugar};
use ldh_syntax::ast::{
    Arg as SArg, CallExpr, Expr as SExpr, Name, Node, Place as SPlace, PlaceSeg,
};

use super::Desugarer;
use crate::arg_binding::{first_misplaced, param_for};
use crate::builtins;
use crate::core_lang::stmt::StmtKind;
use crate::core_lang::tree::{Arg, Call, Callee, Expr, ExprKind, Ident, Spawn, SpawnArg};
use crate::symbols::{Def, FieldSig};
use crate::ty::Ty;

/// A callee whose parameters the desugarer knows.
struct Signature<'a> {
    /// The name its messages use: `take`, or `racer.step` for a std member.
    name: String,
    params: Vec<FieldSig<'a>>,
}

impl<'a> Desugarer<'a, '_> {
    /// A call expression; `clamp` of three plain arguments is rewritten.
    #[inline(never)]
    pub(super) fn call_expr(&mut self, c: CallExpr<'a>) -> Expr<'a> {
        let args: Vec<SArg<'a>> = c.args().collect();
        if let Some(e) = self.clamp(c, &args) {
            return e;
        }
        let sig = match c.callee() {
            Some(SExpr::Name(n)) => n.name().and_then(|n| self.signature_of(n)),
            Some(SExpr::Field(f)) => match (f.base(), f.name()) {
                (Some(SExpr::Name(b)), Some(m)) => {
                    b.name().and_then(|b| self.member_signature(b, m))
                }
                _ => None,
            },
            _ => None,
        };
        let callee = Callee::Expr(Box::new(self.opt_expr(c.callee(), c.0)));
        let call = self.call(c.0, callee, sig, &args);
        let origin = call.origin;
        Expr::new(ExprKind::Call(Box::new(call)), origin)
    }

    /// A call whose callee is a place: a call statement, or a task call
    /// under `await`.
    pub(super) fn place_call(&mut self, n: Node<'a>, p: SPlace<'a>, args: &[SArg<'a>]) -> Call<'a> {
        let sig = match (p.base(), p.segments().as_slice()) {
            (Some(b), []) => self.signature_of(b),
            (Some(b), [PlaceSeg::Field(m)]) => self.member_signature(b, *m),
            _ => None,
        };
        let callee = Callee::Place(self.place(p));
        self.call(n, callee, sig, args)
    }

    /// A call whose callee's parameters are not known here, its arguments
    /// as written.
    pub(super) fn written_call(
        &mut self,
        n: Node<'a>,
        callee: Callee<'a>,
        args: &[SArg<'a>],
    ) -> Call<'a> {
        self.call(n, callee, None, args)
    }

    fn call(
        &mut self,
        n: Node<'a>,
        callee: Callee<'a>,
        sig: Option<Signature<'a>>,
        args: &[SArg<'a>],
    ) -> Call<'a> {
        let mut origin = self.at(n);
        let values: Vec<Arg<'a>> = args.iter().map(|a| self.arg_value(*a)).collect();
        let Some(sig) = sig else {
            let args = args
                .iter()
                .zip(values)
                .map(|(a, v)| Arg::Written {
                    label: a.label().map(Ident::of),
                    value: Box::new(v),
                })
                .collect();
            return Call {
                callee,
                name: None,
                args,
                unbound: Vec::new(),
                origin,
            };
        };
        self.binding_errors(&sig.name, &sig.params, args);
        self.arg_count(n, &sig.name, &sig.params, args);
        if args.iter().any(|a| a.label().is_some()) {
            origin = origin.with_sugar(Sugar::Labels);
        }
        let mut slots: Vec<Option<Arg<'a>>> = sig.params.iter().map(|_| None).collect();
        let mut unbound = Vec::new();
        for (i, v) in values.into_iter().enumerate() {
            match param_for(&sig.params, args, i) {
                Some((p, _)) => slots[p] = Some(v),
                None => unbound.push(Arg::Written {
                    label: args[i].label().map(Ident::of),
                    value: Box::new(v),
                }),
            }
        }
        let default_origin = self
            .hidden(n, Hidden::DefaultRef)
            .with_sugar(Sugar::Default);
        let args = slots
            .into_iter()
            .zip(&sig.params)
            .map(|(slot, p)| match slot {
                Some(v) => v,
                None if p.defaulted => Arg::Default {
                    callee: sig.name.clone(),
                    param: p.name,
                    origin: default_origin,
                },
                None => Arg::Missing { param: p.name },
            })
            .collect();
        Call {
            callee,
            name: Some(sig.name),
            args,
            unbound,
            origin,
        }
    }

    fn arg_value(&mut self, a: SArg<'a>) -> Arg<'a> {
        match (a.place(), a.value()) {
            (Some(p), _) if a.is_ref() => Arg::Ref(self.place(p)),
            (_, v) => Arg::Value(self.opt_expr(v, a.0)),
        }
    }

    /// `spawn K(…) in pool`: written order kept, each argument resolved to
    /// the field it sets; no D-ARG-COUNT, since every field has a value.
    pub(super) fn spawn(
        &mut self,
        n: Node<'a>,
        kind: Option<Name<'a>>,
        args: &[SArg<'a>],
        pool: Option<Name<'a>>,
    ) -> Spawn<'a> {
        let fields = kind.and_then(|k| self.spawn_fields(k.text, pool.map(|p| p.text)));
        let kind_name = kind.map_or("", |k| k.text);
        if let Some(fs) = &fields {
            self.binding_errors(kind_name, fs, args);
        }
        let args = args
            .iter()
            .enumerate()
            .map(|(i, a)| SpawnArg {
                field: fields
                    .as_deref()
                    .and_then(|fs| param_for(fs, args, i))
                    .map(|(_, p)| p.name),
                label: a.label().map(Ident::of),
                value: self.arg_value(*a),
            })
            .collect();
        Spawn {
            kind: kind.map(Ident::of),
            args,
            pool: pool.map(Ident::of),
            origin: self.at(n).with_sugar(Sugar::SpawnArgs),
        }
    }

    /// The fields `spawn kind(…) in pool` sets: a kind's, or, where `kind`
    /// is a protocol (the root `Actor` among them) and `pool` a parameter,
    /// the protocol's and the root `Actor`'s (03 ▸ Pool parameters), as
    /// today's checker binds them (expr.rs ▸ spawn). Whether the parameter
    /// is a pool of that protocol is the elaborator's to judge.
    fn spawn_fields(&self, kind: &str, pool: Option<&str>) -> Option<Vec<FieldSig<'a>>> {
        if let Some(s) = self.syms.kinds.get(kind) {
            return Some(builtins::with_actor_fields(s.fields.clone()));
        }
        pool.filter(|p| self.scopes.get(p).is_some())?;
        let own = match self.syms.def(kind) {
            Some(Def::Protocol) => self.syms.protocols.get(kind)?.clone(),
            None if kind == "Actor" => Vec::new(),
            _ => return None,
        };
        Some(builtins::with_actor_fields(own))
    }

    /// `clamp(v, lo, hi)` as `min(max(v, lo), hi)`, when `clamp` is the
    /// built-in and its three arguments are plain values. The made nodes
    /// are copies of the call; the arguments keep their own origins.
    fn clamp(&mut self, c: CallExpr<'a>, args: &[SArg<'a>]) -> Option<Expr<'a>> {
        let Some(SExpr::Name(n)) = c.callee() else {
            return None;
        };
        let name = n.name()?;
        let plain = args.len() == 3 && args.iter().all(|a| a.label().is_none() && !a.is_ref());
        if name.text != "clamp"
            || !plain
            || self.hidden_by_local("clamp")
            || self.syms.def("clamp").is_some()
        {
            return None;
        }
        let made = self.hidden(c.0, Hidden::Copy).with_sugar(Sugar::Clamp);
        let mut values = args.iter().map(|a| self.opt_expr(a.value(), a.0));
        let (v, lo, hi) = (values.next()?, values.next()?, values.next()?);
        let inner = self.builtin_call(made, "max", made, vec![v, lo]);
        let outer = self.at(c.0).with_sugar(Sugar::Clamp);
        Some(self.builtin_call(outer, "min", made, vec![inner, hi]))
    }

    fn builtin_call(
        &self,
        origin: Origin,
        name: &'static str,
        callee_origin: Origin,
        args: Vec<Expr<'a>>,
    ) -> Expr<'a> {
        let callee = Expr::new(ExprKind::Builtin(name), callee_origin);
        let args = args
            .into_iter()
            .map(|e| Arg::Written {
                label: None,
                value: Box::new(Arg::Value(e)),
            })
            .collect();
        let call = Call {
            callee: Callee::Expr(Box::new(callee)),
            name: None,
            args,
            unbound: Vec::new(),
            origin,
        };
        Expr::new(ExprKind::Call(Box::new(call)), origin)
    }

    /// The parameters a call of bare `name` binds, as args.rs ▸ params_of
    /// finds them: a callable's, a record's fields, a built-in's fixed
    /// signature, or an imported std member's; None where a local or an
    /// owner's field hides the name, or nothing is known.
    fn signature_of(&self, name: Name<'a>) -> Option<Signature<'a>> {
        if self.hidden_by_local(name.text) {
            return None;
        }
        match self.syms.def(name.text) {
            None => builtins::signature(name.text)
                .filter(|_| builtins::CALLABLES.contains(&name.text))
                .map(|(params, _)| Signature {
                    name: name.text.to_owned(),
                    params,
                }),
            Some(Def::Imported) => {
                let modules = self.syms.imports.get(name.text)?;
                let [(_, module)] = modules.as_slice() else {
                    return None;
                };
                self.syms.std_module(module)?;
                let (q, _) = self.syms.std_member(module, name.text)?;
                self.declared(q)
            }
            Some(_) => self.declared(name.text),
        }
    }

    /// The parameters of std member `base.member`, when `base` is a module.
    fn member_signature(&self, base: Name<'a>, member: Name<'a>) -> Option<Signature<'a>> {
        if self.hidden_by_local(base.text) || self.syms.def(base.text) != Some(Def::Module) {
            return None;
        }
        self.syms.std_module(base.text)?;
        let (q, _) = self.syms.std_member(base.text, member.text)?;
        self.declared(q)
    }

    /// A declared callable's or record's parameters, by its full name.
    fn declared(&self, name: &str) -> Option<Signature<'a>> {
        let params = match self.syms.def(name)? {
            d if d.is_callable() => self.syms.callable(name)?.params.clone(),
            Def::Record => self.syms.records.get(name)?.clone(),
            _ => return None,
        };
        Some(Signature {
            name: name.to_owned(),
            params,
        })
    }

    /// D-ARG-ORDER, D-ARG-TWICE and a label naming no parameter, as
    /// arg_binding.rs and args.rs ▸ label word them.
    /// `emit E(args)`: against E's declaration, each argument bound to the
    /// value it names, as a call's is to its parameter (rulings ▸
    /// Eighty-first round 4), a label's errors reported as a call's; as
    /// written where E is not declared or the count differs, which the
    /// elaborator refuses.
    pub(super) fn emit(&mut self, n: Node<'a>) -> StmtKind<'a> {
        let event = n.words().nth(1);
        let sargs = super::args_of(n);
        let mut args: Vec<Arg<'a>> = sargs
            .iter()
            .map(|a| Arg::Written {
                label: a.label().map(Ident::of),
                value: Box::new(Arg::Value(self.opt_expr(a.value(), a.0))),
            })
            .collect();
        if let Some(params) = event.and_then(|e| self.syms.events.get(e.text)) {
            let name = event.map_or("", |e| e.text);
            self.binding_errors(name, params, &sargs);
            let order: Option<Vec<usize>> = (0..sargs.len())
                .map(|i| param_for(params, &sargs, i).map(|(p, _)| p))
                .collect();
            if let Some(order) = order.filter(|o| o.len() == params.len()) {
                let mut slots: Vec<Option<Arg<'a>>> = params.iter().map(|_| None).collect();
                for (a, p) in args.drain(..).zip(order) {
                    slots[p] = Some(a);
                }
                args = slots.into_iter().flatten().collect();
            }
        }
        StmtKind::Emit {
            event: event.map(Ident::of),
            args,
        }
    }

    fn binding_errors(&mut self, callee: &str, params: &[FieldSig<'a>], args: &[SArg<'a>]) {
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
            if let Some(d) = self.diags.last_mut() {
                *d = crate::arg_binding::with_order_fix(d.clone(), self.parse, params, args);
            }
        }
        for (i, a) in args.iter().enumerate() {
            let Some(l) = a.label() else { continue };
            match params.iter().find(|p| p.name == l.text) {
                Some(p) if param_for(params, args, i).is_none() => {
                    self.report(
                        Code::ArgTwice,
                        l.token.start,
                        l.token.end(),
                        &[("callee", callee), ("param", p.name)],
                    );
                }
                Some(_) => {}
                None => self.unknown_label(callee, params, l),
            }
        }
    }

    fn unknown_label(&mut self, callee: &str, params: &[FieldSig<'a>], l: Name<'a>) {
        let qualified = format!("{callee}.{}", l.text);
        let near = crate::nearest::closest(l.text, params.iter().map(|p| p.name));
        let nearest: Vec<String> = near.iter().map(|n| format!("{callee}.{n}")).collect();
        let (start, end) = (l.token.start, l.token.end());
        if nearest.is_empty() {
            let d = Diagnostic::from_catalog_also(
                Code::UnknownName,
                self.parse.span(start, end),
                &[("name", &qualified)],
            )
            .expect("08's second wording for D-UNKNOWN-NAME");
            self.push(d);
        } else {
            let nearest = nearest.join(", ");
            self.report(
                Code::UnknownName,
                start,
                end,
                &[("name", &qualified), ("nearest", &nearest)],
            );
        }
    }

    /// D-ARG-COUNT, as args.rs ▸ arg_count words it: more arguments than
    /// parameters, or a parameter with no default left unbound (not after a
    /// misplaced argument, which may have been meant for it).
    fn arg_count(&mut self, n: Node<'a>, callee: &str, params: &[FieldSig<'a>], args: &[SArg<'a>]) {
        let (start, end) = n.range();
        if args.len() > params.len() {
            let k = params.len();
            let takes = format!("{k} argument{}", if k == 1 { "" } else { "s" });
            let passes = args.len().to_string();
            // The remedy names the signature (diagnostics audit ▸ Part 1);
            // which argument to drop is the author's.
            let sig: Vec<String> = params.iter().map(shown_param).collect();
            let extra = if args.len() - k == 1 {
                "the extra argument"
            } else {
                "the extra arguments"
            };
            let d = Diagnostic::from_catalog(
                Code::ArgCount,
                self.parse.span(start, end),
                &[("callee", callee), ("takes", &takes), ("passes", &passes)],
            )
            .expect("08's template for D-ARG-COUNT")
            .with_remedy(format!("{callee} takes ({}): drop {extra}", sig.join(", ")));
            self.push(d);
            return;
        }
        if first_misplaced(args).is_some() {
            return;
        }
        let bound: Vec<&str> = (0..args.len())
            .filter_map(|i| param_for(params, args, i).map(|(_, p)| p.name))
            .collect();
        let missing: Vec<String> = params
            .iter()
            .filter(|p| !p.defaulted && !bound.contains(&p.name))
            .map(shown_param)
            .collect();
        if missing.is_empty() {
            return;
        }
        let missing = missing.join(", ");
        let d = Diagnostic::from_catalog_also(
            Code::ArgCount,
            self.parse.span(start, end),
            &[("callee", callee), ("params", &missing)],
        )
        .expect("08's second wording for D-ARG-COUNT")
        .with_remedy(format!("pass {missing}"));
        self.push(d);
    }
}

/// A parameter as D-ARG-COUNT names it: `b: u8`, or its name alone where
/// its type is unknown.
fn shown_param(p: &FieldSig<'_>) -> String {
    match p.ty {
        Ty::Unknown => p.name.to_owned(),
        _ => format!("{}: {}", p.name, p.ty),
    }
}
