//! A small typed program the printer tests name things against, and
//! builders for nodes. Every node shares one origin: the printer tests
//! check shape and names; ast_origin checks origins.

use ldh_ir::ast::*;
use ldh_tables::{Scalar, Value};

pub fn at() -> Origin {
    Origin {
        file: FileId(0),
        span: Span { start: 0, end: 0 },
        link: Link::Cst(CstKind(0)),
        sugar: None,
    }
}

/// `e` printed in [`scope`] over [`program`] and [`locals`].
pub fn show(e: &Expr) -> String {
    let p = program();
    let ls = locals();
    Printer::new(&p).in_scope(scope(&ls)).expr(e)
}

pub fn show_place(pl: &Place) -> String {
    let p = program();
    let ls = locals();
    Printer::new(&p).in_scope(scope(&ls)).place(pl)
}

pub fn opt_foe() -> Type {
    Type::Optional(Box::new(Type::Kind(KindId(0))))
}

pub fn bin(op: BinaryOp, operands: Operands, ty: Type, l: Expr, r: Expr) -> Expr {
    ex(
        ty,
        ExprKind::Binary {
            op,
            operands,
            lhs: bx(l),
            rhs: bx(r),
        },
    )
}

pub fn ex(ty: Type, kind: ExprKind) -> Expr {
    Expr {
        ty,
        origin: at(),
        kind,
    }
}

pub fn konst(raw: i64, s: Scalar) -> Expr {
    ex(Type::Scalar(s), ExprKind::Const(Value::new(raw, s)))
}

pub fn u8c(raw: i64) -> Expr {
    konst(raw, Scalar::U8)
}

pub fn text(s: &str) -> Expr {
    ex(Type::Text, ExprKind::Text(Glyphs::plain(s)))
}

pub fn name(ty: Type, n: Name) -> Expr {
    ex(ty, ExprKind::Name(n))
}

pub fn local(slot: u32, ty: Type) -> Expr {
    name(ty, Name::Local(LocalSlot(slot)))
}

/// `x: u8`, slot 0.
pub fn x() -> Expr {
    local(0, Type::U8)
}

/// `c: bool`, slot 5.
pub fn c() -> Expr {
    local(5, Type::BOOL)
}

/// `i: u8`, slot 6.
pub fn i() -> Expr {
    local(6, Type::U8)
}

/// `f: Foe`, slot 3.
pub fn f() -> Expr {
    local(3, Type::Kind(KindId(0)))
}

pub fn bx(e: Expr) -> Box<Expr> {
    Box::new(e)
}

pub fn place(ty: Type, base: PlaceBase) -> Place {
    Place::base(ty, at(), base)
}

pub fn st(kind: StmtKind) -> Stmt {
    Stmt { origin: at(), kind }
}

pub fn binder(slot: u32) -> Binder {
    Binder {
        slot: LocalSlot(slot),
        origin: at(),
    }
}

pub fn pat(ty: Type, kind: PatternKind) -> Pattern {
    Pattern {
        ty,
        origin: at(),
        kind,
    }
}

fn loc(name: Option<&str>, ty: Type, mutability: Mutability) -> Local {
    Local {
        name: name.map(str::to_owned),
        ty,
        mutability,
    }
}

/// Slots: 0 `x: u8`, 1 `var n: u16`, 2 hidden `u8`, 3 `f: Foe`, 4 `var v:
/// v2`, 5 `c: bool`, 6 `i: u8`, 7 `a: Action`.
pub fn locals() -> Vec<Local> {
    vec![
        loc(Some("x"), Type::U8, Mutability::Let),
        loc(Some("n"), Type::U16, Mutability::Var),
        loc(None, Type::U8, Mutability::Let),
        loc(Some("f"), Type::Kind(KindId(0)), Mutability::Let),
        loc(Some("v"), Type::V2, Mutability::Var),
        loc(Some("c"), Type::BOOL, Mutability::Let),
        loc(Some("i"), Type::U8, Mutability::Let),
        loc(Some("a"), Type::Union(UnionId(0)), Mutability::Let),
    ]
}

/// The scope of `fn add` inside actor `Foe`, with [`locals`].
pub fn scope(locals: &[Local]) -> Scope<'_> {
    Scope {
        owner: Some(Owner::Kind(KindId(0))),
        callable: Some(CallableId(0)),
        locals,
    }
}

pub fn field(name: &str, ty: Type, default: Option<Expr>) -> FieldDecl {
    FieldDecl {
        name: name.to_owned(),
        origin: at(),
        ty,
        default,
    }
}

fn root(r: RootField, ty: Type) -> KindField {
    KindField {
        decl: field(r.name(), ty, None),
        root: Some(r),
    }
}

fn param(name: &str, ty: Type, pass: Pass, default: Option<Expr>) -> Param {
    Param {
        name: name.to_owned(),
        origin: at(),
        ty,
        pass,
        default,
    }
}

fn asset(
    name: &str,
    kind: AssetKind,
    path: Option<&str>,
    members: &[&str],
    anims: &[&str],
) -> AssetDecl {
    AssetDecl {
        name: name.to_owned(),
        origin: at(),
        kind,
        path: path.map(str::to_owned),
        members: members.iter().map(|s| (*s).to_owned()).collect(),
        anims: anims.iter().map(|s| (*s).to_owned()).collect(),
        parts: Vec::new(),
        data: Default::default(),
    }
}

fn callable(
    name: &str,
    kind: CallableKind,
    params: Vec<Param>,
    returns: Type,
    block: Block,
) -> CallableDecl {
    CallableDecl {
        name: name.to_owned(),
        origin: at(),
        kind,
        params,
        returns,
        body: Body {
            locals: Vec::new(),
            block,
        },
    }
}

pub fn program() -> Program {
    let a = name(Type::U8, Name::Param(ParamIx(0)));
    let b = name(Type::U8, Name::Param(ParamIx(1)));
    let sum = ex(
        Type::U8,
        ExprKind::Binary {
            op: BinaryOp::Arith(ldh_tables::BinOp::Add),
            operands: Operands::Scalar(Scalar::U8),
            lhs: bx(a),
            rhs: bx(b),
        },
    );
    Program {
        game: None,
        enums: vec![EnumDecl {
            name: "Mode".into(),
            origin: at(),
            members: vec!["run".into(), "jump".into()],
        }],
        unions: vec![UnionDecl {
            name: "Action".into(),
            origin: at(),
            variants: vec![
                VariantDecl {
                    name: "Fight".into(),
                    origin: at(),
                    fields: vec![field("target", Type::U8, None)],
                },
                VariantDecl {
                    name: "Fire".into(),
                    origin: at(),
                    fields: Vec::new(),
                },
            ],
        }],
        records: vec![RecordDecl {
            name: "Stats".into(),
            origin: at(),
            fields: vec![
                field("hp", Type::U8, Some(u8c(1))),
                field("atk", Type::U8, None),
            ],
        }],
        protocols: vec![ProtocolDecl {
            name: "Hurt".into(),
            origin: at(),
            fields: vec![field("hp", Type::U8, None), field("pos", Type::V2, None)],
        }],
        kinds: vec![KindDecl {
            name: "Foe".into(),
            origin: at(),
            size: Size {
                width: 16,
                height: 16,
            },
            hitbox: Some(Hitbox {
                size: Size {
                    width: 8,
                    height: 8,
                },
                at: Some((4, 4)),
            }),
            sprite: Some(AssetId(0)),
            fields: vec![
                KindField {
                    decl: field("hp", Type::U8, Some(u8c(3))),
                    root: None,
                },
                root(RootField::Pos, Type::V2),
                root(RootField::Frame, Type::Frame(AssetId(0))),
                root(RootField::Flip, Type::BOOL),
                root(RootField::Pal, Type::Asset(AssetKind::Palette)),
                root(RootField::Visible, Type::BOOL),
                root(
                    RootField::Anim,
                    Type::Optional(Box::new(Type::Anim(AssetId(0)))),
                ),
            ],
            conforms: vec![Conformance {
                protocol: ProtocolId(0),
                fields: vec![FieldIx(0), FieldIx(1)],
            }],
            handlers: Vec::new(),
            script: Body::default(),
        }],
        scenes: vec![SceneDecl {
            name: "Level".into(),
            origin: at(),
            allow_tear: false,
            settings: Vec::new(),
            fields: vec![field("lives", Type::U8, Some(u8c(3)))],
            handlers: Vec::new(),
            script: Body::default(),
        }],
        globals: vec![
            GlobalDecl {
                name: "score".into(),
                origin: at(),
                ty: Type::U16,
                mutability: Mutability::Var,
                value: Some(konst(0, Scalar::U16)),
                saved: false,
            },
            GlobalDecl {
                name: "grid".into(),
                origin: at(),
                ty: Type::Array(Box::new(Type::Record(RecordId(0))), 4),
                mutability: Mutability::Var,
                value: None,
                saved: false,
            },
        ],
        rngs: Vec::new(),
        tables: vec![TableDecl {
            name: "kinds".into(),
            origin: at(),
            record: RecordId(0),
            columns: vec![FieldIx(0), FieldIx(1)],
            rows: vec![TableRow {
                name: Some("SLIME".into()),
                origin: at(),
                cells: vec![u8c(12), u8c(5)],
            }],
        }],
        assets: vec![
            asset(
                "hero",
                AssetKind::Sprite,
                Some("hero.png"),
                &["idle", "run1", "run2"],
                &["run", "jump"],
            ),
            asset("boom", AssetKind::Sfx, None, &[], &[]),
            asset("theme", AssetKind::Song, None, &[], &[]),
            asset("big", AssetKind::Font, None, &[], &[]),
            asset("level", AssetKind::Map, None, &[], &[]),
            asset("arrow", AssetKind::Sprite, None, &[], &[]),
        ],
        callables: vec![
            callable(
                "add",
                CallableKind::Fn,
                vec![
                    param("a", Type::U8, Pass::Value, None),
                    param("b", Type::U8, Pass::Value, Some(u8c(1))),
                ],
                Type::U8,
                vec![st(StmtKind::Return(Some(sum)))],
            ),
            callable(
                "hurt",
                CallableKind::Proc,
                vec![param("hp", Type::U8, Pass::Inout, None)],
                Type::Unit,
                Vec::new(),
            ),
            callable(
                "walk",
                CallableKind::Task,
                vec![param("n", Type::U8, Pass::Value, None)],
                Type::Unit,
                Vec::new(),
            ),
        ],
        pools: vec![PoolDecl {
            name: "foes".into(),
            origin: at(),
            kind: KindId(0),
            capacity: 8,
            recycle: false,
        }],
        events: vec![EventDecl {
            name: "Hit".into(),
            origin: at(),
            payload: vec![Type::U8],
        }],
        rasters: vec![RasterDecl {
            name: "road".into(),
            origin: at(),
            target: RasterTarget::ScrollX,
            bands: vec![Band {
                origin: at(),
                from: 0,
                to: 10,
                value: u8c(1),
            }],
        }],
        tests: Vec::new(),
        tile_props: vec!["solid".into(), "hazard".into()],
        start: None,
        verdict: Verdict::Accepted,
    }
}
