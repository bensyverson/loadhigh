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
    // A worklist, so a type nested deep costs heap, not stack.
    let mut todo = vec![s];
    while let Some(s) = todo.pop() {
        let (decls, storages) = match s {
            Storage::Array(elem, _) => {
                todo.push(elem);
                continue;
            }
            Storage::Record(id, fields) => (&typed.records[id.index()].fields, fields),
            Storage::Union(id, variants) => {
                (&typed.unions[id.index()].variants[0].fields, &variants[0])
            }
            Storage::Scalar(_)
            | Storage::Vec2(_)
            | Storage::Actor
            | Storage::Asset(_)
            | Storage::Text
            | Storage::Ring(..) => continue,
        };
        if decls.iter().any(|d| d.default.is_some()) {
            return true;
        }
        todo.extend(storages);
    }
    false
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
            Init::Defaults => self.start_image(&f.storage),
        }
    }

    /// The value a place of storage `s` with no initializer starts at. A
    /// default is evaluated as a construction's left-out field is
    /// (forms.rs ▸ `DefaultOf::Field`): in its declaration's scope, with no
    /// locals, once for each place it fills, fields in declaration order
    /// and elements in index order. A worklist, so a type nested deep costs
    /// heap, not stack: each default is evaluated at the place's own depth.
    pub fn start_image(&mut self, s: &Storage) -> R<Val> {
        let typed = self.model.typed;
        let mut tasks = vec![Start::Place(s)];
        let mut out: Vec<Val> = Vec::new();
        while let Some(task) = tasks.pop() {
            match task {
                Start::Place(s) => match s {
                    Storage::Array(elem, n) => {
                        tasks.push(Start::Array(*n));
                        tasks.extend(std::iter::repeat_n(Start::Place(elem), *n));
                    }
                    Storage::Record(id, fields) => {
                        let decls = &typed.records[id.index()].fields;
                        tasks.push(Start::Record(fields.len()));
                        push_fields(&mut tasks, decls, fields);
                    }
                    Storage::Union(id, variants) => {
                        let decls = &typed.unions[id.index()].variants[0].fields;
                        tasks.push(Start::Variant(variants[0].len()));
                        push_fields(&mut tasks, decls, &variants[0]);
                    }
                    Storage::Scalar(_)
                    | Storage::Vec2(_)
                    | Storage::Actor
                    | Storage::Asset(_)
                    | Storage::Text
                    | Storage::Ring(..) => {
                        out.push(s.zero());
                    }
                },
                Start::Default(e, s) => {
                    let v = self.value(e, &mut Env::default(), 0)?;
                    out.push(store_as(v, s, self.text(&e.origin))?);
                }
                Start::Array(n) => {
                    let items = out.split_off(out.len() - n);
                    out.push(Val::Array(items));
                }
                Start::Record(n) => {
                    let fields = out.split_off(out.len() - n);
                    out.push(Val::Record(fields));
                }
                Start::Variant(n) => {
                    let payload = out.split_off(out.len() - n);
                    out.push(Val::Variant(0, payload));
                }
            }
        }
        Ok(out.pop().expect("the place's start"))
    }
}

/// What [`Exec::start_image`] has left to do: start a place, evaluate a
/// field's default, or build a composite from the values its parts left.
#[derive(Clone, Copy)]
enum Start<'e, 's> {
    Place(&'s Storage),
    Default(&'e ldh_ir::ast::Expr, &'s Storage),
    Array(usize),
    Record(usize),
    Variant(usize),
}

/// Each field's start, last first so that the first is taken first: its
/// default, else its type's start.
fn push_fields<'e, 's>(
    tasks: &mut Vec<Start<'e, 's>>,
    decls: &'e [FieldDecl],
    storages: &'s [Storage],
) {
    for (d, s) in decls.iter().zip(storages).rev() {
        tasks.push(match &d.default {
            Some(e) => Start::Default(e, s),
            None => Start::Place(s),
        });
    }
}
