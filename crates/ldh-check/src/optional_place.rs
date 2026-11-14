//! The accesses a place makes for D-OPTIONAL-UNCHECKED (optional_judge.rs
//! has the rest): `b.f = …`, `self.target.f = …`, `bs[0].f = …`, and the
//! field past a name unwrapped under its own name (`b.mate.hp = 1` inside
//! `if let b`; review rv66b F1).

use ldh_syntax::ast::{Place, PlaceSeg};

use crate::optional_judge::{Access, Does, Through, assignment, holds_field, optional_ref};
use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::symbols::Def;
use crate::ty::Ty;

/// The access a place `b.f = …` (or `self.target.f = …`) makes, when it
/// makes one: the first segment that reaches a field through an optional.
pub(crate) fn of_place<'a>(
    program: &CheckedProgram<'a>,
    file: usize,
    p: Place<'a>,
) -> Option<Access<'a>> {
    let base = p.base()?;
    let segs = p.segments();
    let k = NodeKey::of(file, p.0);
    let res = program.resolutions.get(&k);
    let start = p.0.range().0;
    let field = |i: usize| matches!(segs.get(i), Some(PlaceSeg::Field(f)) if f.text != "alive");
    let does = match assignment(p.0.source, start, p.0.range().1) {
        Some(line) => Does::Write(line),
        None => Does::Other,
    };
    // A place's type entry is its base's (write.rs ▸ place).
    let ty = program.expr_types.get(&k).cloned()?;
    // `bs[0].hp = 1`: through a pool's subscript, which never narrows; a
    // pool parameter's too (`xs[i].hp = 1` with `xs: pool Ball`).
    let pool = match res {
        Some(Resolution::Item(Def::Pool)) => true,
        Some(Resolution::Param) => crate::pool_param::is_pool(&ty),
        _ => false,
    };
    if let (true, Some(PlaceSeg::Index(ix))) = (pool, segs.first())
        && field(1)
    {
        let after = ix.syntax().range().1;
        let close = p.0.source[after..].find(']').map(|i| after + i + 1)?;
        return Some(Access {
            through: Through::Subscript(&p.0.source[start..close]),
            at: start,
            ty: crate::optional_chain::element(&ty),
            does,
            via: None,
        });
    }
    if let Some(t) = optional_ref(Some(&ty)) {
        if !field(0) {
            return None;
        }
        let through = match res {
            Some(Resolution::Local | Resolution::Param) => Through::Local(base.text),
            r if holds_field(r) => Through::Field(base.text),
            _ => return None,
        };
        return Some(Access {
            through,
            at: start,
            ty: t,
            does,
            via: None,
        });
    }
    // Through a kind's fields: `self.target.vx`.
    through_fields(program, p, ty, does)
}

/// The access place `p` makes past its base where its base is a local or
/// parameter of an optional reference type, read through that name
/// unwrapped ([`Access::via`]): `b.mate.hp = 1` inside `if let b`, whose
/// first access [`of_place`] gives through `b` (review rv66b F1).
pub(crate) fn of_place_through<'a>(
    program: &CheckedProgram<'a>,
    file: usize,
    p: Place<'a>,
) -> Option<Access<'a>> {
    let base = p.base()?;
    let k = NodeKey::of(file, p.0);
    if !matches!(
        program.resolutions.get(&k),
        Some(Resolution::Local | Resolution::Param)
    ) {
        return None;
    }
    let ty = optional_ref(program.expr_types.get(&k))?;
    let does = match assignment(p.0.source, p.0.range().0, p.0.range().1) {
        Some(line) => Does::Write(line),
        None => Does::Other,
    };
    let mut a = through_fields(
        program,
        p,
        crate::optional_chain::present(&ty).clone(),
        does,
    )?;
    a.via = Some(Through::Local(base.text));
    Some(a)
}

/// The first field or element of place `p` that reaches a field through an
/// optional, walking its segments from the base's type `ty` through kinds'
/// fields and arrays' elements (`f.us[0].mate.hp = 1`, `f.ms[0].hp = 1`;
/// review rv68b F2). An element is worded as a subscript, which never
/// narrows.
fn through_fields<'a>(
    program: &CheckedProgram<'a>,
    p: Place<'a>,
    mut ty: Ty,
    does: Does<'a>,
) -> Option<Access<'a>> {
    let segs = p.segments();
    let start = p.0.range().0;
    let field = |i: usize| matches!(segs.get(i), Some(PlaceSeg::Field(f)) if f.text != "alive");
    for (i, seg) in segs.iter().enumerate() {
        let (next, end, element) = match (seg, &ty) {
            (PlaceSeg::Field(f), Ty::Kind(kind)) => {
                let t = program
                    .symbols
                    .kinds
                    .get(kind.as_str())?
                    .fields
                    .iter()
                    .find(|s| s.name == f.text)?
                    .ty
                    .clone();
                (t, f.token.start + f.text.len(), false)
            }
            (PlaceSeg::Index(ix), Ty::Array(t, Some(_))) => {
                let after = ix.syntax().range().1;
                let close = p.0.source[after..].find(']').map(|i| after + i + 1)?;
                ((**t).clone(), close, true)
            }
            _ => return None,
        };
        ty = next;
        if let Some(t) = optional_ref(Some(&ty)) {
            if !field(i + 1) {
                return None;
            }
            let path = &p.0.source[start..end];
            return Some(Access {
                through: if element {
                    Through::Subscript(path)
                } else {
                    Through::Field(path)
                },
                at: start,
                ty: t,
                does,
                via: None,
            });
        }
    }
    None
}
