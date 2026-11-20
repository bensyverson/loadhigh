//! Each expression and place kind, constructed and printed in the scope of
//! `fn add` inside actor `Foe` (ast_fixture).

use ldh_ir::Button;
use ldh_ir::ast::*;
use ldh_tables::{BinOp, SatOp, Scalar, Value};

use crate::ast_fixture::*;

fn grid() -> Expr {
    name(
        Type::Array(Box::new(Type::Record(RecordId(0))), 4),
        Name::Global(GlobalId(1)),
    )
}

#[test]
fn constants_print_their_value_and_type() {
    assert_eq!(show(&u8c(3)), "3u8");
    assert_eq!(show(&konst(-1, Scalar::I8)), "-1i8");
    assert_eq!(
        show(&ex(Type::BOOL, ExprKind::Const(Value::bool(true)))),
        "true"
    );
    assert_eq!(show(&konst(384, Scalar::Fx)), "1.5fx");
    assert_eq!(show(&konst(-64, Scalar::Px)), "-0.25px");
    assert_eq!(show(&konst(1, Scalar::Fx)), "0.00390625fx");
}

#[test]
fn text_template_and_none() {
    assert_eq!(show(&text("hi")), "\"hi\"");
    let parts = vec![
        TemplatePart::Text(Glyphs::plain("hp ")),
        TemplatePart::Hole {
            value: x(),
            format: None,
        },
        TemplatePart::Text(Glyphs::plain(" / ")),
        TemplatePart::Hole {
            value: local(1, Type::U16),
            format: Some("3".into()),
        },
    ];
    assert_eq!(
        show(&ex(Type::Text, ExprKind::Template(parts))),
        "f\"hp {x} / {n:3}\""
    );
    assert_eq!(show(&ex(opt_foe(), ExprKind::None)), "none");
}

/// A text holds its glyphs, escapes read (review rv104 F1), and prints
/// them back escaped, so the printed literal reads as the same glyphs.
#[test]
fn a_text_prints_its_glyphs_escaped() {
    let g = Glyphs(vec![
        Glyph::Char('"'),
        Glyph::Char('\\'),
        Glyph::Char('{'),
        Glyph::Char('}'),
        Glyph::Char('\n'),
        Glyph::Char('\u{7}'),
        Glyph::Named("btn_a".into()),
        Glyph::Char('é'),
    ]);
    assert_eq!(g.len(), 8);
    assert_eq!(
        show(&ex(Type::Text, ExprKind::Text(g))),
        r#""\"\\\{\}\n\u{7}\g{btn_a}é""#
    );
}

#[test]
fn names_print_by_what_they_resolve_to() {
    let cases = [
        (Name::Local(LocalSlot(0)), "x"),
        (Name::Local(LocalSlot(2)), "%2"),
        (Name::Param(ParamIx(1)), "b"),
        (Name::OwnerField(FieldIx(0)), "@hp"),
        (Name::OwnerField(FieldIx(1)), "@pos"),
        (Name::SelfActor, "self"),
        (Name::Single(KindId(0)), "Foe"),
        (Name::Global(GlobalId(0)), "score"),
        (Name::Table(TableId(0)), "kinds"),
        (Name::Asset(AssetId(0)), "hero"),
        (Name::Pool(PoolId(0)), "foes"),
        (Name::Builtin(BuiltinValue::Ticks), "ticks"),
        (Name::Builtin(BuiltinValue::Loading), "loading"),
        (Name::Builtin(BuiltinValue::Camera), "camera"),
        (Name::Builtin(BuiltinValue::Map), "map"),
        (Name::Builtin(BuiltinValue::Tear), "tear"),
        (Name::Builtin(BuiltinValue::Lag), "lag"),
        (Name::Builtin(BuiltinValue::It), "it"),
        (Name::Builtin(BuiltinValue::Line), "line"),
        (
            Name::Builtin(BuiltinValue::OamMaxPerLine),
            "oam.max_per_line",
        ),
    ];
    for (n, want) in cases {
        assert_eq!(show(&name(Type::U8, n)), want, "{n:?}");
    }
}

#[test]
fn a_register_prints_as_the_module_names_it() {
    // RegisterIx indexes ldh-std's table (rulings ▸ Sixty-ninth round 1):
    // 0 is div, the first line of std/reg.ldh; 30 is ly.
    let ly = ldh_std::reg::find("ly").expect("ly") as u32;
    assert_eq!(
        show(&name(Type::U8, Name::Register(RegisterIx(0)))),
        "reg.div"
    );
    assert_eq!(
        show(&name(Type::U8, Name::Register(RegisterIx(ly)))),
        "reg.ly"
    );
    assert_eq!(
        show(&name(Type::U8, Name::Register(RegisterIx(999)))),
        "reg.?999"
    );
}

#[test]
fn members_and_rows_name_their_declaration() {
    assert_eq!(
        show(&ex(Type::Dir, ExprKind::Member(MemberIx(2)))),
        "Dir.left"
    );
    let mode = ex(Type::Enum(EnumId(0)), ExprKind::Member(MemberIx(1)));
    assert_eq!(show(&mode), "Mode.jump");
    let row = ex(
        Type::Row(TableId(0), IndexWidth::U8),
        ExprKind::Row(TableId(0), RowIx(0)),
    );
    assert_eq!(show(&row), "kinds.SLIME");
}

#[test]
fn fields_are_named_by_the_receiver_type() {
    let fe = |base: Expr, ix: u32| {
        ex(
            Type::U8,
            ExprKind::Field {
                base: bx(base),
                field: FieldIx(ix),
            },
        )
    };
    assert_eq!(show(&fe(f(), 0)), "f.hp");
    assert_eq!(show(&fe(f(), 6)), "f.anim");
    assert_eq!(show(&fe(local(4, Type::V2), 1)), "v.y");
    assert_eq!(show(&fe(local(0, Type::TileProps), 1)), "x.hazard");
    let row = ex(
        Type::Row(TableId(0), IndexWidth::U8),
        ExprKind::Row(TableId(0), RowIx(0)),
    );
    assert_eq!(show(&fe(row, 0)), "kinds.SLIME.hp");
    let proto = local(3, Type::Protocol(ProtocolId(0)));
    assert_eq!(show(&fe(proto, 1)), "f.pos");
    let element = ex(
        Type::Record(RecordId(0)),
        ExprKind::Index {
            base: bx(grid()),
            index: bx(i()),
        },
    );
    assert_eq!(show(&element), "grid[i]");
    assert_eq!(show(&fe(element, 1)), "grid[i].atk");
}

#[test]
fn optional_link_and_coalesce() {
    let link = ex(
        Type::Optional(Box::new(Type::U8)),
        ExprKind::OptField {
            base: bx(local(3, opt_foe())),
            field: FieldIx(0),
        },
    );
    assert_eq!(show(&link), "f?.hp");
    let both = ex(
        Type::U8,
        ExprKind::Coalesce {
            value: bx(link),
            default: bx(u8c(0)),
        },
    );
    assert_eq!(show(&both), "(f?.hp ?? 0u8)");
}

#[test]
fn buttons_and_scene_maps() {
    let held = ExprKind::Button {
        set: ButtonSet::Held,
        button: Button::A,
    };
    assert_eq!(show(&ex(Type::BOOL, held)), "held.a");
    let pressed = ExprKind::Button {
        set: ButtonSet::Pressed,
        button: Button::Start,
    };
    assert_eq!(show(&ex(Type::BOOL, pressed)), "pressed.start");
    let released = ExprKind::Button {
        set: ButtonSet::Released,
        button: Button::Down,
    };
    assert_eq!(show(&ex(Type::BOOL, released)), "released.down");
    let map = ex(Type::Asset(AssetKind::Map), ExprKind::SceneMap(SceneId(0)));
    assert_eq!(show(&map), "Level.map");
}

#[test]
fn unary_operators_carry_their_type() {
    let un = |op, ty: Type, e| ex(ty, ExprKind::Unary { op, operand: bx(e) });
    assert_eq!(
        show(&un(UnaryOp::Neg, Type::I8, local(0, Type::I8))),
        "(-x : i8)"
    );
    assert_eq!(show(&un(UnaryOp::BitNot, Type::U8, x())), "(~x : u8)");
    assert_eq!(show(&un(UnaryOp::Not, Type::BOOL, c())), "(!c)");
}

/// 04 §6: two integer types compare by exact value, the hard line's one
/// exception, so such a comparison has two operand types, not one.
#[test]
fn a_comparison_of_two_integer_types_carries_both() {
    let mixed = Operands::Compare {
        lhs: Scalar::I8,
        rhs: Scalar::U16,
    };
    let lt = bin(
        BinaryOp::Arith(BinOp::Lt),
        mixed,
        Type::BOOL,
        local(0, Type::I8),
        local(1, Type::U16),
    );
    assert_eq!(show(&lt), "(x < n : i8 with u16)");
}

#[test]
fn binary_nodes_print_their_row() {
    let u8row = Operands::Scalar(Scalar::U8);
    let add = BinaryOp::Arith(BinOp::Add);
    assert_eq!(
        show(&bin(add, u8row.clone(), Type::U8, x(), u8c(3))),
        "(x + 3u8 : u8)"
    );
    let n = local(1, Type::U16);
    let lt = bin(
        BinaryOp::Arith(BinOp::Lt),
        Operands::Scalar(Scalar::U16),
        Type::BOOL,
        n,
        konst(300, Scalar::U16),
    );
    assert_eq!(show(&lt), "(n < 300u16 : u16)");
    let v = || local(4, Type::V2);
    let vv = bin(add, Operands::Vector(Vector::V2), Type::V2, v(), v());
    assert_eq!(show(&vv), "(v + v : v2)");
    let vs = bin(
        BinaryOp::Arith(BinOp::Mul),
        Operands::VectorScalar(Vector::V2, Scalar::Fx),
        Type::V2,
        v(),
        konst(384, Scalar::Fx),
    );
    assert_eq!(show(&vs), "(v * 1.5fx : v2 by fx)");
    let shift = Operands::Shift {
        value: Scalar::U8,
        count: Scalar::U8,
    };
    let shl = bin(BinaryOp::Shl, shift, Type::U8, x(), i());
    assert_eq!(show(&shl), "(x << i : u8 by u8)");
    let dir = |m| ex(Type::Dir, ExprKind::Member(MemberIx(m)));
    let eq = bin(
        BinaryOp::Arith(BinOp::Eq),
        Operands::Equality(Type::Dir),
        Type::BOOL,
        dir(2),
        dir(0),
    );
    assert_eq!(show(&eq), "(Dir.left == Dir.up : Dir)");
    let and = bin(
        BinaryOp::And,
        Operands::Scalar(Scalar::Bool),
        Type::BOOL,
        c(),
        c(),
    );
    assert_eq!(show(&and), "(c && c : bool)");
    let vel = || local(4, Type::Vel2);
    let vel_sum = bin(
        add,
        Operands::Vector(Vector::Vel2),
        Type::Vel2,
        vel(),
        vel(),
    );
    assert_eq!(show(&vel_sum), "(v + v : vel2)");
}

#[test]
fn every_binary_operator_has_its_symbol() {
    let ops = [
        (BinaryOp::Arith(BinOp::Add), "+"),
        (BinaryOp::Arith(BinOp::Sub), "-"),
        (BinaryOp::Arith(BinOp::Mul), "*"),
        (BinaryOp::Arith(BinOp::Div), "/"),
        (BinaryOp::Arith(BinOp::Rem), "%"),
        (BinaryOp::Arith(BinOp::Lt), "<"),
        (BinaryOp::Arith(BinOp::Le), "<="),
        (BinaryOp::Arith(BinOp::Gt), ">"),
        (BinaryOp::Arith(BinOp::Ge), ">="),
        (BinaryOp::Arith(BinOp::Eq), "=="),
        (BinaryOp::Arith(BinOp::Ne), "!="),
        (BinaryOp::Arith(BinOp::BitAnd), "&"),
        (BinaryOp::Arith(BinOp::BitOr), "|"),
        (BinaryOp::Arith(BinOp::BitXor), "^"),
        (BinaryOp::Wrap(WrapOp::Add), "+%"),
        (BinaryOp::Wrap(WrapOp::Sub), "-%"),
        (BinaryOp::Wrap(WrapOp::Mul), "*%"),
        (BinaryOp::Sat(SatOp::Add), "+|"),
        (BinaryOp::Sat(SatOp::Sub), "-|"),
        (BinaryOp::Shl, "<<"),
        (BinaryOp::Shr, ">>"),
        (BinaryOp::And, "&&"),
        (BinaryOp::Or, "||"),
    ];
    for (op, sym) in ops {
        let e = bin(op, Operands::Scalar(Scalar::U8), Type::U8, x(), x());
        assert_eq!(show(&e), format!("(x {sym} x : u8)"), "{op:?}");
    }
}

fn conv(conversion: Conversion, ty: Type, value: Expr) -> Expr {
    ex(
        ty,
        ExprKind::Convert {
            conversion,
            value: bx(value),
        },
    )
}

#[test]
fn every_conversion_is_a_node() {
    let cast = |cast, check| Conversion::Cast { cast, check };
    let index = Type::Index(IndexOf::Global(GlobalId(1)), IndexWidth::U8);
    let row_ty = Type::Row(TableId(0), IndexWidth::U8);
    let row = ex(row_ty.clone(), ExprKind::Row(TableId(0), RowIx(0)));
    let cases = [
        (conv(Conversion::Widen, Type::U16, x()), "widen<u16>(x)"),
        (
            conv(Conversion::IndexInt, Type::U8, local(6, index.clone())),
            "index_int<u8>(i)",
        ),
        (
            conv(Conversion::Vel2ToV2, Type::V2, local(4, Type::Vel2)),
            "vel2_v2<v2>(v)",
        ),
        (
            conv(
                Conversion::DirUnit,
                Type::V2,
                ex(Type::Dir, ExprKind::Member(MemberIx(0))),
            ),
            "dir_unit<v2>(Dir.up)",
        ),
        (conv(Conversion::Some, opt_foe(), f()), "some<Foe?>(f)"),
        (
            conv(
                Conversion::RowRecord,
                Type::Record(RecordId(0)),
                row.clone(),
            ),
            "row_record<Stats>(kinds.SLIME)",
        ),
        (
            conv(
                cast(Cast::Number, Check::Checked),
                Type::U8,
                local(1, Type::U16),
            ),
            "as<u8>(n)",
        ),
        (
            conv(
                cast(Cast::Number, Check::Unchecked),
                Type::U8,
                local(1, Type::U16),
            ),
            "as!<u8>(n)",
        ),
        (
            conv(cast(Cast::BoolInt, Check::Checked), Type::U8, c()),
            "as.bool_int<u8>(c)",
        ),
        (
            conv(cast(Cast::BoolFixed, Check::Checked), Type::PX, c()),
            "as.bool_fixed<px>(c)",
        ),
        (
            conv(cast(Cast::TagInt, Check::Checked), Type::U8, row),
            "as.tag_int<u8>(kinds.SLIME)",
        ),
        (
            conv(cast(Cast::IntIndex, Check::Checked), index, x()),
            "as.int_index<grid.Index>(x)",
        ),
        (
            conv(cast(Cast::IntRow, Check::Checked), row_ty, x()),
            "as.int_row<kinds.Row>(x)",
        ),
        (
            conv(
                cast(Cast::IntEnum, Check::Unchecked),
                Type::Enum(EnumId(0)),
                x(),
            ),
            "as!.int_enum<Mode>(x)",
        ),
    ];
    for (e, want) in cases {
        assert_eq!(show(&e), want);
    }
}

#[test]
fn an_if_expression() {
    let e = ex(
        Type::U8,
        ExprKind::If {
            cond: bx(c()),
            then: bx(x()),
            otherwise: bx(u8c(3)),
        },
    );
    assert_eq!(show(&e), "(if c then x else 3u8)");
}
