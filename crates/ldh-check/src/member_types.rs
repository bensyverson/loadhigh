//! The written types of a protocol's fields and a union variant's payload
//! fields, judged in the walk as a record's fields are (items.rs ▸
//! record_defaults): each is resolved against the file's own view of the
//! symbols, so a name nothing declares, or a module's type in a file
//! without its `use`, is D-UNKNOWN-NAME there (review rv63 F10), and a
//! type that is or holds a pool is D-POOL-TYPE-PLACE at the field's name,
//! as an actor's field is (rulings ▸ Seventy-first round 1).

use ldh_syntax::ast::{Item, Name, TypeRef};

use crate::check::Checker;

impl<'a> Checker<'a, '_> {
    /// Judges each field of protocol or union `item`. Out of line, so
    /// items.rs's `item` frame stays as it was (tests/depth.rs).
    #[inline(never)]
    pub(crate) fn member_fields(&mut self, item: &Item<'a>) {
        let mut fields: Vec<(Name<'a>, TypeRef<'a>)> = item
            .proto_fields()
            .iter()
            .filter_map(|f| f.name().zip(f.ty()))
            .collect();
        for v in item.variants() {
            fields.extend(v.fields().filter_map(|f| f.name().zip(f.ty())));
        }
        for (n, t) in fields {
            self.resolve_type(t);
            let at = (n.token.start, n.token.end());
            self.pool_written(crate::pool_param::FIELD_PLACE, n.text, at, t);
        }
    }
}
