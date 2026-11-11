//! D-UNKNOWN-NAME for a field a known type lacks, read or written: `r.nosuch`
//! on a record, `n.nosuch` on a `u8`, `Level.nosuch` on a scene, `self.nosuch`
//! (checker gap audit, unit 1). The message names the type, not the written
//! path (question 150), with the nearest of that type's fields.
//!
//! Only a type whose every member the checker knows can lack one: a record,
//! a declared kind or protocol (its fields, the root `Actor`'s and `alive`),
//! a scene, a number, a `bool`, a `v2` or `vel2`. Anything else, an Unknown
//! base above all, stays silent, so a type this part has not built (a
//! built-in value, `.Index`, a tuple) never draws a false error.

use ldh_syntax::ast::Name;

use crate::builtins;
use crate::check::Checker;
use crate::symbols::{Def, FieldSig};
use crate::ty::Ty;

impl<'a> Checker<'a, '_> {
    /// The type of member `name` of a value of type `base`, reporting
    /// D-UNKNOWN-NAME where `base` is a type whose members are all known and
    /// none is `name`.
    pub fn checked_member(&mut self, base: &Ty, name: Name<'a>) -> Ty {
        let t = self.member_type(base, name.text);
        if let Some((ty, members)) = self.closed_members(base)
            && !members.contains(&name.text)
        {
            self.unknown_field(&ty, &members, name);
        }
        t
    }

    /// The type of field `name` of scene `scene`, reporting D-UNKNOWN-NAME
    /// where the scene declares no such field.
    pub fn checked_scene_field(&mut self, scene: &str, name: Name<'a>) -> Ty {
        let Some(fields) = self.syms.scenes.get(scene) else {
            return Ty::Unknown;
        };
        if let Some(f) = fields.iter().find(|f| f.name == name.text) {
            return f.ty.clone();
        }
        let members = names(fields);
        self.unknown_field(scene, &members, name);
        Ty::Unknown
    }

    /// The name of type `base` and every member it has, when the checker
    /// knows them all; None otherwise.
    fn closed_members(&self, base: &Ty) -> Option<(String, Vec<&'a str>)> {
        let actor = |mut own: Vec<&'a str>| {
            own.extend(builtins::ACTOR_FIELDS);
            own.push("alive");
            own
        };
        let members = match base {
            Ty::Record(r) => names(self.syms.records.get(r.as_str())?),
            Ty::Kind(k) if self.syms.def(k) == Some(Def::Kind) => {
                actor(names(&self.syms.kinds.get(k.as_str())?.fields))
            }
            Ty::Protocol(p) => actor(names(self.syms.protocols.get(p.as_str())?)),
            Ty::Int(_) | Ty::Bool | Ty::Fx | Ty::Px => Vec::new(),
            Ty::V2 | Ty::Vel2 => vec!["x", "y"],
            _ => return None,
        };
        Some((base.to_string(), members))
    }

    /// D-UNKNOWN-NAME for `name` on type `ty`, whose members are `members`.
    pub(crate) fn unknown_field(&mut self, ty: &str, members: &[&str], name: Name<'a>) {
        let near: Vec<String> = crate::nearest::closest(name.text, members.iter().copied())
            .into_iter()
            .map(|m| format!("{ty}.{m}"))
            .collect();
        let qualified = format!("{ty}.{}", name.text);
        let (start, end) = (name.token.start, name.token.end());
        self.report_unknown(&qualified, &near.join(", "), start, end);
    }
}

fn names<'a>(fields: &[FieldSig<'a>]) -> Vec<&'a str> {
    fields.iter().map(|f| f.name).collect()
}
