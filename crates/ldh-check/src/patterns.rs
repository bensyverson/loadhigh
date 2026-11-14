//! Patterns: binders, members and variants (`.Heal(t)`, `Action.Heal(t)`),
//! payloads (D-PATTERN-MISSING-PAYLOAD) and the exhaustiveness of `match`
//! (D-MATCH-NOT-EXHAUSTIVE), 03 ▸ Unions. A bare name always binds (rulings ▸
//! Twenty-fifth round 1), except that one naming a member of the matched
//! value's type is D-BARE-MEMBER (open question 37).

use ldh_syntax::ast::{Name, Pattern, PatternShape};

/// Every name pattern `p` binds: a lone name, and the lone names inside a
/// tuple's or a variant's parentheses. Iterative, as deep as `p` goes.
pub(crate) fn binders(p: Pattern<'_>) -> Vec<Name<'_>> {
    let mut out = Vec::new();
    let mut stack = vec![p];
    while let Some(p) = stack.pop() {
        match p.shape() {
            PatternShape::Path { path, subs: None } if path.len() == 1 => out.push(path[0]),
            PatternShape::Path { subs: Some(s), .. }
            | PatternShape::Member { subs: Some(s), .. }
            | PatternShape::Tuple(s) => stack.extend(s),
            _ => {}
        }
    }
    out
}
