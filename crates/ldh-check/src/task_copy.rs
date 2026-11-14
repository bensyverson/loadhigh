//! W-TASK-COPIES-ARG: a task copies its by-value arguments into its frame
//! at the call (rulings ▸ Thirty-third round 3, open question 66), so a
//! task parameter taking a record, union or array over [`LARGE`] bytes by
//! value warns at the parameter, naming the bytes. A check of the
//! declaration alone: the declarations' post-pass gives it
//! (decl_checks.rs; question 428 (c)).

use std::collections::HashMap;

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::Param;

use crate::symbols::{FieldSig, Symbols};
use crate::ty::Ty;

/// The largest by-value task parameter that does not warn, in bytes
/// (provisional, as the ruling says).
const LARGE: u32 = 16;

/// The warning for task `task`'s by-value parameter `p` in `parse`, when
/// its type, resolved against `syms`, is an aggregate over [`LARGE`]
/// bytes. Not yet naming the item.
pub(crate) fn task_copy(
    syms: &Symbols<'_>,
    parse: &ldh_syntax::Parse,
    task: &str,
    p: Param<'_>,
) -> Option<Diagnostic> {
    let ty = syms.resolve_type(p.ty()?).ok()?;
    if !matches!(ty, Ty::Record(_) | Ty::Union(_) | Ty::Array(..)) {
        return None;
    }
    let mut sizer = Sizer {
        syms,
        known: HashMap::new(),
        within: Vec::new(),
    };
    let bytes = sizer.size_of(&ty).filter(|&b| b > LARGE)?;
    let name = p.name()?;
    let tytext = p.ty().map_or("", |t| t.syntax().text());
    let (start, end) = p.syntax().range();
    let d = Diagnostic::from_catalog(
        Code::TaskCopiesArg,
        parse.span(start, end),
        &[
            ("task", task),
            ("param", name.text),
            ("ty", tytext),
            ("bytes", &bytes.to_string()),
        ],
    );
    Some(d.expect("08's template for W-TASK-COPIES-ARG"))
}

/// Sizes values in bytes: 03 ▸ Numbers' widths, an enum's tag byte, a
/// record's fields summed, a union's tag plus its largest payload. None for
/// a type whose size the design does not fix yet (a `text`, an asset
/// handle, a reference, a ring), one the checker cannot type, a record
/// that holds itself, or a size beyond `u32`, so it never warns on a guess. Each record and union
/// is sized once, so the walk stays linear in the declarations.
struct Sizer<'s, 'a> {
    syms: &'s Symbols<'a>,
    known: HashMap<String, Option<u32>>,
    /// The records and unions being sized, outermost first.
    within: Vec<String>,
}

impl Sizer<'_, '_> {
    fn size_of(&mut self, ty: &Ty) -> Option<u32> {
        match ty {
            Ty::Bool | Ty::Enum(_) => Some(1),
            Ty::Int(i) => Some(u32::from(i.bits) / 8),
            Ty::Fx => Some(2),
            Ty::Px => Some(3),
            Ty::V2 => Some(6),
            Ty::Vel2 => Some(4),
            Ty::Array(elem, n) => self.size_of(elem)?.checked_mul((*n)?),
            Ty::Record(name) | Ty::Union(name) => self.aggregate(ty, name),
            _ => None,
        }
    }

    fn aggregate(&mut self, ty: &Ty, name: &str) -> Option<u32> {
        if let Some(&size) = self.known.get(name) {
            return size;
        }
        if self.within.iter().any(|w| w == name) {
            return None;
        }
        self.within.push(name.to_owned());
        let size = match ty {
            Ty::Record(_) => self
                .syms
                .records
                .get(name)
                .and_then(|fields| self.sum(fields)),
            _ => self.union(name),
        };
        self.within.pop();
        self.known.insert(name.to_owned(), size);
        size
    }

    fn union(&mut self, name: &str) -> Option<u32> {
        let variants = self.syms.unions.get(name)?;
        let mut largest: u32 = 0;
        for v in variants {
            largest = largest.max(self.sum(&v.fields)?);
        }
        largest.checked_add(1)
    }

    fn sum(&mut self, fields: &[FieldSig<'_>]) -> Option<u32> {
        let mut total: u32 = 0;
        for f in fields {
            total = total.checked_add(self.size_of(&f.ty)?)?;
        }
        Some(total)
    }
}
