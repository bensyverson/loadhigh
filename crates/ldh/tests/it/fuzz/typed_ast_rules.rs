//! A planted tree for each typed-AST rule typed_ast.rs's tests do not
//! plant, so each is shown able to fail (review rv67c F6), and the exact
//! answers `fits` and a cast's conversion give.

use ldh_ir::ast::{
    Arg, AssetId, AssetKind, Body, Call, CallableDecl, CallableId, CallableKind, Callee, Cast,
    Check, Conformance, Conversion, Expr, ExprKind, FieldDecl, FieldIx, GlobalDecl, GlobalId,
    KindDecl, KindId, Music, Mutability, Name, Param, Pass, Program, ProtocolDecl, ProtocolId,
    RecordDecl, RecordId, Size, Stmt, StmtKind, Type, UnaryOp,
};
use ldh_tables::Scalar;

use super::typed_ast::{global, konst, origin, rules, scalar};

fn expr(ty: Type, kind: ExprKind) -> Expr {
    Expr {
        ty,
        origin: origin(),
        kind,
    }
}

fn decl(name: &str, ty: Type, value: Option<Expr>) -> GlobalDecl {
    GlobalDecl {
        name: name.into(),
        origin: origin(),
        ty,
        mutability: Mutability::Var,
        value,
        saved: false,
    }
}

const U8: Type = Type::Scalar(Scalar::U8);

#[test]
fn an_operator_node_of_another_type_than_its_row_gives() {
    let neg = expr(
        scalar(Scalar::I8),
        ExprKind::Unary {
            op: UnaryOp::Neg,
            operand: Box::new(konst(1, Scalar::U8)),
        },
    );
    assert_eq!(
        rules(&global(scalar(Scalar::I8), neg)),
        ["an operator node of another type than its row gives"]
    );
}

fn convert(conversion: Conversion, value: Expr, to: Type) -> Expr {
    expr(
        to,
        ExprKind::Convert {
            conversion,
            value: Box::new(value),
        },
    )
}

const CONVERT: &str = "a conversion between types it does not convert";

#[test]
fn a_conversion_between_types_it_does_not_convert() {
    let c = convert(Conversion::Vel2ToV2, konst(1, Scalar::U8), Type::V2);
    assert_eq!(rules(&global(Type::V2, c)), [CONVERT]);
}

fn cast(cast: Cast, value: Expr, to: Type) -> Expr {
    let check = Check::Checked;
    convert(Conversion::Cast { cast, check }, value, to)
}

/// 04 §6's casts, each between the types it names: a number into a
/// number, `bool` into an integer or fixed point, a tag into an integer, an integer (or
/// another tag) into an index, a row or an enum.
#[test]
fn a_cast_converts_only_between_the_types_its_kind_names() {
    let ok = |c: Expr| assert_eq!(rules(&global(c.ty.clone(), c)), Vec::<&str>::new());
    ok(cast(Cast::Number, konst(1, Scalar::U8), scalar(Scalar::Fx)));
    ok(cast(Cast::BoolInt, konst(1, Scalar::Bool), U8));
    ok(cast(
        Cast::BoolFixed,
        konst(1, Scalar::Bool),
        scalar(Scalar::Px),
    ));
    let bad = |c: Expr| assert_eq!(rules(&global(c.ty.clone(), c)), [CONVERT]);
    bad(cast(Cast::Number, konst(1, Scalar::Bool), U8));
    bad(cast(Cast::Number, konst(1, Scalar::U8), Type::V2));
    bad(cast(Cast::BoolInt, konst(1, Scalar::U8), U8));
    bad(cast(
        Cast::BoolInt,
        konst(1, Scalar::Bool),
        scalar(Scalar::Fx),
    ));
    bad(cast(Cast::BoolFixed, konst(1, Scalar::Bool), U8));
    bad(cast(
        Cast::BoolFixed,
        konst(1, Scalar::U8),
        scalar(Scalar::Fx),
    ));
    bad(cast(Cast::TagInt, konst(1, Scalar::U8), U8));
    bad(cast(Cast::IntIndex, konst(1, Scalar::U8), U8));
    bad(cast(Cast::IntRow, konst(1, Scalar::U8), U8));
    bad(cast(Cast::IntEnum, konst(1, Scalar::Fx), Type::Dir));
}

#[test]
fn a_condition_that_is_no_bool() {
    let e = expr(
        U8,
        ExprKind::If {
            cond: Box::new(konst(1, Scalar::U8)),
            then: Box::new(konst(1, Scalar::U8)),
            otherwise: Box::new(konst(2, Scalar::U8)),
        },
    );
    assert_eq!(rules(&global(U8, e)), ["a condition that is no bool"]);
}

#[test]
fn an_if_of_another_type_than_its_sides() {
    let e = expr(
        U8,
        ExprKind::If {
            cond: Box::new(konst(1, Scalar::Bool)),
            then: Box::new(konst(1, Scalar::U8)),
            otherwise: Box::new(konst(2, Scalar::I8)),
        },
    );
    assert_eq!(
        rules(&global(U8, e)),
        ["an if or ?? of another type than its sides"]
    );
}

/// A program of two globals, the first `first`, the second of type `ty`
/// set to `value`.
fn two(first: GlobalDecl, ty: Type, value: Expr) -> Program {
    Program {
        globals: vec![first, decl("b", ty, Some(value))],
        ..Program::default()
    }
}

fn read_a(ty: Type) -> Expr {
    expr(ty, ExprKind::Name(Name::Global(GlobalId(0))))
}

#[test]
fn a_count_or_index_that_is_no_integer() {
    let array = Type::Array(Box::new(U8), 3);
    let e = expr(
        U8,
        ExprKind::Index {
            base: Box::new(read_a(array.clone())),
            index: Box::new(konst(1, Scalar::Bool)),
        },
    );
    let p = two(decl("a", array, None), U8, e);
    assert_eq!(rules(&p), ["a count or index that is no integer"]);
}

#[test]
fn a_name_of_another_type_than_its_declaration() {
    let u16 = scalar(Scalar::U16);
    let p = two(decl("a", U8, None), u16.clone(), read_a(u16));
    assert_eq!(rules(&p), ["a name of another type than its declaration"]);
}

#[test]
fn a_field_read_of_another_type_than_declared() {
    let record = expr(
        Type::Record(RecordId(0)),
        ExprKind::Record {
            record: RecordId(0),
            fields: vec![konst(1, Scalar::U8)],
        },
    );
    let u16 = scalar(Scalar::U16);
    let read = expr(
        u16.clone(),
        ExprKind::Field {
            base: Box::new(record),
            field: FieldIx(0),
        },
    );
    let mut p = global(u16, read);
    p.records.push(RecordDecl {
        name: "R".into(),
        origin: origin(),
        fields: vec![FieldDecl {
            name: "f".into(),
            origin: origin(),
            ty: U8,
            default: None,
        }],
    });
    assert_eq!(rules(&p), ["a field read of another type than declared"]);
}

#[test]
fn an_argument_of_another_type_than_its_parameter() {
    let call = expr(
        U8,
        ExprKind::Call(Call {
            callee: Callee::Fn(CallableId(0)),
            args: vec![Arg::Value(konst(1, Scalar::I8))],
        }),
    );
    let mut p = global(U8, call);
    p.callables.push(CallableDecl {
        name: "f".into(),
        origin: origin(),
        kind: CallableKind::Fn,
        params: vec![Param {
            name: "n".into(),
            origin: origin(),
            ty: U8,
            pass: Pass::Value,
            default: None,
        }],
        returns: U8,
        body: Body::default(),
    });
    assert_eq!(
        rules(&p),
        ["an argument of another type than its parameter"]
    );
}

#[test]
fn a_vector_built_of_another_type_than_its_node() {
    let v = expr(
        Type::V2,
        ExprKind::Vector {
            x: Box::new(konst(1, Scalar::U8)),
            y: Box::new(konst(1, Scalar::Px)),
        },
    );
    assert_eq!(
        rules(&global(Type::V2, v)),
        ["an array or vector built of another type than its node"]
    );
}

/// A program whose protocol 0 is `protocol`, whose kind 0 conforms to
/// `conforms`, and whose second global, of the protocol's type, is set to
/// the first, a reference to the kind.
fn kind_as_protocol(protocol: &str, conforms: &[u32]) -> Program {
    as_protocol(
        protocol,
        conforms,
        Type::Kind(KindId(0)),
        Type::Protocol(ProtocolId(0)),
    )
}

/// As [`kind_as_protocol`], the first global of type `from` and the
/// second of type `to`.
fn as_protocol(protocol: &str, conforms: &[u32], from: Type, to: Type) -> Program {
    let mut p = two(decl("a", from.clone(), None), to, read_a(from));
    p.protocols.push(ProtocolDecl {
        name: protocol.into(),
        origin: origin(),
        fields: Vec::new(),
    });
    p.kinds.push(KindDecl {
        name: "K".into(),
        origin: origin(),
        size: Size {
            width: 8,
            height: 8,
        },
        hitbox: None,
        sprite: None,
        fields: Vec::new(),
        conforms: conforms
            .iter()
            .map(|i| Conformance {
                protocol: ProtocolId(*i),
                fields: Vec::new(),
            })
            .collect(),
        handlers: Vec::new(),
        script: Body::default(),
    });
    p
}

/// An actor is the same value as a protocol it conforms to, and every
/// kind conforms to the root `Actor`; a kind that does not conform needs
/// a conversion no node has.
#[test]
fn an_actor_fits_only_a_protocol_it_conforms_to() {
    let none = Vec::<&str>::new();
    assert_eq!(rules(&kind_as_protocol("Rival", &[0])), none);
    assert_eq!(rules(&kind_as_protocol("Actor", &[])), none);
    assert_eq!(
        rules(&kind_as_protocol("Rival", &[])),
        ["a value of another type than its place"]
    );
}

/// A pool as a protocol's pool likewise.
#[test]
fn a_pool_fits_only_the_pool_of_a_protocol_its_kind_conforms_to() {
    let (from, to) = (Type::Pool(KindId(0)), Type::ProtocolPool(ProtocolId(0)));
    let none = Vec::<&str>::new();
    assert_eq!(
        rules(&as_protocol("Rival", &[0], from.clone(), to.clone())),
        none
    );
    assert_eq!(
        rules(&as_protocol("Actor", &[], from.clone(), to.clone())),
        none
    );
    assert_eq!(
        rules(&as_protocol("Rival", &[], from, to)),
        ["a value of another type than its place"]
    );
}

/// A program whose protocols are `Rival` (0) and `second` (1), and whose
/// second global, of type `to`, is set to the first, of type `from`.
fn protocol_as_protocol(second: &str, from: Type, to: Type) -> Program {
    let mut p = as_protocol("Rival", &[0], from, to);
    p.protocols.push(ProtocolDecl {
        name: second.into(),
        origin: origin(),
        fields: Vec::new(),
    });
    p
}

/// A reference of any protocol is one of the root `Actor` (std/shmup.ldh's
/// `offscreen(b)`, a Projectile passed as an Actor, which the seeds'
/// baseline held, so no run reported it); of no other protocol, and the
/// root's is none of Rival's.
#[test]
fn a_protocols_reference_fits_the_root_actor() {
    let (p0, p1) = (Type::Protocol(ProtocolId(0)), Type::Protocol(ProtocolId(1)));
    let none = Vec::<&str>::new();
    let place = ["a value of another type than its place"];
    let to_root = protocol_as_protocol("Actor", p0.clone(), p1.clone());
    assert_eq!(rules(&to_root), none);
    let to_other = protocol_as_protocol("Other", p0.clone(), p1.clone());
    assert_eq!(rules(&to_other), place);
    assert_eq!(rules(&protocol_as_protocol("Actor", p1, p0)), place);
    let q0 = Type::ProtocolPool(ProtocolId(0));
    let q1 = Type::ProtocolPool(ProtocolId(1));
    let to_root = protocol_as_protocol("Actor", q0.clone(), q1.clone());
    assert_eq!(rules(&to_root), none);
    assert_eq!(rules(&protocol_as_protocol("Other", q0, q1)), place);
}

/// `from` made optional where an optional of `to` is expected: one `Some`
/// node, since a reference is the same value whatever reference type it is
/// seen as (fit_typed.rs ▸ typed_place). The pre-release campaign's seed 3
/// found the elaborator's `best = a` in a mutated std/shmup.ldh, a
/// Projectile stored in an `Actor?`, which is legal (03 ▸ Protocols).
fn some_as(second: &str, from: Type, to: Type) -> Program {
    let opt = Type::Optional(Box::new(to));
    let mut p = protocol_as_protocol(second, from.clone(), opt.clone());
    p.globals[1].value = Some(convert(Conversion::Some, read_a(from), opt));
    p
}

/// A proc whose body is `stmt` alone.
fn proc_of(stmt: StmtKind) -> Program {
    let mut p = Program::default();
    p.callables.push(CallableDecl {
        name: "p".into(),
        origin: origin(),
        kind: CallableKind::Proc,
        params: Vec::new(),
        returns: Type::Unit,
        body: Body {
            locals: Vec::new(),
            block: vec![Stmt {
                origin: origin(),
                kind: stmt,
            }],
        },
    });
    p
}

/// `play` and `music` take a handle of their asset's kind (09 ▸ Handles
/// are run-time values), so any other value meets a place it does not fit.
#[test]
fn a_played_handle_is_of_its_assets_kind() {
    let sfx = Type::Asset(AssetKind::Sfx);
    let song = Type::Asset(AssetKind::Song);
    let none = Vec::<&str>::new();
    let place = ["a value of another type than its place"];
    let read = |t: &Type| expr(t.clone(), ExprKind::Name(Name::Asset(AssetId(0))));
    assert_eq!(rules(&proc_of(StmtKind::Play(read(&sfx)))), none);
    assert_eq!(rules(&proc_of(StmtKind::Play(read(&song)))), place);
    let music = |e| StmtKind::Music(Music::Play(e));
    assert_eq!(rules(&proc_of(music(read(&song)))), none);
    assert_eq!(rules(&proc_of(music(konst(1, Scalar::U8)))), place);
}

#[test]
fn a_some_widens_a_reference_as_a_plain_one_fits() {
    let (k0, p0, p1) = (
        Type::Kind(KindId(0)),
        Type::Protocol(ProtocolId(0)),
        Type::Protocol(ProtocolId(1)),
    );
    let none = Vec::<&str>::new();
    assert_eq!(rules(&some_as("Actor", p0.clone(), p1.clone())), none);
    assert_eq!(rules(&some_as("Other", k0.clone(), p0.clone())), none);
    assert_eq!(rules(&some_as("Actor", k0, p1.clone())), none);
    assert_eq!(rules(&some_as("Other", p0.clone(), p1.clone())), [CONVERT]);
    assert_eq!(rules(&some_as("Actor", p1, p0)), [CONVERT]);
}
