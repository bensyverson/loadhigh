//! A `Dir` made its unit `v2` (03 ▸ Enums; 04 §6), where the typed AST
//! holds the conversion (`Conversion::DirUnit`): which operators make one
//! is the elaborator's to decide (part 12 ▸ The sugar table), never this
//! interpreter's.

use ldh_tables::{Scalar, Value};

use crate::error::{R, Unsupported};
use crate::value::Val;

/// The unit vector each `Dir` member points along, by its tag (`up`,
/// `down`, `left`, `right`, the built-in's order), screen `y` growing down
/// (04 ▸ Byte angles: "the screen's y grows downward").
const UNITS: [(i64, i64); 4] = [(0, -1), (0, 1), (-1, 0), (1, 0)];

/// The unit `v2`, `px` components, of the `Dir` whose tag is `tag`.
pub fn unit(tag: i64, at: &str) -> R<Val> {
    let (x, y) = usize::try_from(tag)
        .ok()
        .and_then(|i| UNITS.get(i))
        .ok_or_else(|| Unsupported::new("a Dir with no member of this tag", at))?;
    let px = |c: i64| Value::new(c << Scalar::Px.frac(), Scalar::Px);
    Ok(Val::Vec2(px(*x), px(*y)))
}
