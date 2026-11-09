//! Places and writes: what may be assigned (D-LET-REASSIGNED,
//! D-PARAM-READONLY, D-ROM-WRITE, D-PROTOCOL-FIELD-READONLY) and whether a
//! value fits where it goes (D-NARROWING, D-LITERAL-RANGE,
//! W-INEXACT-LITERAL).

use ldh_diag::Code;
use ldh_syntax::ast::{AssignStmt, Expr, Node, Place, PlaceSeg};

use crate::builtins;
use crate::check::{Checker, LocalKind, Owner};
use crate::program::Resolution;
use crate::symbols::Def;
use crate::ty::{IntTy, Ty};

impl<'a> Checker<'a, '_> {
    pub fn assign(&mut self, a: AssignStmt<'a>) {
        let Some(place) = a.place() else { return };
        let target = self.place(place, true);
        let Some(value) = a.value() else { return };
        let v = self.expr(value);
        if !a.is_compound() {
            let name = place.0.text();
            self.check_value(&target, &v, value, name, a.0);
        }
    }

    /// Types a place; with `write`, checks that it may be written.
    pub fn place(&mut self, p: Place<'a>, write: bool) -> Ty {
        let Some(base) = p.base() else {
            return Ty::Unknown;
        };
        let segs = p.segments();
        let key = self.key(p.0);
        let text = p.0.text();
        let mut ty;
        if let Some(l) = self.local(base.text).cloned() {
            ty = l.ty.clone();
            let res = if matches!(l.kind, LocalKind::Param { .. }) {
                Resolution::Param
            } else {
                Resolution::Local
            };
            self.out.resolutions.insert(key, res);
            if write {
                let value_write = segs.is_empty() || is_value_type(&l.ty);
                match l.kind {
                    LocalKind::Let if value_write => {
                        self.report_at(Code::LetReassigned, p.0, &[("name", base.text)]);
                    }
                    LocalKind::Param { inout: false } if value_write && !segs.is_empty() => {
                        let callable = match self.owner {
                            Owner::Callable(c, _) => c,
                            _ => "",
                        };
                        let tytext = l.ty.to_string();
                        self.report_at(
                            Code::ParamReadonly,
                            p.0,
                            &[
                                ("param", base.text),
                                ("callable", callable),
                                ("place", text),
                                ("ty", &tytext),
                            ],
                        );
                    }
                    _ => {}
                }
            }
        } else if let Some(t) = self.owner_field(base.text) {
            self.out.resolutions.insert(key, Resolution::OwnerField);
            ty = t;
        } else if let (Owner::Actor(k), true) = (self.owner, base.text == "self") {
            ty = Ty::Kind(k.to_owned());
        } else if let (Owner::Actor(_), Some(t)) = (self.owner, builtins::actor_field(base.text)) {
            self.out.resolutions.insert(key, Resolution::ActorField);
            ty = t;
        } else if let Some(def) = self.syms.def(base.text) {
            self.out.resolutions.insert(key, Resolution::Item(def));
            ty = match def {
                Def::Const if write => {
                    self.report_at(Code::LetReassigned, p.0, &[("name", base.text)]);
                    Ty::Unknown
                }
                Def::Table if write && !segs.is_empty() => {
                    self.report_at(Code::RomWrite, p.0, &[("place", text)]);
                    return Ty::Unknown;
                }
                Def::Kind => {
                    if let Some(PlaceSeg::Field(f)) = segs.first()
                        && f.text != "alive"
                    {
                        let verb = if write { "written" } else { "read" };
                        let access = format!("{text} {verb}");
                        self.single_kind(base.text, p.0, &access, Some(f.text));
                    }
                    Ty::Kind(base.text.to_owned())
                }
                Def::Scene => {
                    let Some(PlaceSeg::Field(f)) = segs.first() else {
                        return Ty::Unknown;
                    };
                    let t = self
                        .syms
                        .scenes
                        .get(base.text)
                        .and_then(|fs| fs.iter().find(|x| x.name == f.text))
                        .map_or(Ty::Unknown, |x| x.ty.clone());
                    return self.walk_segments(t, &segs[1..], text, p.0.range().0, write);
                }
                d => self.def_value(d, base, p.0),
            };
        } else {
            if builtins::value(base.text).is_none() {
                self.unknown(base);
            }
            ty = Ty::Unknown;
        }
        ty = self.walk_segments(ty, &segs, text, p.0.range().0, write);
        ty
    }

    fn walk_segments(
        &mut self,
        mut ty: Ty,
        segs: &[PlaceSeg<'a>],
        text: &str,
        place_start: usize,
        write: bool,
    ) -> Ty {
        for seg in segs {
            ty = match seg {
                PlaceSeg::Field(f) => {
                    if write
                        && let Ty::Protocol(p) = &ty
                        && self
                            .syms
                            .protocols
                            .get(p.as_str())
                            .is_some_and(|fs| fs.iter().any(|x| x.name == f.text && x.marked))
                    {
                        let start = place_start;
                        let upto = &text[..f.token.end() - place_start];
                        let p = p.clone();
                        self.report(
                            Code::ProtocolFieldReadonly,
                            start,
                            f.token.end(),
                            &[("place", upto), ("protocol", &p)],
                        );
                    }
                    self.member_type(&ty, f.text)
                }
                PlaceSeg::Index(e) => {
                    self.expr(*e);
                    match ty {
                        Ty::Array(t, _) | Ty::Ring(t, _) => *t,
                        _ => Ty::Unknown,
                    }
                }
            };
        }
        ty
    }

    /// Checks that a value of type `v` (the expression `e`) fits a place of
    /// type `target` named `name`; `stmt` is the statement, where a
    /// narrowing is reported.
    pub fn check_value(&mut self, target: &Ty, v: &Ty, e: Expr<'a>, name: &str, stmt: Node<'a>) {
        let lit = e.syntax().text();
        let range = |c: &mut Self, ty: &str, max: &str| {
            c.report_at(
                Code::LiteralRange,
                e.syntax(),
                &[("value", lit), ("ty", ty), ("max", max), ("place", name)],
            );
        };
        match (target, v) {
            (Ty::Int(t), Ty::IntLit(x)) if !t.holds(*x) => {
                range(self, &t.to_string(), &t.max().to_string())
            }
            (Ty::Fx, Ty::IntLit(x)) if !(-128..=127).contains(x) => range(self, "fx", "127.996"),
            (Ty::Px, Ty::IntLit(x)) if !(-32768..=32767).contains(x) => {
                range(self, "px", "32,767.996")
            }
            (Ty::Fx | Ty::Px, Ty::FixedLit) => {
                let fx = *target == Ty::Fx;
                if let Some(exact) = fixed_value(lit) {
                    if fx && exact.num.abs() > 32767 {
                        range(self, "fx", "127.996");
                    } else if !exact.exact {
                        self.inexact(e.syntax(), lit, if fx { "fx" } else { "px" }, &exact);
                    }
                }
            }
            (Ty::Int(t), Ty::Int(f)) if !f.fits_in(*t) => self.narrowing(stmt, f, t, lit, name),
            (Ty::Fx, Ty::Px) => {
                let d = self.diagnostic_narrowing(stmt, "px", "fx", lit, name);
                self.out.diags.push(d);
            }
            _ => {}
        }
    }

    fn narrowing(&mut self, stmt: Node<'a>, from: &IntTy, to: &IntTy, expr: &str, name: &str) {
        let d = self.diagnostic_narrowing(stmt, &from.to_string(), &to.to_string(), expr, name);
        self.out.diags.push(d);
    }

    fn diagnostic_narrowing(
        &self,
        stmt: Node<'a>,
        from: &str,
        to: &str,
        expr: &str,
        name: &str,
    ) -> ldh_diag::Diagnostic {
        let (start, end) = stmt.range();
        // 08's template says "field"; the place may be a var or a local,
        // which the template cannot say (11 ▸ open question 18).
        self.diagnostic(
            Code::Narrowing,
            start,
            end,
            &[("from", from), ("expr", expr), ("to", to), ("field", name)],
        )
    }

    fn inexact(&mut self, at: Node<'a>, lit: &str, ty: &str, v: &Fixed) {
        let (lo, hi) = (v.floor, v.floor + 1);
        let neighbor = if v.num == lo { hi } else { lo };
        let (value, neighbor_text) = (decimal(v.num), decimal(neighbor));
        let (num, nnum) = (v.num.to_string(), neighbor.to_string());
        let (start, end) = at.range();
        let d = self
            .diagnostic(
                Code::InexactLiteral,
                start,
                end,
                &[
                    ("literal", lit),
                    ("ty", ty),
                    ("value", &value),
                    ("num", &num),
                    ("neighbor", &neighbor_text),
                    ("neighbor_num", &nnum),
                ],
            )
            .with_fix(self.parse.span(start, end), lit, value.clone())
            .expect("W-INEXACT-LITERAL is fixable");
        self.out.diags.push(d);
    }
}

/// A type a write through a read-only binding would change in place.
fn is_value_type(t: &Ty) -> bool {
    matches!(
        t,
        Ty::Record(_) | Ty::Array(..) | Ty::Ring(..) | Ty::V2 | Ty::Vel2
    )
}

/// A fixed-point literal in 256ths: the rounded value, its floor and
/// whether it is exact.
struct Fixed {
    num: i64,
    floor: i64,
    exact: bool,
}

/// Rounds a decimal literal to 1/256, ties away from zero (03 ▸ Numbers).
fn fixed_value(lit: &str) -> Option<Fixed> {
    let t = lit.replace('_', "");
    let (int, frac) = t.split_once('.').unwrap_or((&t, ""));
    let frac = &frac[..frac.len().min(15)];
    let int: i64 = if int.is_empty() { 0 } else { int.parse().ok()? };
    let scale = 10i64.pow(frac.len() as u32);
    let f: i64 = if frac.is_empty() {
        0
    } else {
        frac.parse().ok()?
    };
    let scaled = f * 256;
    let floor = int * 256 + scaled / scale;
    let rem = scaled % scale;
    let num = if rem * 2 >= scale { floor + 1 } else { floor };
    Some(Fixed {
        num,
        floor,
        exact: rem == 0,
    })
}

/// `n`/256 as an exact decimal.
fn decimal(n: i64) -> String {
    let (whole, rem) = (n / 256, n % 256);
    if rem == 0 {
        return format!("{whole}.0");
    }
    let digits = format!("{:08}", rem * 100_000_000 / 256);
    format!("{whole}.{}", digits.trim_end_matches('0'))
}
