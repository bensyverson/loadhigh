//! Names that are no value, and members no place (review rv67c F3, F4,
//! F5). An `rng`'s name stands only before `.rand(…)` (04 §6 ▸ `rand`
//! streams), and a raster's name only in a scene's `raster NAME` (rulings ▸
//! Seventy-ninth round 1: a band holds no values): either one read or
//! written as a value is D-TYPE-AS-VALUE at the name, in a wording of its
//! own as a module's is (08 Revision 115), and a member of either but
//! `rand` is D-UNKNOWN-NAME. A pool's `count` and `first` read the pool
//! (03 ▸ Pool parameters, Revision 143): the runtime keeps them, so a write
//! to either is D-BUILTIN-READONLY, worded as a write to `ticks` is; a
//! pool has no other member. A record's name, the program's or one a `use`
//! brings, read as a value is D-TYPE-AS-VALUE too, and a `suspend` of a
//! name that is no pool or kind D-TYPE-MISMATCH (review rv75a F2).

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::Origin;

use super::super::resolve::Res;
use super::super::tree::{Ident, Place, PlaceBase, Seg};
use super::work::Upstream;
use super::{Elab, Reported, Val};
use crate::symbols::Def;

/// The one member an `rng`'s name has.
pub(super) const RAND: &str = "rand";
/// A named stream's other method, `bag.reseed(n)` (04 ▸ 6, `rand` streams).
pub(super) const RESEED: &str = "reseed";

/// What a pool's name has as members (pool_params.rs ▸ pool_member).
const POOL_MEMBERS: [&str; 2] = ["count", "first"];

impl<'a> Elab<'a, '_> {
    /// D-TYPE-AS-VALUE at `at`, where `name`, declared as `def`, stands as
    /// a value or a place; None for a declaration that may.
    #[inline(never)]
    pub(super) fn no_value(&mut self, name: &str, def: Def, at: Origin) -> Option<Reported> {
        let (message, remedy) = no_value_wording(name, def)?;
        let d = Diagnostic::new(Code::TypeAsValue, self.span(at.file.0, at.span), message)
            .with_remedy(remedy);
        Some(self.report(d))
    }

    /// D-TYPE-AS-VALUE at `at`, where record `name` stands as a value: a
    /// report no check of the walk gives, so kept whatever else is
    /// reported (owners.rs ▸ merge).
    #[inline(never)]
    pub(super) fn record_as_value(&mut self, name: &str, at: Origin) -> Reported {
        let message = format!("{name} is the record {name}, a type, not a value");
        let d = Diagnostic::new(Code::TypeAsValue, self.span(at.file.0, at.span), message)
            .with_remedy(format!("construct one, {name}()"));
        self.report_moved(vec![d]);
        Reported::issued()
    }

    /// D-TYPE-MISMATCH at `at`, where `suspend` names `name`, which is no
    /// pool or kind: found its type, or what it declares. A name nothing
    /// declares is the resolver's D-UNKNOWN-NAME; a name whose read is
    /// refused is that refusal's.
    #[inline(never)]
    pub(super) fn not_suspendable(&mut self, name: &str, at: Origin) -> Reported {
        let Some(&res) = self.names.by_origin.get(&at) else {
            return Reported::upstream(Upstream::Resolver);
        };
        let got = match res {
            Res::Item(d) if let Some(word) = declaration_word(d) => word.to_owned(),
            _ => {
                let v = self.name(name, at);
                match self.typed(v) {
                    Ok(e) => self.decls.name(&e.ty),
                    Err(why) => return why,
                }
            }
        };
        let d = self.catalog(
            Code::TypeMismatch,
            at,
            &[
                ("want", "a pool or a kind"),
                ("place", "suspend"),
                ("got", &got),
                ("expr", name),
            ],
        );
        self.report(d)
    }

    /// `D.m` read as a value, `D` (written at `at.1`) an rng or a raster
    /// (`def`), the whole read at `at.0`: D-UNKNOWN-NAME at a member it
    /// lacks (`bag.push`, `road.len`); `bag.rand` read uncalled reads `bag`
    /// as a value, D-TYPE-AS-VALUE.
    #[inline(never)]
    pub(super) fn no_value_member(
        &mut self,
        at: (Origin, Origin),
        d: &str,
        def: Def,
        m: Ident<'a>,
    ) -> Val {
        let (origin, base) = at;
        let member = super::members::ident_origin(origin, m.span);
        let why = self
            .no_such_member(d, def, m, member)
            .or_else(|| self.no_value(d, def, base))
            .unwrap_or_else(|| unreachable!("an rng or a raster is no value"));
        Val::unknown(origin, why)
    }

    /// D-UNKNOWN-NAME at `at`, member `m` of the pool written at `pool`,
    /// which is neither `count` nor `first` (pool_params.rs ▸ pool_member
    /// reads those).
    #[inline(never)]
    pub(super) fn pool_no_member(&mut self, pool: Origin, m: Ident<'a>, at: Origin) -> Reported {
        let written = self.text(pool).to_owned();
        self.no_such_member(&written, Def::Pool, m, at)
            .unwrap_or_else(|| unreachable!("a pool's member is judged"))
    }

    /// D-UNKNOWN-NAME at `at`, member `m` of `name`, declared as `def`,
    /// which has no member `m` (an rng's `rand` is called, never read
    /// alone, and is no_value's); None for a declaration this file does
    /// not judge.
    #[inline(never)]
    pub(super) fn no_such_member(
        &mut self,
        name: &str,
        def: Def,
        m: Ident<'a>,
        at: Origin,
    ) -> Option<Reported> {
        let members: &[&str] = match def {
            Def::Rng if m.text != RAND => &[RAND],
            // A protocol's name as a value is the set of its live
            // conformers (03 ▸ Protocols 3), which has no fields (review
            // rv86a F4).
            Def::Raster | Def::Event | Def::Protocol => &[],
            Def::Pool => &POOL_MEMBERS,
            _ => return None,
        };
        let near = crate::nearest::closest(m.text, members.iter().copied())
            .into_iter()
            .map(|n| format!("{name}.{n}"))
            .collect::<Vec<_>>();
        Some(self.unknown_named(&format!("{name}.{}", m.text), &near, at))
    }

    /// Place `p`, named `name`, an rng or a raster (`def`), which is no
    /// place: D-UNKNOWN-NAME at a member it lacks, else D-TYPE-AS-VALUE at
    /// the name. A raster indexed is place_base.rs's D-TYPE-MISMATCH.
    #[inline(never)]
    pub(super) fn no_value_place(&mut self, p: &Place<'a>, name: &str, def: Def) -> Reported {
        if let Some(Seg::Field(f)) = p.segs.first() {
            let at = super::members::ident_origin(p.origin, f.span);
            if let Some(why) = self.no_such_member(name, def, *f, at) {
                return why;
            }
        }
        let at = match p.base {
            PlaceBase::Name(id) => self.token_origin(id.span),
            _ => p.origin,
        };
        self.no_value(name, def, at)
            .unwrap_or_else(|| unreachable!("an rng or a raster is no value"))
    }

    /// Member `m` of a pool, a segment of place `p`, as a place:
    /// D-BUILTIN-READONLY over the place up to `m` for `count` and `first`,
    /// however it is used (written, set by a test, lent, or the receiver of
    /// a ring's method), since the runtime keeps them and a place of
    /// either has no meaning; D-UNKNOWN-NAME at `m` for any other member.
    /// A field through `first` (`next`, as in `rocks.first.hp = 1`) writes
    /// the member, not `first`: D-OPTIONAL-UNCHECKED as the read of it is,
    /// since `first` is a `K?` (review rv68a F1).
    #[inline(never)]
    pub(super) fn pool_member_place_through(
        &mut self,
        p: &Place<'a>,
        pool: &ldh_ir::ast::Type,
        m: Ident<'a>,
        next: Option<&Seg<'a>>,
    ) -> Reported {
        if let (Some(Seg::Field(g)), Some((_, ldh_ir::ast::Type::Optional(r)))) =
            (next, Self::pool_member(pool, m.text))
        {
            return self.unchecked_place(p, false, g.span.start, &r);
        }
        let src = self.files[p.origin.file.0 as usize].source();
        let start = p.origin.span.start;
        let pool = src[start as usize..m.span.start as usize]
            .trim()
            .trim_end_matches('.')
            .trim_end()
            .to_owned();
        if !POOL_MEMBERS.contains(&m.text) {
            let at = super::members::ident_origin(p.origin, m.span);
            return self
                .no_such_member(&pool, Def::Pool, m, at)
                .unwrap_or_else(|| unreachable!("a pool's member is judged"));
        }
        let mut upto = p.origin;
        upto.span.end = m.span.end;
        let text = format!("{pool}.{}", m.text);
        let d = self.catalog(Code::BuiltinReadonly, upto, &[("place", &text)]);
        self.report(d)
    }
}

/// D-TYPE-AS-VALUE's message and remedy for `name`, declared as `def`,
/// standing as a value; None for a declaration that may.
fn no_value_wording(name: &str, def: Def) -> Option<(String, String)> {
    match def {
        Def::Rng => Some((
            format!("{name} is the rng {name}, a stream of random numbers, not a value"),
            format!("draw a number from it, {name}.{RAND}(0, 9)"),
        )),
        Def::Raster => Some((
            format!("{name} is the raster {name}, a band, not a value"),
            "a raster band holds no values; read a table instead (CURVE[line], with let CURVE: u8[144])"
                .to_owned(),
        )),
        Def::Event => Some((
            format!("{name} is the event {name}, which emit sends, not a value"),
            format!("send it with emit {name}, and read its values in on {name}(…)"),
        )),
        _ => None,
    }
}

/// What a declaration that holds no value is, as D-TYPE-MISMATCH's `got`
/// names it (`found proc (z)`); None for one whose name reads a value.
fn declaration_word(def: Def) -> Option<&'static str> {
    Some(match def {
        Def::Fn => "fn",
        Def::Proc => "proc",
        Def::Task => "task",
        Def::Record => "record",
        Def::Union => "union",
        Def::Enum => "enum",
        Def::Protocol => "protocol",
        Def::Scene => "scene",
        Def::Rng => "rng",
        Def::Raster => "raster",
        Def::Event => "event",
        Def::Module => "module",
        _ => return None,
    })
}
