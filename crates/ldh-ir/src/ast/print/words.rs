//! The words the printer spells operators, built-ins, buttons and
//! conversions with.

use ldh_tables::{BinOp, SatOp};

use crate::ast::{BinaryOp, Builtin, BuiltinValue, Cast, Check, Conversion, RingOp, WrapOp};
use crate::input::Button;

impl BuiltinValue {
    /// The bare name source spells it with.
    pub const fn word(self) -> &'static str {
        match self {
            BuiltinValue::Ticks => "ticks",
            BuiltinValue::Loading => "loading",
            BuiltinValue::Camera => "camera",
            BuiltinValue::Map => "map",
            BuiltinValue::Tear => "tear",
            BuiltinValue::Lag => "lag",
            BuiltinValue::It => "it",
            BuiltinValue::Line => "line",
            BuiltinValue::OamMaxPerLine => "oam.max_per_line",
            BuiltinValue::BgPal => "bg.pal",
        }
    }
}

/// A text layer as written: `bg` or `fixed`.
pub(super) const fn layer(l: crate::ast::Layer) -> &'static str {
    match l {
        crate::ast::Layer::Bg => "bg",
        crate::ast::Layer::Fixed => "fixed",
    }
}

impl RingOp {
    /// The method's name as source spells it.
    pub fn word(self) -> &'static str {
        match self {
            RingOp::Push => "push",
            RingOp::Pop => "pop",
            RingOp::Top => "top",
            RingOp::Size => "size",
            RingOp::Clear => "clear",
        }
    }
}

impl Builtin {
    /// The built-in's name as source spells it.
    pub const fn word(self) -> &'static str {
        match self {
            Builtin::Abs => "abs",
            Builtin::Sign => "sign",
            Builtin::Min => "min",
            Builtin::Max => "max",
            Builtin::Floor => "floor",
            Builtin::Ceil => "ceil",
            Builtin::Round => "round",
            Builtin::Sin => "sin",
            Builtin::Cos => "cos",
            Builtin::Aim => "aim",
            Builtin::Rand(_) => "rand",
            Builtin::Reseed(_) => "reseed",
            Builtin::Len => "len",
            Builtin::Any => "any",
            Builtin::All => "all",
            Builtin::Count => "count",
            Builtin::First => "first",
            Builtin::Center => "center",
            Builtin::Shown => "shown",
            Builtin::Played => "played",
            Builtin::TileAt => "tile_at",
            Builtin::PropsAt => "props_at",
            Builtin::Settile => "settile",
            Builtin::ClearEdits => "clear_edits",
            Builtin::Repaint => "repaint",
            Builtin::Blit => "blit",
            Builtin::Clear(_) => "clear",
            Builtin::Save => "save",
            Builtin::Restore => "restore",
            Builtin::HasSave => "has_save",
            Builtin::Rotated => "rotated",
            Builtin::AngleOf => "angle_of",
            Builtin::ScrollXAt => "scroll_x_at",
            Builtin::ScrollYAt => "scroll_y_at",
            Builtin::ShowAt => "show_at",
            Builtin::Canvas(op) => op.word(),
        }
    }
}

impl BinaryOp {
    /// The operator as source spells it.
    pub const fn symbol(self) -> &'static str {
        match self {
            BinaryOp::Arith(op) => match op {
                BinOp::Add => "+",
                BinOp::Sub => "-",
                BinOp::Mul => "*",
                BinOp::Div => "/",
                BinOp::Rem => "%",
                BinOp::Lt => "<",
                BinOp::Le => "<=",
                BinOp::Gt => ">",
                BinOp::Ge => ">=",
                BinOp::Eq => "==",
                BinOp::Ne => "!=",
                BinOp::BitAnd => "&",
                BinOp::BitOr => "|",
                BinOp::BitXor => "^",
            },
            BinaryOp::Wrap(WrapOp::Add) => "+%",
            BinaryOp::Wrap(WrapOp::Sub) => "-%",
            BinaryOp::Wrap(WrapOp::Mul) => "*%",
            BinaryOp::Sat(SatOp::Add) => "+|",
            BinaryOp::Sat(SatOp::Sub) => "-|",
            BinaryOp::Shl => "<<",
            BinaryOp::Shr => ">>",
            BinaryOp::And => "&&",
            BinaryOp::Or => "||",
        }
    }
}

/// A button as source spells it.
pub(super) const fn button(b: Button) -> &'static str {
    match b {
        Button::A => "a",
        Button::B => "b",
        Button::Select => "select",
        Button::Start => "start",
        Button::Right => "right",
        Button::Left => "left",
        Button::Up => "up",
        Button::Down => "down",
    }
}

pub(super) fn conversion_word(c: Conversion) -> String {
    match c {
        Conversion::Widen => "widen".into(),
        Conversion::IndexInt => "index_int".into(),
        Conversion::Vel2ToV2 => "vel2_v2".into(),
        Conversion::DirUnit => "dir_unit".into(),
        Conversion::Some => "some".into(),
        Conversion::RowRecord => "row_record".into(),
        Conversion::Cast { cast, check } => {
            let head = match check {
                Check::Checked => "as",
                Check::Unchecked => "as!",
            };
            let kind = match cast {
                Cast::Number => return head.into(),
                Cast::BoolInt => "bool_int",
                Cast::BoolFixed => "bool_fixed",
                Cast::TagInt => "tag_int",
                Cast::IntIndex => "int_index",
                Cast::IntRow => "int_row",
                Cast::IntEnum => "int_enum",
                Cast::IntFrame => "int_frame",
            };
            format!("{head}.{kind}")
        }
    }
}
