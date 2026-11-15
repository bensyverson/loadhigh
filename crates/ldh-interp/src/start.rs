//! What a place with no initializer starts at: its type's defaults
//! (rulings ▸ Eighty-eighth round 10; 03 ▸ Records and Unions; 04 ▸
//! Power-on). A record's fields take their defaults, recursively, nested
//! records and every array element included, a field with no default its
//! type's start, as if the place were written `R()`; a union starts as its
//! first variant, its payload the same way; any other type at its zero.

use ldh_ir::ast::{FieldDecl, Program};

use crate::error::R;
use crate::exec::Exec;
use crate::model::{FieldDef, Init};
use crate::trail::Env;
use crate::value::{Storage, Val, store_as};

/// Whether a place of storage `s` with no initializer starts anywhere but
/// its zero: whether a record it holds, or its union's first variant, has a
/// field with a default.
pub fn reaches_a_default(s: &Storage, typed: &Program) -> bool {
    match s {
        Storage::Array(elem, _) => reaches_a_default(elem, typed),
        Storage::Record(id, fields) => {
            any_default(&typed.records[id.index()].fields, fields, typed)
        }
        Storage::Union(id, variants) => any_default(
            &typed.unions[id.index()].variants[0].fields,
            &variants[0],
            typed,
        ),
        Storage::Scalar(_) | Storage::Vec2(_) | Storage::Actor | Storage::Asset => false,
    }
}

fn any_default(decls: &[FieldDecl], storages: &[Storage], typed: &Program) -> bool {
    decls
        .iter()
        .zip(storages)
        .any(|(d, s)| d.default.is_some() || reaches_a_default(s, typed))
}

impl<'a> Exec<'_, 'a> {
    /// The start of field or `var` `f`: its default or initializer, a
    /// built-in start, or with none its type's defaults.
    pub fn start_of(&mut self, f: &FieldDef<'a>) -> R<Val> {
        match f.init {
            Init::Expr(e) => {
                let v = self.value(e, &mut Env::default(), 0)?;
                store_as(v, &f.storage, self.text(&e.origin))
            }
            Init::Value(v) => Ok(Val::Num(v)),
            Init::Zero => Ok(f.storage.zero()),
            Init::Defaults => self.start_image(&f.storage, f.name),
        }
    }

    /// The value a place of storage `s` with no initializer starts at; `at`
    /// names the place for an error. A default is evaluated as a
    /// construction's left-out field is (forms.rs ▸ `DefaultOf::Field`):
    /// in its declaration's scope, with no locals, once for each place it
    /// fills, fields in declaration order and elements in index order.
    pub fn start_image(&mut self, s: &Storage, at: &str) -> R<Val> {
        let typed = self.model.typed;
        match s {
            Storage::Array(elem, n) => {
                let mut items = Vec::with_capacity(*n);
                for _ in 0..*n {
                    items.push(self.start_image(elem, at)?);
                }
                Ok(Val::Array(items))
            }
            Storage::Record(id, fields) => {
                let decls = &typed.records[id.index()].fields;
                Ok(Val::Record(self.fields_start(decls, fields, at)?))
            }
            Storage::Union(id, variants) => {
                let decls = &typed.unions[id.index()].variants[0].fields;
                Ok(Val::Variant(0, self.fields_start(decls, &variants[0], at)?))
            }
            Storage::Scalar(_) | Storage::Vec2(_) | Storage::Actor | Storage::Asset => Ok(s.zero()),
        }
    }

    /// Each field's start: its default, else its type's start.
    fn fields_start(
        &mut self,
        decls: &'a [FieldDecl],
        storages: &[Storage],
        at: &str,
    ) -> R<Vec<Val>> {
        let mut out = Vec::with_capacity(storages.len());
        for (d, s) in decls.iter().zip(storages) {
            out.push(match &d.default {
                Some(e) => {
                    let v = self.value(e, &mut Env::default(), 0)?;
                    store_as(v, s, self.text(&e.origin))?
                }
                None => self.start_image(s, at)?,
            });
        }
        Ok(out)
    }
}
