//! The typed AST's `Type`: concrete by construction, and printed as an
//! annotation spells it.

use ldh_ir::ast::*;
use ldh_tables::Scalar;

use crate::ast_fixture::program;

/// Every variant of `Type`, matched with no wildcard, so a new variant does
/// not compile until it is placed here. None is Unknown, a literal type or
/// a tuple: design part 12 ▸ The typed AST 1. `Error` is the one type that
/// is not concrete, and only a refused program's tree holds it (Revision
/// 960).
fn concrete(t: &Type) -> bool {
    match t {
        Type::Unit
        | Type::Scalar(_)
        | Type::V2
        | Type::Vel2
        | Type::Text
        | Type::Dir
        | Type::Choice
        | Type::TileProps
        | Type::Asset(_)
        | Type::Enum(_)
        | Type::Union(_)
        | Type::Record(_)
        | Type::Kind(_)
        | Type::Protocol(_)
        | Type::Pool(_)
        | Type::ProtocolPool(_)
        | Type::Tile(_)
        | Type::Map(_)
        | Type::Index(..)
        | Type::Row(..)
        | Type::Frame(_)
        | Type::Anim(_) => true,
        Type::Optional(t) | Type::Array(t, _) | Type::Ring(t, _) => concrete(t),
        Type::Error => false,
    }
}

fn every_type() -> Vec<(Type, &'static str)> {
    vec![
        (Type::Unit, "()"),
        (Type::U8, "u8"),
        (Type::I8, "i8"),
        (Type::U16, "u16"),
        (Type::I16, "i16"),
        (Type::U32, "u32"),
        (Type::I32, "i32"),
        (Type::FX, "fx"),
        (Type::PX, "px"),
        (Type::BOOL, "bool"),
        (Type::V2, "v2"),
        (Type::Vel2, "vel2"),
        (Type::Text, "text"),
        (Type::Dir, "Dir"),
        (Type::Choice, "Choice"),
        (Type::TileProps, "TileProps"),
        (Type::Asset(AssetKind::Sprite), "sprite"),
        (Type::Asset(AssetKind::Tiles), "tiles"),
        (Type::Asset(AssetKind::Palette), "palette"),
        (Type::Asset(AssetKind::Sfx), "sfx"),
        (Type::Asset(AssetKind::Song), "song"),
        (Type::Asset(AssetKind::Map), "map"),
        (Type::Asset(AssetKind::Picture), "picture"),
        (Type::Asset(AssetKind::Font), "font"),
        (Type::Enum(EnumId(0)), "Mode"),
        (Type::Union(UnionId(0)), "Action"),
        (Type::Record(RecordId(0)), "Stats"),
        (Type::Kind(KindId(0)), "Foe"),
        (Type::Protocol(ProtocolId(0)), "Hurt"),
        (Type::Optional(Box::new(Type::Kind(KindId(0)))), "Foe?"),
        (
            Type::Array(Box::new(Type::Array(Box::new(Type::U8), 90)), 2),
            "u8[2][90]",
        ),
        (Type::Ring(Box::new(Type::U8), 4), "ring<u8, 4>"),
        (Type::Pool(KindId(0)), "pool Foe"),
        (Type::ProtocolPool(ProtocolId(0)), "pool Hurt"),
        (Type::Tile(AssetId(4)), "level.Tile"),
        (Type::Map(AssetId(4)), "level.Map"),
        (
            Type::Index(IndexOf::Global(GlobalId(1)), IndexWidth::U8),
            "grid.Index",
        ),
        (
            Type::Index(IndexOf::Table(TableId(0)), IndexWidth::U8),
            "kinds.Index",
        ),
        (
            Type::Index(IndexOf::Pool(PoolId(0)), IndexWidth::U8),
            "foes.Index",
        ),
        (Type::Row(TableId(0), IndexWidth::U16), "kinds.Row"),
        (Type::Frame(AssetId(0)), "frame of hero"),
        (Type::Anim(AssetId(0)), "animation of hero"),
    ]
}

#[test]
fn every_type_is_concrete() {
    for (t, _) in every_type() {
        assert!(concrete(&t), "{t:?}");
    }
}

#[test]
fn every_type_prints_as_written() {
    let p = program();
    let printer = Printer::new(&p);
    for (t, want) in every_type() {
        assert_eq!(printer.ty(&t), want, "{t:?}");
    }
}

#[test]
fn an_index_width_is_its_integer() {
    assert_eq!(IndexWidth::U8.scalar(), Scalar::U8);
    assert_eq!(IndexWidth::U16.scalar(), Scalar::U16);
}
