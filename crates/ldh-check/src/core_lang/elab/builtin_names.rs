//! The built-in values a name or a member reads (rulings ▸ Sixty-second
//! round): `it` inside `any`/`all`'s predicate, `line` in a raster band,
//! `tear`, `lag` and `oam.max_per_line` in a test, and the names that are
//! no value (`screen`, `fixed`, plain `bg`, `oam`, and bare `held`,
//! `pressed`, `released`), D-TYPE-AS-VALUE. And the root `Actor` looks a
//! kind with no sprite does not have (Sixty-first round 2).

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{
    Builtin, BuiltinValue, Expr as Typed, ExprKind as TKind, Name, Origin, ProtocolId, Type,
};

use super::super::resolve::Res;
use super::super::tree::{Call, Expr, ExprKind, Ident, Place, PlaceBase};
use super::{Elab, Region, Reported, Site, Val, Want};
use crate::symbols::Def;

/// What a name that is no value is, and what to write instead.
fn no_value(name: &str) -> Option<(&'static str, String)> {
    Some(match name {
        "held" | "pressed" | "released" => (
            "a set of buttons",
            format!("read one button of it, {name}.left"),
        ),
        "screen" => (
            "a test statement's word",
            "use it in a test statement".to_owned(),
        ),
        "fixed" => ("where fixed text goes", "write text … on fixed".to_owned()),
        "bg" => (
            "where text goes and what clear clears",
            "set its palette, bg.pal = NAME, or clear it, clear(bg)".to_owned(),
        ),
        "oam" => (
            "a test's view of the sprites",
            "read oam.max_per_line in a test".to_owned(),
        ),
        _ => return None,
    })
}

impl<'a> Elab<'a, '_> {
    /// Built-in `text` read as a value at `origin`, where this file types
    /// it; None for the rest (names.rs ▸ name_type).
    #[inline(never)]
    pub(super) fn builtin_name(&mut self, text: &str, origin: Origin) -> Option<Val> {
        let typed = |v: BuiltinValue, ty: Type| {
            Val::Typed(Typed {
                ty,
                origin,
                kind: TKind::Name(Name::Builtin(v)),
            })
        };
        Some(match text {
            "it" => self.it_value(origin),
            // Inside an actor `self` resolves to it (Res::SelfActor).
            "self" => self.self_outside_actor(origin),
            "line" if self.frame.region == Region::Band => typed(BuiltinValue::Line, Type::U8),
            "line" => {
                let d = self.custom(
                    Code::UnknownName,
                    origin,
                    "line is the scanline, which only a raster band's expression reads",
                    "read line in a raster band, as an index: road[line]",
                );
                Val::unknown(origin, self.report(d))
            }
            "tear" | "lag" if self.frame.region == Region::Test => {
                let v = if text == "tear" {
                    BuiltinValue::Tear
                } else {
                    BuiltinValue::Lag
                };
                typed(v, Type::U16)
            }
            "tear" | "lag" => {
                let why = self.test_only(text, origin);
                Val::unknown(origin, why)
            }
            n if let Some(v) = self.bare_look(n, origin) => v,
            n => {
                let (what, remedy) = no_value(n)?;
                let message = format!("{n} is {what}, not a value");
                let d = self.custom(Code::TypeAsValue, origin, &message, &remedy);
                Val::unknown(origin, self.report(d))
            }
        })
    }

    /// `it`: the pool's element inside the predicate of the one `any` or
    /// `all` it stands in; D-UNKNOWN-NAME outside, and refused inside one
    /// nested in another, where a reader cannot tell which pool it names.
    fn it_value(&mut self, origin: Origin) -> Val {
        match self.it_pools.as_slice() {
            [] => {
                let d = self.catalog_also(Code::UnknownName, origin, &[("name", "it")]);
                Val::unknown(origin, self.report(d))
            }
            [ty] => Val::Typed(Typed {
                ty: ty.clone(),
                origin,
                kind: TKind::Name(Name::Builtin(BuiltinValue::It)),
            }),
            _ => {
                let d = self.custom(
                    Code::AmbiguousName,
                    origin,
                    "it inside an any or all nested in another could name either pool",
                    "name the element with a loop: for e in pool { … }",
                );
                Val::unknown(origin, self.report(d))
            }
        }
    }

    /// `any(pool, pred)` or `all(pool, pred)` (03:48): `pred` a `bool` with
    /// `it` the pool's element; the result a `bool`.
    #[inline(never)]
    pub(super) fn any_all(
        &mut self,
        origin: Origin,
        b: Builtin,
        (pool, pred): (&Expr<'a>, &Expr<'a>),
    ) -> Val {
        let word = if b == Builtin::Any { "any" } else { "all" };
        // A protocol's live conformers, `any(G, …)` (03 ▸ Protocols): its
        // name is the pool, read nowhere else as a value.
        let p = match self.protocol_named(pool) {
            Some(Ok(q)) => Val::Typed(Typed {
                ty: Type::ProtocolPool(q),
                origin: pool.origin,
                kind: TKind::Name(Name::Protocol(q)),
            }),
            Some(Err(why)) => Val::unknown(pool.origin, why),
            None => self.synth(pool),
        };
        let (p, elem) = match p {
            // An array's `it` is a copy of each element, as `for x in arr`
            // binds it (rulings ▸ Sixty-seventh round 4 (6)).
            Val::Typed(e) => match super::pool_params::pool_member(&e.ty).or(match &e.ty {
                Type::Array(elem, _) => Some((**elem).clone()),
                _ => None,
            }) {
                Some(member) => (Val::Typed(e), member),
                None => {
                    let t = &e.ty;
                    let t = self.decls.name(t);
                    let why = self.defect(origin, format!("not yet elaborated: {word} over a {t}"));
                    return Val::unknown(origin, why);
                }
            },
            // Not typed after the pool's error or defect (a protocol's
            // conformers, `any(Pushable, …)`, have no value yet): `it` there
            // has no type to take.
            v => return self.poisoned_parts(origin, &[v]),
        };
        self.it_pools.push(elem);
        let test = self.check(pred, &Want::Bool(Site::argument("pred", word)));
        self.it_pools.pop();
        match (p, test) {
            (Val::Typed(p), Val::Typed(t)) => Val::Typed(Typed {
                ty: Type::BOOL,
                origin,
                kind: TKind::Call(ldh_ir::ast::Call {
                    callee: ldh_ir::ast::Callee::Builtin(b),
                    args: vec![ldh_ir::ast::Arg::Value(p), ldh_ir::ast::Arg::Value(t)],
                }),
            }),
            (p, t) => self.poisoned_parts(origin, &[p, t]),
        }
    }

    /// The protocol `e` names, the program's own (`G`) or a std module's,
    /// brought bare or named `m.P` (03 Revision 107; review rv52 F4), as
    /// `for a in G` and `any(G, …)` walk it; None where `e` names none.
    #[inline(never)]
    pub(super) fn protocol_named(&mut self, e: &Expr<'a>) -> Option<Result<ProtocolId, Reported>> {
        let std_protocol = match &e.kind {
            ExprKind::Name(n) => self.imported_member(n),
            ExprKind::Field(base, f) => self.std_member_of(base, f.text),
            _ => None,
        };
        let q = match std_protocol {
            Some((q, Def::Protocol)) => q,
            _ => {
                let ExprKind::Name(n) = e.kind else {
                    return None;
                };
                let res @ Res::Item(Def::Protocol) = *self.names.by_origin.get(&e.origin)? else {
                    return None;
                };
                self.resolved(e.origin, res);
                n
            }
        };
        Some(match self.decls.protocols.id(q) {
            Some(pid) => Ok(ProtocolId(pid)),
            None => Err(self.defect(e.origin, format!("no protocol {q}"))),
        })
    }

    /// `clear(fixed)` or `clear(bg)`: the layer, a word and no value, is
    /// the built-in's operand (`Builtin::Clear`), and the call has no
    /// result; any other argument is D-TYPE-MISMATCH, and another count
    /// D-ARG-COUNT.
    #[inline(never)]
    pub(super) fn clear_call(&mut self, origin: Origin, args: &[&Expr<'a>]) -> Val {
        let [arg] = args else {
            for a in args {
                let _ = self.synth(a);
            }
            let passes = args.len().to_string();
            let d = self.catalog(
                Code::ArgCount,
                origin,
                &[
                    ("callee", "clear"),
                    ("takes", "1 argument"),
                    ("passes", &passes),
                ],
            );
            return Val::unknown(origin, self.report(d));
        };
        if let super::super::tree::ExprKind::Name(n) = arg.kind
            && let Some(&res) = self.names.by_origin.get(&arg.origin)
            && res == super::super::resolve::Res::Builtin
            && let Some(layer) = match n {
                "bg" => Some(ldh_ir::ast::Layer::Bg),
                "fixed" => Some(ldh_ir::ast::Layer::Fixed),
                _ => None,
            }
        {
            self.resolved(arg.origin, res);
            return Val::Typed(Typed {
                ty: Type::Unit,
                origin,
                kind: TKind::Call(ldh_ir::ast::Call {
                    callee: ldh_ir::ast::Callee::Builtin(Builtin::Clear(layer)),
                    args: Vec::new(),
                }),
            });
        }
        let v = self.synth(arg);
        let e = match self.settle(v) {
            Val::Typed(e) => e,
            v => return self.poisoned_parts(origin, &[v]),
        };
        let got = self.decls.name(&e.ty);
        let text = self.text(e.origin).to_owned();
        let d = self.catalog(
            Code::TypeMismatch,
            e.origin,
            &[
                ("want", "bg or fixed"),
                ("place", "argument layer of clear"),
                ("got", &got),
                ("expr", &text),
            ],
        );
        Val::unknown(origin, self.report(d))
    }

    /// `oam.m`: `oam.max_per_line`, an integer a test reads; D-TEST-ONLY
    /// outside a test, D-UNKNOWN-NAME for any other member (07 ▸ Tests).
    #[inline(never)]
    pub(super) fn oam_member(&mut self, origin: Origin, at: Origin, m: &str) -> Val {
        if m != "max_per_line" {
            let near = vec!["oam.max_per_line".to_owned()];
            let why = self.unknown_named(&format!("oam.{m}"), &near, at);
            return Val::unknown(origin, why);
        }
        if self.frame.region != Region::Test {
            let why = self.test_only("oam.max_per_line", origin);
            return Val::unknown(origin, why);
        }
        Val::Typed(Typed {
            ty: Type::U8,
            origin,
            kind: TKind::Name(Name::Builtin(BuiltinValue::OamMaxPerLine)),
        })
    }

    /// `p.m(…)` as a statement where `p` is the built-in `oam` or `bg`, a
    /// ring method's name among the members (`oam.push(1)`, `bg.pop()`), as
    /// [`Self::builtin_member_call`] gives it; None for any other place.
    #[inline(never)]
    pub(super) fn builtin_place_call(
        &mut self,
        c: &Call<'a>,
        p: &Place<'a>,
        m: Ident<'a>,
    ) -> Option<Val> {
        if let (PlaceBase::Name(id), [_]) = (p.base, p.segs.as_slice())
            && matches!(id.text, "oam" | "bg")
            && self.names.by_origin.get(&p.origin) == Some(&Res::Builtin)
        {
            return Some(self.builtin_member_call(c, p.origin, id.text, m));
        }
        None
    }

    /// `oam.m(…)` or `bg.m(…)`, the base resolved at `base`: D-UNKNOWN-NAME
    /// for a member neither has, `oam.drawn_within` among them, refused
    /// until a drawn-object observable is designed (rulings ▸ Eightieth
    /// round 1). Neither built-in has a callable member.
    #[inline(never)]
    pub(super) fn builtin_member_call(
        &mut self,
        c: &Call<'a>,
        base: Origin,
        n: &str,
        m: Ident<'a>,
    ) -> Val {
        self.resolved(base, Res::Builtin);
        self.drop_args(c);
        let known = if n == "oam" { "max_per_line" } else { "pal" };
        if m.text != known {
            let at = super::members::ident_origin(c.origin, m.span);
            let near = [format!("{n}.{known}")];
            let why = self.unknown_named(&format!("{n}.{}", m.text), &near, at);
            return Val::unknown(c.origin, why);
        }
        let why = self.defect(
            c.origin,
            format!("not yet elaborated: a call of {n}.{known}"),
        );
        Val::unknown(c.origin, why)
    }

    /// `bg.m`: `bg.pal`, the background's palette, a palette place (04 §7
    /// ▸ The background's palette); D-UNKNOWN-NAME for any other member.
    pub(super) fn bg_field(&mut self, at: Origin, m: &str) -> Result<(Name, Type), Reported> {
        if m != "pal" {
            let near = vec!["bg.pal".to_owned()];
            return Err(self.unknown_named(&format!("bg.{m}"), &near, at));
        }
        Ok((
            Name::Builtin(BuiltinValue::BgPal),
            Type::Asset(ldh_ir::ast::AssetKind::Palette),
        ))
    }

    /// `bg.m` read as a value: `bg.pal` is write-only, D-PALETTE-WRITE-ONLY
    /// (rulings ▸ Hundred-twenty-sixth round 1, question 992 (a)).
    #[inline(never)]
    pub(super) fn bg_member(&mut self, origin: Origin, at: Origin, m: &str) -> Val {
        let why = match self.bg_field(at, m) {
            Ok(_) => self.bg_pal_read(origin),
            Err(why) => why,
        };
        Val::unknown(origin, why)
    }

    /// D-PALETTE-WRITE-ONLY at `origin`, a read of `bg.pal`: a palette the
    /// program sets is one it knows (owners.rs ▸ elaborator_only).
    pub(super) fn bg_pal_read(&mut self, origin: Origin) -> Reported {
        let d = self.catalog(Code::PaletteWriteOnly, origin, &[("place", "bg.pal")]);
        self.report(d)
    }

    /// A frame or animation of the frame's actor's sprite named bare
    /// (`stand` in an actor drawn with `hero`, 03 ▸ Asset handles): a
    /// `Frame(hero)` or `Anim(hero)`, as `hero.stand` is. None anywhere
    /// else.
    fn bare_look(&mut self, n: &str, origin: Origin) -> Option<Val> {
        // A built-in value of the name wins, as today's checker reads it
        // (builtins.rs ▸ builtin_value: `value`, then `own_look_type`).
        let Some(ldh_ir::ast::Owner::Kind(k)) = self.frame.owner else {
            return None;
        };
        if crate::builtins::value(n).is_some() {
            return None;
        }
        let sprite = self
            .decls
            .syms
            .kinds
            .get(self.decls.kinds.name(k.0))?
            .sprite?;
        let (id, _) = self.decls.asset(sprite)?;
        let index = self.decls.member_index.member(sprite, n);
        self.sprite_member(origin, id, sprite, n, index)
    }

    /// D-UNKNOWN-NAME where look `f` (`frame`, `anim`, `pal`) is read or
    /// written on `recv`, an actor kind drawn with no sprite (rulings ▸
    /// Sixty-first round 2); None anywhere else.
    pub(super) fn spriteless_look(&mut self, recv: &Type, f: &str, at: Origin) -> Option<Reported> {
        let Type::Kind(k) = recv else { return None };
        if !matches!(f, "frame" | "anim" | "pal") {
            return None;
        }
        let kind = self.decls.kinds.name(k.0);
        if self.decls.syms.kinds.get(kind)?.sprite.is_some() {
            return None;
        }
        let message = format!("{kind} has no sprite, so it has no {f}");
        let remedy = format!("draw {kind} with a sprite: sprite NAME in its declaration");
        let d = self.custom(Code::UnknownName, at, &message, &remedy);
        Some(self.report(d))
    }

    /// D-TEST-ONLY: `name` is read only in a test block (args.rs).
    pub(super) fn test_only(&mut self, name: &str, origin: Origin) -> Reported {
        let d = self.catalog(Code::TestOnly, origin, &[("name", name)]);
        self.report(d)
    }

    /// `code` over `origin` with a wording of its own, as today's checker
    /// words D-TYPE-AS-VALUE for `held` (builtins.rs ▸ builtin_value).
    /// D-TYPE-AS-VALUE at `origin`: `name`, a module a `use` reaches, named
    /// alone as a value or a place (review rv60 F4), worded as today's
    /// checker words it (std_modules.rs ▸ module_as_value).
    #[inline(never)]
    pub(super) fn module_as_value(&mut self, name: &str, origin: Origin) -> Reported {
        let (message, remedy) = self.decls.syms.module_as_value(name);
        let d = self.custom(Code::TypeAsValue, origin, &message, &remedy);
        self.report(d)
    }

    fn custom(&self, code: Code, origin: Origin, message: &str, remedy: &str) -> Diagnostic {
        Diagnostic::new(
            code,
            self.span(origin.file.0, origin.span),
            message.to_owned(),
        )
        .with_remedy(remedy.to_owned())
    }
}
