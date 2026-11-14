//! The rules on a union variant's payload (payload_rules.rs), run where
//! the elaborator decides the union of a variant's call, `.Heal(…)` or
//! `Act.Heal(…)` (design part 12 ▸ Where the checks no judge owns live,
//! Revision 901). They read the CST node the Core node stands for
//! (moved_checks.rs ▸ cst_node).

use ldh_ir::ast::{Origin, Type};
use ldh_syntax::ast::CallExpr;

use crate::payload_rules::PayloadRules;
use crate::symbols::FieldSig;
use crate::ty::Ty;

use super::Elab;

impl<'a> Elab<'a, '_> {
    /// The payload rules on the call at `origin` of variant `v` of union
    /// `t`: whether any refused it.
    #[inline(never)]
    pub(super) fn payload_call_rules(&mut self, origin: Origin, t: &Type, v: &str) -> bool {
        let Some((callee, fields)) = self.payload_fields(t, v) else {
            return false;
        };
        let Some(c) = self.cst_node(origin).and_then(CallExpr::cast) else {
            return false;
        };
        let mut rules = PayloadRules::new(&self.files[origin.file.0 as usize]);
        rules.call(c, &callee, &fields);
        let diags = rules.diags;
        let refused = !diags.is_empty();
        self.report_moved(diags);
        refused
    }

    /// Variant `v` of union `t` as a call names it (`Act.Heal`), with its
    /// payload's fields as the symbols declare them.
    fn payload_fields(&self, t: &Type, v: &str) -> Option<(String, Vec<FieldSig<'a>>)> {
        let Ty::Union(u) = self.decls.old(t) else {
            return None;
        };
        let variant = self
            .decls
            .syms
            .unions
            .get(u.as_str())?
            .iter()
            .find(|x| x.name == v)?;
        Some((format!("{u}.{v}"), variant.fields.clone()))
    }
}
