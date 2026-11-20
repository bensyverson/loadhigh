use ldh_fuzz::typed_ast::violations;
use ldh_ir::ast::{
    BinaryOp, Conversion, Expr, ExprKind, FileId, GlobalDecl, Hidden, Mutability, Operands, Origin,
    Program, Span, Type,
};
use ldh_tables::{BinOp, Scalar, Value};

pub(super) fn origin() -> Origin {
    Origin::hidden(FileId(0), Span { start: 0, end: 0 }, Hidden::Implied)
}

pub(super) fn scalar(s: Scalar) -> Type {
    Type::Scalar(s)
}

pub(super) fn konst(raw: i64, s: Scalar) -> Expr {
    Expr {
        ty: scalar(s),
        origin: origin(),
        kind: ExprKind::Const(Value::new(raw, s)),
    }
}

pub(super) fn global(ty: Type, value: Expr) -> Program {
    Program {
        globals: vec![GlobalDecl {
            name: "g".into(),
            origin: origin(),
            ty,
            mutability: Mutability::Var,
            value: Some(value),
            saved: false,
        }],
        ..Program::default()
    }
}

pub(super) fn rules(p: &Program) -> Vec<&'static str> {
    violations(p, &[""]).into_iter().map(|v| v.rule).collect()
}

fn add(lhs: Expr, rhs: Expr, s: Scalar) -> Expr {
    Expr {
        ty: scalar(s),
        origin: origin(),
        kind: ExprKind::Binary {
            op: BinaryOp::Arith(BinOp::Add),
            operands: Operands::Scalar(s),
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
        },
    }
}

#[test]
fn a_well_typed_tree_keeps_every_guarantee() {
    let value = add(konst(1, Scalar::U8), konst(2, Scalar::U8), Scalar::U8);
    assert_eq!(
        rules(&global(scalar(Scalar::U8), value)),
        Vec::<&str>::new()
    );
    let widened = Expr {
        ty: scalar(Scalar::U16),
        origin: origin(),
        kind: ExprKind::Convert {
            conversion: Conversion::Widen,
            value: Box::new(konst(5, Scalar::U8)),
        },
    };
    assert_eq!(
        rules(&global(scalar(Scalar::U16), widened)),
        Vec::<&str>::new()
    );
}

#[test]
fn a_value_stored_in_a_place_of_another_type_is_an_implicit_conversion() {
    let p = global(scalar(Scalar::U16), konst(5, Scalar::U8));
    assert_eq!(rules(&p), ["a value of another type than its place"]);
}

#[test]
fn an_operand_of_another_type_than_its_row_is_an_implicit_conversion() {
    let value = add(konst(1, Scalar::U8), konst(2, Scalar::U16), Scalar::U8);
    assert_eq!(
        rules(&global(scalar(Scalar::U8), value)),
        ["an operand of another type than its row"]
    );
}

#[test]
fn a_constant_of_another_scalar_than_its_node() {
    let mut c = konst(1, Scalar::U8);
    c.ty = scalar(Scalar::I8);
    assert_eq!(
        rules(&global(scalar(Scalar::I8), c)),
        ["a constant of another type than its node"]
    );
}

#[test]
fn a_widening_that_does_not_hold_every_value() {
    let narrowed = Expr {
        ty: scalar(Scalar::U8),
        origin: origin(),
        kind: ExprKind::Convert {
            conversion: Conversion::Widen,
            value: Box::new(konst(5, Scalar::I16)),
        },
    };
    assert_eq!(
        rules(&global(scalar(Scalar::U8), narrowed)),
        ["a widening into a type that does not hold the value"]
    );
}

#[test]
fn a_type_naming_no_declaration() {
    let p = global(Type::Enum(ldh_ir::ast::EnumId(3)), konst(0, Scalar::U8));
    assert!(
        rules(&p).contains(&"a type naming no declaration"),
        "{:?}",
        rules(&p)
    );
}

/// A literal stored wrapped: the node's text says 300, its value 44.
#[test]
fn a_literal_whose_value_is_not_its_text() {
    let mut c = konst(300, Scalar::U8);
    c.origin = Origin::cst(
        FileId(0),
        Span { start: 0, end: 3 },
        ldh_ir::ast::CstKind(0),
    );
    let p = global(scalar(Scalar::U8), c);
    let v: Vec<_> = violations(&p, &["300"])
        .into_iter()
        .map(|v| v.rule)
        .collect();
    assert_eq!(v, ["a literal whose value is not its text"]);
}

/// ldh-ir has no conversion node for a typed map handle where any map is
/// expected, an actor where a protocol is, or a pool where a protocol's
/// pool is: each is the same value, so none is an implicit conversion.
#[test]
fn a_handle_or_reference_of_a_narrower_type_needs_no_node() {
    use ldh_ir::ast::{AssetDecl, AssetId, AssetKind, Name};
    let map = Expr {
        ty: Type::Map(AssetId(0)),
        origin: origin(),
        kind: ExprKind::Name(Name::Asset(AssetId(0))),
    };
    let mut p = global(Type::Asset(AssetKind::Map), map);
    p.assets.push(AssetDecl {
        name: "level".into(),
        origin: origin(),
        kind: AssetKind::Tiles,
        path: None,
        members: Vec::new(),
        anims: Vec::new(),
        parts: Vec::new(),
        data: Default::default(),
    });
    assert_eq!(rules(&p), Vec::<&str>::new());
}

#[test]
fn a_checked_corpus_program_keeps_every_guarantee() {
    let path = super::corpus::root().join("fixtures/programs/r19-hit.ldh");
    let source = std::fs::read_to_string(path).expect("r19-hit");
    let files = vec![ldh_syntax::check("r19-hit.ldh", &source)];
    let checked = ldh_check::check(&files);
    let typed = checked.runnable().expect("a typed AST");
    assert_eq!(violations(typed, &[source.as_str()]), []);
}

fn error_expr() -> Expr {
    Expr {
        ty: Type::Error,
        origin: origin(),
        kind: ExprKind::Error,
    }
}

/// Part 12 Revision 65: only a refused tree may hold an Error node.
#[test]
fn an_error_node_in_an_accepted_tree_is_a_violation() {
    let mut p = global(scalar(Scalar::U8), error_expr());
    p.verdict = ldh_ir::ast::Verdict::Accepted;
    assert_eq!(rules(&p), ["an Error node in an accepted tree"]);
}

/// In a refused tree an Error is poison: neither it nor a value of
/// another type meeting it breaks a guarantee.
#[test]
fn an_error_in_a_refused_tree_is_poison() {
    let p = global(scalar(Scalar::U8), error_expr());
    assert_eq!(p.verdict, ldh_ir::ast::Verdict::Refused);
    assert_eq!(rules(&p), Vec::<&str>::new());
    let p = global(Type::Error, konst(1, Scalar::U8));
    assert_eq!(rules(&p), Vec::<&str>::new());
}

/// Every program's tree is walked, a refused one's too, and a refused
/// program's Error nodes are no failure.
#[test]
fn a_refused_programs_tree_keeps_every_guarantee() {
    let src = "var g: u8 = 0\nproc p(z: Nope) {\n  g = true\n  g = 2\n}\n";
    let j = ldh_fuzz::props::judge(src);
    assert!(j.parsed && !j.accepted && !j.typed, "{j:?}");
    assert_eq!(j.failures, []);
    let files = vec![ldh_syntax::check("t.ldh", src)];
    let checked = ldh_check::check(&files);
    let printed = ldh_ir::ast::Printer::new(&checked.typed).program();
    assert!(printed.contains("<error>"), "{printed}");
    assert_eq!(violations(&checked.typed, &[src]), []);
}

/// The platformer's maps, tileprops and animations (leaf JOXGM2) name
/// only what exists.
#[test]
fn the_platformers_asset_data_keeps_every_guarantee() {
    let path = super::corpus::root().join("fixtures/programs/plat.ldh");
    let source = std::fs::read_to_string(path).expect("plat");
    let files = vec![ldh_syntax::check("plat.ldh", &source)];
    let checked = ldh_check::check(&files);
    let typed = checked.runnable().expect("a typed AST");
    assert!(
        matches!(
            typed
                .assets
                .iter()
                .find(|a| a.name == "level")
                .map(|a| &a.data),
            Some(ldh_ir::ast::AssetData::Map(_))
        ),
        "the map's data"
    );
    assert_eq!(violations(typed, &[source.as_str()]), []);
}

/// A legend spawn of no kind, or with an argument naming no field of its
/// kind, or a cell past its tileset's kinds, names nothing.
#[test]
fn asset_data_naming_nothing_breaks_a_guarantee() {
    use ldh_ir::ast::{
        AssetData, AssetDecl, AssetId, AssetKind, FieldIx, KindId, LegendSpawn, MapCells, MapData,
        MapStorage, SpawnArg,
    };
    let asset = |name: &str, kind, members: &[&str], data| AssetDecl {
        name: name.into(),
        origin: origin(),
        kind,
        path: None,
        members: members.iter().map(|m| (*m).to_owned()).collect(),
        anims: Vec::new(),
        parts: Vec::new(),
        data,
    };
    let map = |rows: Vec<Vec<Option<u16>>>, spawns| {
        AssetData::Map(MapData {
            tileset: AssetId(0),
            cell: 8,
            storage: MapStorage {
                cells: MapCells::Ram,
                double: false,
            },
            rows,
            spawns,
            bank: None,
        })
    };
    let mut p = Program::default();
    p.assets
        .push(asset("ts", AssetKind::Tiles, &["a", "b"], AssetData::None));
    p.assets.push(asset(
        "ok",
        AssetKind::Map,
        &[],
        map(vec![vec![Some(1), None]], Vec::new()),
    ));
    assert_eq!(rules(&p), Vec::<&str>::new());
    p.assets.push(asset(
        "past",
        AssetKind::Map,
        &[],
        map(vec![vec![Some(2)]], Vec::new()),
    ));
    let spawn = LegendSpawn {
        row: 0,
        col: 0,
        kind: KindId(0),
        pool: None,
        args: Vec::new(),
    };
    p.assets.push(asset(
        "nokind",
        AssetKind::Map,
        &[],
        map(vec![vec![Some(0)]], vec![spawn.clone()]),
    ));
    assert_eq!(rules(&p), ["asset data naming no member, kind or pool"; 2]);
    // A kind with no fields, and an argument naming its field 0.
    p.kinds.push(ldh_ir::ast::KindDecl {
        name: "K".into(),
        origin: origin(),
        size: ldh_ir::ast::Size {
            width: 8,
            height: 8,
        },
        hitbox: None,
        sprite: None,
        fields: Vec::new(),
        conforms: Vec::new(),
        handlers: Vec::new(),
        script: ldh_ir::ast::Body::default(),
    });
    p.assets.truncate(2);
    let arg = SpawnArg {
        field: FieldIx(0),
        value: konst(0, Scalar::U8),
    };
    p.assets.push(asset(
        "nofield",
        AssetKind::Map,
        &[],
        map(
            vec![vec![Some(0)]],
            vec![LegendSpawn {
                args: vec![arg],
                ..spawn
            }],
        ),
    ));
    assert_eq!(rules(&p), ["asset data naming no member, kind or pool"]);
}
