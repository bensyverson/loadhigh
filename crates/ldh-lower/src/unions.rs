//! Union values (03 ▸ Unions; 06 ▸ Data layout; patterns.md Errata 126):
//! a tag byte, the variant's index in declaration order, then the
//! largest payload's bytes, each a `u8` leaf (composite.rs), so a copy
//! moves the bytes whatever the variant. A variant's payload fields are
//! seen through those bytes at their offsets: a construction splits each
//! field's leaves into bytes, and a binder, a `match`'s sub-pattern or a
//! field read gathers them back into a value of the field's type, in
//! place where the bytes are one place's, else through a temporary.

use ldh_ir::ast::{self, Origin};
use ldh_ir::lir::{Compare, Cond, Op, Operand};
use ldh_tables::{Scalar, Value};

use crate::LowerError;
use crate::code::{Lower, TEMPS};
use crate::composite::{Leaf, leaves, size};
use crate::refs::RefForm;

/// Whether `t` is a union: a declared one, or the menu's `Choice`.
pub(crate) fn is_union(t: &ast::Type) -> bool {
    matches!(t, ast::Type::Union(_) | ast::Type::Choice)
}

/// Whether statement `s` binds locals that outlive it in temporaries: a
/// `let`, or a `guard let`, whose binder holds the reference or names the
/// bytes of the union it matched (matches.rs ▸ guard_variant). A spawn's
/// binds none: it names its kind's one slot.
pub(crate) fn binds_locals(s: &ast::Stmt) -> bool {
    match &s.kind {
        ast::StmtKind::Let { .. } => true,
        ast::StmtKind::Guard { clauses, .. } => clauses.iter().any(|c| {
            matches!(c, ast::Clause::Let { value, .. }
                if !matches!(value.kind, ast::ExprKind::Spawn(_)))
        }),
        _ => false,
    }
}

/// Each variant's payload fields, by name and type, in declaration order:
/// a declared union's, or `Choice`'s `Pick(index: u8)` and `Back`.
pub(crate) fn variants(p: &ast::Program, t: &ast::Type) -> Option<Vec<Vec<(String, ast::Type)>>> {
    match t {
        ast::Type::Union(u) => Some(
            p.unions[u.index()]
                .variants
                .iter()
                .map(|v| {
                    v.fields
                        .iter()
                        .map(|f| (f.name.clone(), f.ty.clone()))
                        .collect()
                })
                .collect(),
        ),
        ast::Type::Choice => Some(vec![
            vec![("index".to_owned(), ast::Type::Scalar(Scalar::U8))],
            Vec::new(),
        ]),
        _ => None,
    }
}

/// Variant `v`'s payload fields: each one's offset from the payload's
/// first byte (the byte after the tag) and its leaves.
pub(crate) fn fields_of(
    p: &ast::Program,
    t: &ast::Type,
    v: usize,
    refs: RefForm,
) -> Option<Vec<(u16, Vec<Leaf>)>> {
    let mut at = 0;
    let mut out = Vec::new();
    for (_, ty) in variants(p, t)?.get(v)? {
        let lv = leaves(p, ty, refs)?;
        let n = size(&lv);
        out.push((at, lv));
        at += n;
    }
    Some(out)
}

/// The largest payload's bytes.
pub(crate) fn payload_bytes(p: &ast::Program, t: &ast::Type, refs: RefForm) -> Option<u16> {
    let mut most = 0;
    for v in 0..variants(p, t)?.len() {
        let fields = fields_of(p, t, v, refs)?;
        most = most.max(fields.iter().map(|(_, lv)| size(lv)).sum::<u16>());
    }
    Some(most)
}

/// Variant `v` of `t` built from its fields' folded leaves, as the
/// union's leaves' values: the tag, then the payload's bytes, zero past
/// the variant's own.
pub(crate) fn folded(
    p: &ast::Program,
    t: &ast::Type,
    v: usize,
    fields: &[Vec<Value>],
    refs: RefForm,
) -> Option<Vec<Value>> {
    let layout = fields_of(p, t, v, refs)?;
    let mut bytes = vec![0u8; usize::from(payload_bytes(p, t, refs)?)];
    for ((rel, lv), vals) in layout.iter().zip(fields) {
        if lv.len() != vals.len() {
            return None;
        }
        for (l, val) in lv.iter().zip(vals) {
            let at = usize::from(rel + l.rel);
            for (i, b) in l.ty.to_le_bytes(val.raw()).into_iter().enumerate() {
                bytes[at + i] = b;
            }
        }
    }
    let mut out = vec![Value::new(v as i64, Scalar::U8)];
    out.extend(
        bytes
            .into_iter()
            .map(|b| Value::new(i64::from(b), Scalar::U8)),
    );
    Some(out)
}

/// `o` moved `i` bytes on and read as `ty`, where `o` names memory (or a
/// temporary); None for a constant.
fn shifted(o: &Operand, i: u16, ty: Scalar) -> Option<Operand> {
    Some(match *o {
        Operand::Base { offset, .. } => Operand::Base {
            offset: offset + i,
            ty,
        },
        Operand::Saved { offset, .. } => Operand::Saved {
            offset: offset + i,
            ty,
        },
        Operand::Abs { address, .. } => Operand::Abs {
            address: address + i,
            ty,
        },
        Operand::Tmp { index, .. } => Operand::Tmp {
            index: index.checked_add(u8::try_from(i).ok()?)?,
            ty,
        },
        Operand::Other { offset, .. } => Operand::Other {
            offset: offset + i,
            ty,
        },
        Operand::Ind { ptr, offset, .. } => Operand::Ind {
            ptr,
            offset: offset + i,
            ty,
        },
        Operand::Single { group, offset, .. } => Operand::Single {
            group,
            offset: offset + i,
            ty,
        },
        Operand::Imm { .. } => return None,
    })
}

/// The bytes of `o` read as type `ty`, low byte first: a constant's
/// two's-complement bytes, or the bytes of the place it names.
fn split(o: &Operand, ty: Scalar) -> Option<Vec<Operand>> {
    if let Operand::Imm { value, .. } = *o {
        return Some(
            ty.to_le_bytes(value)
                .into_iter()
                .map(|b| Operand::Imm {
                    value: i64::from(b),
                    ty: Scalar::U8,
                })
                .collect(),
        );
    }
    if o.ty().bytes() != ty.bytes() {
        return None;
    }
    (0..ty.bytes() as u16)
        .map(|i| shifted(o, i, Scalar::U8))
        .collect()
}

/// Whether `bytes` are one place's bytes in order, so a wider read of the
/// first is a read of them all: never a temporary's run across the HRAM
/// bytes' end, whose next byte is in a spill area (spills.rs).
fn one_place(bytes: &[Operand]) -> bool {
    let Some(first) = bytes.first() else {
        return false;
    };
    if let Operand::Tmp { index, .. } = *first {
        let end = u16::from(index) + bytes.len() as u16;
        if index < TEMPS && end > u16::from(TEMPS) {
            return false;
        }
    }
    bytes
        .iter()
        .enumerate()
        .all(|(i, b)| shifted(first, i as u16, Scalar::U8).as_ref() == Some(b))
}

impl Lower<'_> {
    /// `bytes` gathered into one value of type `ty`: a constant, the place
    /// they are, or a temporary they are copied into.
    fn gathered(
        &mut self,
        bytes: &[Operand],
        ty: Scalar,
        o: &Origin,
    ) -> Result<Operand, LowerError> {
        let consts: Option<Vec<u8>> = bytes
            .iter()
            .map(|b| match *b {
                Operand::Imm { value, .. } => Some(value as u8),
                _ => None,
            })
            .collect();
        if let Some(c) = consts {
            let n = c
                .iter()
                .rev()
                .fold(0i128, |acc, &b| (acc << 8) | i128::from(b));
            return Ok(Operand::Imm {
                value: ty.wrap(n),
                ty,
            });
        }
        if one_place(bytes) {
            return shifted(&bytes[0], 0, ty)
                .ok_or_else(|| LowerError::Internal("a constant byte as a place".into()));
        }
        let t = self.temp_of(ty, o)?;
        for (i, b) in bytes.iter().enumerate() {
            let dst = shifted(&t, i as u16, Scalar::U8).expect("a temporary");
            self.op(
                o,
                Op::Copy {
                    dst,
                    src: b.clone(),
                },
            );
        }
        Ok(t)
    }

    /// Variant `v`'s payload fields seen through a union value's leaves
    /// (its tag first): each field's leaves.
    pub(crate) fn payload_fields(
        &mut self,
        t: &ast::Type,
        v: usize,
        union: &[Operand],
        o: &Origin,
    ) -> Result<Vec<Vec<Operand>>, LowerError> {
        let fields = fields_of(self.m.p, t, v, self.m.refs).ok_or_else(|| {
            let why = crate::naming::unlaid(self.m.p, t, self.m.refs);
            self.unsupported(&format!("a variant of {why}"), o)
        })?;
        let bytes = union.get(1..).unwrap_or_default();
        let mut out = Vec::new();
        for (rel, lv) in fields {
            let mut field = Vec::new();
            for l in &lv {
                let at = usize::from(rel + l.rel);
                let run = bytes.get(at..at + l.ty.bytes()).ok_or_else(|| {
                    LowerError::Internal(format!("a payload of {} bytes", bytes.len()))
                })?;
                field.push(self.gathered(run, l.ty, o)?);
            }
            out.push(field);
        }
        Ok(out)
    }

    /// A variant's construction as the union's leaves: its tag, then each
    /// payload field's leaves split into bytes at their offsets, zero
    /// past the variant's own (a left-out field is its default's value,
    /// [`ExprKind::Default`]).
    pub(crate) fn variant_parts(
        &mut self,
        e: &ast::Expr,
        variant: ast::VariantIx,
        payload: &[ast::Expr],
    ) -> Result<Vec<Operand>, LowerError> {
        let o = &e.origin;
        let (p, refs) = (self.m.p, self.m.refs);
        let (fields, n) = fields_of(p, &e.ty, variant.index(), refs)
            .zip(payload_bytes(p, &e.ty, refs))
            .ok_or_else(|| {
                let why = crate::naming::unlaid(p, &e.ty, refs);
                self.unsupported(&format!("a variant of {why}"), o)
            })?;
        let zero = Operand::Imm {
            value: 0,
            ty: Scalar::U8,
        };
        let mut bytes = vec![zero; usize::from(n)];
        for ((rel, lv), f) in fields.iter().zip(payload) {
            let parts = self.parts(f)?;
            if parts.len() > lv.len() {
                // A value holding a wide text's run cannot fit the
                // variant's field, laid out as its type (review rv230 F1).
                return Err(self.unsupported(crate::composite::NARROW_TEXT, o));
            }
            if parts.len() != lv.len() {
                return Err(LowerError::Internal(format!(
                    "a payload field of {} leaves built from {}",
                    lv.len(),
                    parts.len()
                )));
            }
            for (l, part) in lv.iter().zip(&parts) {
                let split = split(part, l.ty)
                    .ok_or_else(|| self.unsupported("a payload field of another width", o))?;
                let at = usize::from(rel + l.rel);
                bytes.splice(at..at + split.len(), split);
            }
        }
        let mut out = vec![Operand::Imm {
            value: variant.index() as i64,
            ty: Scalar::U8,
        }];
        out.extend(bytes);
        Ok(out)
    }

    /// `x is .V`: a compare of `x`'s tag with the variant's index.
    pub(crate) fn is_cond(
        &mut self,
        value: &ast::Expr,
        variant: ast::VariantIx,
    ) -> Result<Cond, LowerError> {
        let tag = self
            .parts(value)?
            .into_iter()
            .next()
            .ok_or_else(|| LowerError::Internal("a union with no tag".into()))?;
        Ok(Cond::Compare {
            op: Compare::Eq,
            a: tag,
            b: Operand::Imm {
                value: variant.index() as i64,
                ty: Scalar::U8,
            },
        })
    }
}
