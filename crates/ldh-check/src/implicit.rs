//! Members written Swift-style (rulings ▸ Twenty-fifth round 1 and 5; 03 ▸
//! Inference, rules 2 and 5): `.down` and `.Fight(target: t)` are typed by
//! the type their context expects, which flows down before they are visited,
//! never searched for. Where the language gives no expected type the checker
//! asks for an annotation (D-ANNOTATION-NEEDED); a bare name written for a
//! member of the expected type is D-BARE-MEMBER (open question 37); a member
//! the type lacks is D-UNKNOWN-NAME. A variant's payload is
//! variant_args.rs's.

use ldh_syntax::ast::{Name, Pattern, PatternShape};

use crate::ty::Ty;

/// The enum or union an expected type names members of: `Dir?` names
/// `Dir`'s.
#[derive(Clone, Copy)]
pub(crate) enum Members<'t> {
    Enum(&'t str),
    Union(&'t str),
    /// A table's row type, whose members are its row names (rulings ▸
    /// Forty-ninth round 19): by the table's name, which qualifies them
    /// (`foe_kinds.SLIME`), and its integer.
    Row(&'t str),
}

impl<'t> Members<'t> {
    pub fn of(want: &'t Ty) -> Option<Self> {
        match want {
            Ty::Enum(e) => Some(Members::Enum(e)),
            Ty::Union(u) => Some(Members::Union(u)),
            Ty::Row(t, _) => Some(Members::Row(t)),
            Ty::Optional(t) => Members::of(t),
            _ => None,
        }
    }

    /// The name that qualifies a member: the type's, or a row's table.
    pub fn name(self) -> &'t str {
        match self {
            Members::Enum(n) | Members::Union(n) | Members::Row(n) => n,
        }
    }

    pub fn what(self) -> &'static str {
        match self {
            Members::Enum(_) => "member",
            Members::Union(_) => "variant",
            Members::Row(..) => "row",
        }
    }
}

/// The name a pattern binds when it is a single name.
pub(crate) fn single_binder(p: Pattern<'_>) -> Option<Name<'_>> {
    match p.shape() {
        PatternShape::Path { path, subs: None } if path.len() == 1 => Some(path[0]),
        _ => None,
    }
}
