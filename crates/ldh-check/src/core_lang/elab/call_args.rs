//! A call's arguments against its parameters (design part 12 ▸
//! Positions: an argument is `Exactly(parameter type)`, an `&p` argument
//! `place(p)` of exactly the parameter's type, 03:75), and the calls this
//! leaf cannot type yet, as defects after their arguments.

use ldh_diag::Code;
use ldh_ir::ast::{Arg as IrArg, Expr as Typed, ExprKind as TKind, Link, Origin, Span, Type};

use super::super::tree::{Arg, Call, Expr, ExprKind};
use super::calls::Param;
use super::place::Access;
use super::work::Upstream;
use super::{Elab, Reported, Site, Val, Want};

impl<'a> Elab<'a, '_> {
    /// `c`'s arguments, in parameter order, against `params`: each value
    /// `Exactly(parameter type)`, each `&p` exactly its parameter's type, a
    /// left-out one its default's reference. Arguments that bind no
    /// parameter are typed for their own errors; the desugarer reported
    /// theirs (D-ARG-COUNT and kin), so the call stands after them.
    pub(super) fn bound_args(
        &mut self,
        c: &Call<'a>,
        callee: &str,
        params: &[Param],
    ) -> Result<Vec<IrArg>, Reported> {
        let mut why: Option<Reported> = None;
        let mut out = Vec::new();
        // The arguments as written, which a lent chain's remedy counts.
        let written = c
            .args
            .iter()
            .filter(|a| !matches!(a, Arg::Default { .. } | Arg::Missing { .. }))
            .count()
            + c.unbound.len();
        for (i, (a, p)) in c.args.iter().zip(params).enumerate() {
            let at = ArgAt {
                callee,
                written,
                args: &c.args,
                params,
                i,
            };
            match self.bound_arg(a, p, &at) {
                Ok(arg) => out.push(arg),
                Err(w) => why = why.or(Some(w)),
            }
        }
        for a in &c.unbound {
            let _ = self.loose_arg(a);
            why = why.or(Some(Reported::upstream(Upstream::Parser)));
        }
        if c.args.len() != params.len() && why.is_none() {
            why = Some(self.defect(
                c.origin,
                format!("{callee}'s arguments do not match its parameters"),
            ));
        }
        match why {
            Some(w) => Err(w),
            None => Ok(out),
        }
    }

    fn bound_arg(&mut self, a: &Arg<'a>, p: &Param, at: &ArgAt<'_, 'a>) -> Result<IrArg, Reported> {
        let (callee, written) = (at.callee, at.written);
        // A declared parameter or field whose written type failed, which its
        // declaration reported: poison, the argument typed for its own
        // errors (calls.rs ▸ declared_call, construction).
        if p.ty == Some(Type::Error) {
            let _ = self.loose_arg(a);
            return Err(super::stmts::refused_type());
        }
        let Some(ty) = p.ty.clone() else {
            let _ = self.loose_arg(a);
            return Err(self.defect(
                self.arg_origin(a),
                format!("no type for parameter {} of {callee}", p.name),
            ));
        };
        match a {
            Arg::Value(e) if !p.inout => {
                match self.check(e, &Want::Exactly(ty, Site::argument(&p.name, callee))) {
                    Val::Typed(e) => Ok(IrArg::Value(e)),
                    Val::Unknown { why, .. } => Err(why),
                    v => Err(self.defect(v.origin(), "an argument left untyped".to_owned())),
                }
            }
            Arg::Ref(place) if p.inout => {
                if let Some(why) = self.lent_through_chain(place, callee, written) {
                    self.pooled_single_lent(place);
                    return Err(why);
                }
                let place = self.place(place, Access::Write)?;
                if let Some(why) = self.lent_register_read(&place) {
                    return Err(why);
                }
                if place.ty != ty {
                    return Err(self.inout_mismatch(&ty, &place, &p.name, callee));
                }
                Ok(IrArg::Inout(place))
            }
            Arg::Default { origin, .. } => match p.default {
                Some(of) => Ok(IrArg::Value(Typed {
                    ty,
                    origin: *origin,
                    kind: TKind::Default(of),
                })),
                None => Err(self.defect(*origin, "a default with no owner".to_owned())),
            },
            Arg::Value(e) if p.inout => Err(self.unmarked_inout(e, &p.name, &ty, at)),
            // D-ARG-COUNT, the desugarer's.
            Arg::Missing { .. } => Err(Reported::upstream(Upstream::Parser)),
            Arg::Written { value, .. } => self.bound_arg(value, p, at),
            a => {
                let _ = self.loose_arg(a);
                Err(self.lent_to_value(a, (&p.name, callee), &ty))
            }
        }
    }

    /// D-TYPE-MISMATCH for an `&p` argument not exactly its `inout`
    /// parameter's type `want` (08 Revision 74).
    fn inout_mismatch(
        &mut self,
        want: &Type,
        place: &ldh_ir::ast::Place,
        param: &str,
        callee: &str,
    ) -> Reported {
        let (want_text, got) = (self.decls.name(want), self.decls.name(&place.ty));
        let expr = format!("&{}", self.text(place.origin));
        let site = format!("argument {param} of {callee}");
        let d = self
            .catalog(
                Code::TypeMismatch,
                place.origin,
                &[("want", &want_text), ("place", &site), ("got", &got), ("expr", &expr)],
            )
            .with_remedy(format!(
                "pass a place of type {want_text}: inout writes through it, so its type must be exactly the parameter's"
            ));
        self.report(d)
    }

    /// D-INOUT-UNMARKED for a value `e` bound to `inout` parameter `param`
    /// of type `want` (03 ▸ Parameters: the call site marks it), after `e`
    /// is typed for its own errors; a value an earlier error left Unknown
    /// is that error's alone. The fix writes the `&` where `e` is a place
    /// as written. Out of line: `bound_arg` is on the nested-call cycle
    /// (project/gotchas.md).
    #[inline(never)]
    fn unmarked_inout(
        &mut self,
        e: &Expr<'a>,
        param: &str,
        want: &Type,
        at: &ArgAt<'_, 'a>,
    ) -> Reported {
        let callee = at.callee;
        let typed = match self.synth(e) {
            Val::Unknown { why, .. } => return why,
            v => match self.settle(v) {
                Val::Typed(t) => Some(t),
                _ => None,
            },
        };
        let ty = self.decls.name(want);
        let place = written_place(e).then(|| self.place_text(e));
        let arg = place
            .clone()
            .unwrap_or_else(|| self.text(e.origin).to_owned());
        let args = [
            ("callee", callee),
            ("param", param),
            ("ty", ty.as_str()),
            ("arg", arg.as_str()),
        ];
        let overlap = self.lent_overlap(e).cloned();
        let lent = typed.as_ref().map(|t| match self.lendable(e, t, want) {
            Lend::Fits if self.lent_beside(at) => Lend::Beside,
            Lend::Fits => match &overlap {
                Some(crate::effects::Lent::Written(w)) => Lend::Written(w.to_string()),
                Some(crate::effects::Lent::Read(r)) => Lend::Read(r.to_string()),
                None => Lend::Fits,
            },
            l => l,
        });
        let d = match (place, lent) {
            // 08: fixable where `&` before it makes a place `inout` takes:
            // one that may be written, of exactly the parameter's type.
            (Some(place), Some(Lend::Fits)) => {
                let written = self.parenthesized_origin(e.origin);
                let d = self.catalog(Code::InoutUnmarked, e.origin, &args);
                // `&` takes a name, so a place written in parentheses is
                // written again without them: `bump((x))` is `bump(&x)`.
                let fixed = if written == e.origin && self.text(e.origin) == place {
                    let at = Span {
                        end: e.origin.span.start,
                        ..e.origin.span
                    };
                    d.with_fix(self.span(e.origin.file.0, at), "", "&")
                } else {
                    let at = self.span(written.file.0, written.span);
                    let src = self.files[written.file.0 as usize].source();
                    let old = src[written.span.start as usize..written.span.end as usize].to_owned();
                    d.with_fix(at, old, format!("&{place}"))
                };
                fixed.expect("D-INOUT-UNMARKED is fixable at a place")
            }
            // 08 D-EXCLUSIVITY: marked, it would alias another argument.
            (Some(_), Some(Lend::Beside)) => self
                .catalog(Code::InoutUnmarked, e.origin, &args)
                .with_remedy(format!(
                    "pass a place no other argument of {callee} names: inout may not overlap another argument"
                )),
            // 08 D-EXCLUSIVITY: marked, it would alias the callee's own write.
            (Some(_), Some(Lend::Written(written))) => self
                .catalog(Code::InoutUnmarked, e.origin, &args)
                .with_remedy(format!(
                    "pass a place {callee} does not write itself: {callee} writes {written}, and inout may not overlap it"
                )),
            // Question 272 (1): marked, it would be written under the
            // callee's own read.
            (Some(_), Some(Lend::Read(read))) => self
                .catalog(Code::InoutUnmarked, e.origin, &args)
                .with_remedy(format!(
                    "pass a place {callee} does not read: {callee} reads {read}, and inout may not overlap it"
                )),
            (Some(_), Some(Lend::OtherType)) => self
                .catalog(Code::InoutUnmarked, e.origin, &args)
                .with_remedy(format!(
                    "pass a place of type {ty}: inout writes through it, so its type must be exactly the parameter's"
                )),
            _ => {
                let v = if arg == "v" { "v2" } else { "v" };
                self.catalog_also(Code::InoutUnmarked, e.origin, &args)
                    .with_remedy(format!(
                        "keep the value in a var on the line before, var {v} = {arg}, and pass &{v}"
                    ))
            }
        };
        self.report(d)
    }

    /// Place `e` (a [`written_place`]) as `&` may mark it: its steps
    /// without the parentheses the Core dropped, each index as written.
    fn place_text(&self, e: &Expr<'a>) -> String {
        match &e.kind {
            ExprKind::Field(base, f) => format!("{}.{}", self.place_text(base), f.text),
            ExprKind::Index(base, ix) => format!(
                "{}[{}]",
                self.place_text(base),
                self.text(self.parenthesized_origin(ix.origin))
            ),
            _ => self.text(e.origin).to_owned(),
        }
    }

    /// Whether written place `e`, typed `t`, may be lent to an `inout`
    /// parameter of `t`'s type as `place(p)` judges a write (place.rs,
    /// place_base.rs), without reporting: a `let`, a binder, a read-only
    /// parameter, a constant, a ROM row's field, a protocol's marked field
    /// and a read-only built-in may not be written. Returns `NotWritable`
    /// for a value that is no written place.
    fn lendable(&self, e: &Expr<'a>, t: &Typed, want: &Type) -> Lend {
        use super::super::resolve::Res;
        use crate::symbols::Def;
        if !written_place(e) {
            return Lend::NotWritable;
        }
        let mut through_actor = false;
        let (mut at, mut ty) = (e, t);
        loop {
            match (&at.kind, &ty.kind) {
                (ExprKind::Field(eb, f), TKind::Field { base, .. }) => {
                    match &base.ty {
                        Type::Row(..) => return Lend::NotWritable,
                        Type::Protocol(_)
                            if self.decls.field(&base.ty, f.text).is_some_and(|f| f.marked) =>
                        {
                            return Lend::NotWritable;
                        }
                        Type::Kind(_) | Type::Protocol(_) => through_actor = true,
                        _ => {}
                    }
                    (at, ty) = (eb, base);
                }
                (ExprKind::Index(eb, _), TKind::Index { base, .. }) => (at, ty) = (eb, base),
                _ => break,
            }
        }
        // What is left is the root name, or a scene's, background's or
        // sprite's field the typed AST names at once (`Level.won`).
        let has_steps = !matches!(at.kind, ExprKind::Name(_));
        let mut root = at;
        while let ExprKind::Field(b, _) | ExprKind::Index(b, _) = &root.kind {
            root = b;
        }
        let ExprKind::Name(name) = root.kind else {
            return Lend::NotWritable;
        };
        let Some(&res) = self.names.by_origin.get(&root.origin) else {
            return Lend::NotWritable;
        };
        let narrowed = self.narrowed_as(res).is_some();
        let writable = match res {
            Res::Local(s) | Res::Temp(s) => {
                through_actor || (!narrowed && !self.frame.fixed.contains(&s))
            }
            Res::Param(i) => {
                through_actor
                    || (!narrowed
                        && self
                            .frame
                            .param_names
                            .get(i as usize)
                            .is_some_and(|(_, inout)| *inout))
            }
            Res::Item(Def::Var) => !narrowed,
            Res::Item(Def::Const) => through_actor,
            Res::OwnerField | Res::ActorField | Res::SelfActor => true,
            Res::Item(Def::Scene | Def::Kind | Def::Asset(crate::ty::AssetKind::Sprite)) => {
                has_steps || through_actor
            }
            Res::Builtin => name == "camera" || (name == "bg" && has_steps),
            _ => false,
        };
        match (writable, t.ty == *want) {
            (false, _) => Lend::NotWritable,
            (true, true) => Lend::Fits,
            (true, false) => Lend::OtherType,
        }
    }

    /// An argument typed for its own errors only.
    pub(super) fn loose_arg(&mut self, a: &Arg<'a>) -> Option<Reported> {
        match a {
            // A form only its parameter could type (`.one`, a tuple, a
            // list, `none`) is no fault of its own where no parameter takes it
            // (one fault, one error).
            Arg::Value(e) if super::error_nodes::needs_its_place(e) => {
                Some(super::stmts::refused_type())
            }
            // `rand(a, b)`: its bounds judged alone, never asked for the
            // type no parameter gives (review rv89 F2).
            Arg::Value(e) if super::operands::needs_context(e) => {
                self.judged_alone(e);
                Some(super::stmts::refused_type())
            }
            Arg::Value(e) => match self.synth(e) {
                Val::Unknown { why, .. } => Some(why),
                v => {
                    let _ = self.settle(v);
                    None
                }
            },
            Arg::Ref(p) => self.place(p, Access::Read).err(),
            Arg::Written { value, .. } => self.loose_arg(value),
            Arg::Default { .. } | Arg::Missing { .. } => None,
        }
    }

    /// Every argument of `c` typed for its own errors.
    pub(super) fn drop_args(&mut self, c: &Call<'a>) {
        for a in c.args.iter().chain(&c.unbound) {
            let _ = self.loose_arg(a);
        }
    }

    pub(super) fn arg_origin(&self, a: &Arg<'a>) -> Origin {
        match a {
            Arg::Value(e) => e.origin,
            Arg::Ref(p) => p.origin,
            Arg::Default { origin, .. } => *origin,
            Arg::Written { value, .. } => self.arg_origin(value),
            Arg::Missing { .. } => Origin::hidden(
                ldh_ir::ast::FileId(0),
                ldh_ir::ast::Span { start: 0, end: 0 },
                ldh_ir::ast::Hidden::Implied,
            ),
        }
    }

    /// D-REGISTER-WRITE-ONLY where `place`, lent `inout`, is a write-only
    /// register, and D-PALETTE-WRITE-ONLY where it is `bg.pal`: the callee
    /// reads what it is lent (rulings ▸ Seventieth round 3, Hundred-twenty-
    /// sixth round 1).
    #[inline(never)]
    fn lent_register_read(&mut self, place: &ldh_ir::ast::Place) -> Option<Reported> {
        use ldh_ir::ast::{BuiltinValue, Name, PlaceBase};
        let r = match &place.base {
            PlaceBase::Name(Name::Register(r)) => r,
            PlaceBase::Name(Name::Builtin(BuiltinValue::BgPal)) => {
                return Some(self.bg_pal_read(place.origin));
            }
            _ => return None,
        };
        let reg = ldh_std::reg::REGISTERS.get(r.index())?;
        let q = format!("{}.{}", ldh_std::Module::Reg.name(), reg.name);
        self.write_only_read(&q, reg.access, place.origin)
    }

    /// `m.f(…)` whose receiver `base` is a name the resolver found nothing
    /// for (`sound.pitch(2)` in a file without `use std.sound`): Unknown
    /// after its D-UNKNOWN-NAME, the one report; None for any other.
    #[inline(never)]
    pub(super) fn unknown_receiver(&mut self, c: &Call<'a>, base: &Expr<'a>) -> Option<Val> {
        if !matches!(base.kind, ExprKind::Name(_))
            || self.names.by_origin.contains_key(&base.origin)
        {
            return None;
        }
        let Val::Unknown { why, .. } = self.synth(base) else {
            return None;
        };
        self.drop_args(c);
        Some(Val::unknown(c.origin, why))
    }

    pub(super) fn not_callable(&mut self, c: &Call<'a>, what: &str) -> Val {
        self.drop_args(c);
        let why = self.defect(c.origin, format!("not yet elaborated: {what}"));
        Val::unknown(c.origin, why)
    }
}

/// Where an argument stands in its call: the callee's name, how many
/// arguments are written, and the call's arguments in parameter order with
/// their parameters, this one at `i`.
pub(super) struct ArgAt<'x, 'a> {
    pub callee: &'x str,
    pub written: usize,
    pub args: &'x [Arg<'a>],
    pub params: &'x [Param],
    pub i: usize,
}

/// What `&` before an argument bound to an `inout` parameter would lend.
#[derive(Clone, PartialEq, Eq)]
enum Lend {
    /// A place that may be written, of exactly the parameter's type.
    Fits,
    /// A place that may be written, of another type (D-TYPE-MISMATCH once
    /// marked).
    OtherType,
    /// A place that fits but overlaps another argument of the call
    /// (D-EXCLUSIVITY once marked; call_alias.rs).
    Beside,
    /// A place that fits but that the callee writes otherwise, its
    /// callees' writes included (D-EXCLUSIVITY once marked; call_alias.rs
    /// ▸ lent_overlap): the write.
    Written(String),
    /// A place that fits but that the callee reads, its callees' reads
    /// included (D-EXCLUSIVITY's third wording once marked): the read.
    Read(String),
    /// A value, or a place no write may reach.
    NotWritable,
}

/// Whether `e` is a place as its author wrote it: a name with field and
/// index steps after it, none hidden, so writing `&` before it lends it.
fn written_place(e: &Expr<'_>) -> bool {
    if !matches!(e.origin.link, Link::Cst(_)) {
        return false;
    }
    match &e.kind {
        ExprKind::Name(_) => true,
        ExprKind::Field(base, _) | ExprKind::Index(base, _) => written_place(base),
        _ => false,
    }
}

/// The value of a written argument (`Written { value: Value(e) }`), or of a
/// plain one.
pub(super) fn written_value<'x, 'a>(a: &'x Arg<'a>) -> Option<&'x Expr<'a>> {
    match a {
        Arg::Value(e) => Some(e),
        Arg::Written { value, .. } => written_value(value),
        _ => None,
    }
}
