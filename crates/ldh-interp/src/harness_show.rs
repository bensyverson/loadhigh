//! What a test's failure shows (harness.rs): each side of its condition
//! as the source writes the value, and which conditions only the ROM can
//! judge.

use ldh_ir::ast::{Arg, BuiltinValue, Expr, ExprKind, Name, TemplatePart, Type};

use crate::memory::World;
use crate::model::{Model, origin_text};
use crate::value::Val;

/// `: lhs is 15, rhs is 3` for the sides a condition evaluated, each with
/// the value it had then; a side whose text is its value (a literal) is
/// left out.
pub(crate) fn sides(model: &Model<'_>, world: &World<'_>, read: &[(&Expr, Val)]) -> String {
    let parts: Vec<String> = read
        .iter()
        .filter_map(|(side, v)| {
            let text = origin_text(model.program, &side.origin);
            let shown = show(model, world, v, &side.ty);
            (shown != text).then(|| format!("{text} is {shown}"))
        })
        .collect();
    if parts.is_empty() {
        String::new()
    } else {
        format!(": {}", parts.join(", "))
    }
}

/// A value as the source writes it: a reference by its kind and slot while
/// it is live, `none` once it is not (`World::resolve`, the one test of
/// whether it reads as `none`), so a message never names an actor the
/// language has ended.
fn show(model: &Model<'_>, world: &World<'_>, v: &Val, ty: &Type) -> String {
    match (v, ty) {
        (Val::Num(n), Type::Enum(id)) => {
            let e = &model.typed.enums[id.index()];
            match e.members.get(n.raw() as usize) {
                Some(m) => format!("{}.{m}", e.name),
                None => n.raw().to_string(),
            }
        }
        // A row by its name, or a nameless one by its subscript.
        (Val::Num(n), Type::Row(t, _)) => {
            let table = &model.typed.tables[t.index()];
            match table.rows.get(n.raw() as usize) {
                Some(r) => match &r.name {
                    Some(name) => format!("{}.{name}", table.name),
                    None => format!("{}[{}]", table.name, n.raw()),
                },
                None => n.raw().to_string(),
            }
        }
        (Val::Num(n), _) => crate::report::value(*n),
        (Val::Vec2(x, y), _) => format!(
            "({}, {})",
            crate::report::value(*x),
            crate::report::value(*y)
        ),
        (Val::Actor(None), _) => "none".to_owned(),
        (Val::Actor(Some(r)), _) => match world.resolve(*r) {
            Ok(Some(_)) => {
                let kind = model.kinds[model.groups[r.group].kind].name;
                format!("{kind}[{}]", r.slot)
            }
            _ => "none".to_owned(),
        },
        (Val::Array(xs), Type::Array(elem, _)) => {
            let items: Vec<String> = xs.iter().map(|x| show(model, world, x, elem)).collect();
            format!("[{}]", items.join(", "))
        }
        _ => "a value".to_owned(),
    }
}

/// Whether `e` reads `lag` or `tear` anywhere in it, the ROM's own
/// measurements, which the interpreter has no timing model for (07 ▸
/// `ldh test`).
pub(crate) fn reads_rom_only(e: &Expr) -> bool {
    let any = |es: &[Expr]| es.iter().any(reads_rom_only);
    match &e.kind {
        ExprKind::Name(Name::Builtin(BuiltinValue::Lag | BuiltinValue::Tear)) => true,
        ExprKind::Binary { lhs, rhs, .. } => reads_rom_only(lhs) || reads_rom_only(rhs),
        ExprKind::Unary { operand: x, .. }
        | ExprKind::Convert { value: x, .. }
        | ExprKind::Field { base: x, .. }
        | ExprKind::OptField { base: x, .. }
        | ExprKind::Alive(x)
        | ExprKind::OptAlive(x)
        | ExprKind::Is { value: x, .. } => reads_rom_only(x),
        ExprKind::Index { base: a, index: b }
        | ExprKind::Coalesce {
            value: a,
            default: b,
        }
        | ExprKind::Vector { x: a, y: b } => reads_rom_only(a) || reads_rom_only(b),
        ExprKind::If {
            cond,
            then,
            otherwise,
        } => reads_rom_only(cond) || reads_rom_only(then) || reads_rom_only(otherwise),
        ExprKind::Call(c) | ExprKind::ChainCall(c) => c.args.iter().any(|a| match a {
            Arg::Value(x) => reads_rom_only(x),
            Arg::Inout(_) => false,
        }),
        ExprKind::Record { fields: xs, .. }
        | ExprKind::Variant { payload: xs, .. }
        | ExprKind::Array(xs) => any(xs),
        ExprKind::ArrayRule {
            from, to, element, ..
        } => reads_rom_only(from) || reads_rom_only(to) || reads_rom_only(element),
        ExprKind::Template(parts) => parts.iter().any(|p| match p {
            TemplatePart::Hole { value, .. } => reads_rom_only(value),
            TemplatePart::Text(_) => false,
        }),
        _ => false,
    }
}
