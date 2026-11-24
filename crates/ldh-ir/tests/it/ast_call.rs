//! Calls, constructions, spawns, waits and places, constructed and printed
//! in the scope of `fn add` inside actor `Foe` (ast_fixture).

use ldh_ir::ast::*;
use ldh_tables::{BinOp, Scalar};

use crate::ast_fixture::*;

fn call(callee: Callee, args: Vec<Arg>, ty: Type) -> Expr {
    ex(ty, ExprKind::Call(Call { callee, args }))
}

#[test]
fn calls_tell_their_callee_apart_and_reference_defaults() {
    let default = ex(
        Type::U8,
        ExprKind::Default(DefaultOf::Param(CallableId(0), ParamIx(1))),
    );
    let add = call(
        Callee::Fn(CallableId(0)),
        vec![Arg::Value(x()), Arg::Value(default)],
        Type::U8,
    );
    assert_eq!(show(&add), "fn add(x, default(add.b))");
    let hp = place(Type::U8, PlaceBase::Name(Name::OwnerField(FieldIx(0))));
    let hurt = call(
        Callee::Proc(CallableId(1)),
        vec![Arg::Inout(hp)],
        Type::Unit,
    );
    assert_eq!(show(&hurt), "proc hurt(&@hp)");
    let walk = call(
        Callee::Task(CallableId(2)),
        vec![Arg::Value(u8c(3))],
        Type::Unit,
    );
    assert_eq!(show(&walk), "task walk(3u8)");
}

#[test]
fn a_named_streams_rand_prints_its_stream() {
    // 04 ▸ 6, `rand` streams: `bag.rand(a, b)` draws from `bag`.
    let mut p = program();
    p.rngs = vec![RngDecl {
        name: "bag".into(),
        origin: at(),
        seed: Some(7),
    }];
    let ls = locals();
    let show_in = |e: &Expr| Printer::new(&p).in_scope(scope(&ls)).expr(e);
    let args = || vec![Arg::Value(u8c(1)), Arg::Value(u8c(6))];
    let named = call(
        Callee::Builtin(Builtin::Rand(Some(RngId(0)))),
        args(),
        Type::U8,
    );
    assert_eq!(show_in(&named), "bag.rand(1u8, 6u8)");
    let default = call(Callee::Builtin(Builtin::Rand(None)), args(), Type::U8);
    assert_eq!(show_in(&default), "rand(1u8, 6u8)");
}

#[test]
fn every_builtin_callable_has_its_name() {
    let names = [
        (Builtin::Abs, "abs"),
        (Builtin::Sign, "sign"),
        (Builtin::Min, "min"),
        (Builtin::Max, "max"),
        (Builtin::Floor, "floor"),
        (Builtin::Ceil, "ceil"),
        (Builtin::Round, "round"),
        (Builtin::Sin, "sin"),
        (Builtin::Cos, "cos"),
        (Builtin::Aim, "aim"),
        (Builtin::Rand(None), "rand"),
        (Builtin::Len, "len"),
        (Builtin::Any, "any"),
        (Builtin::All, "all"),
        (Builtin::Count, "count"),
        (Builtin::First, "first"),
        (Builtin::Center, "center"),
        (Builtin::Shown, "shown"),
        (Builtin::Played, "played"),
        (Builtin::TileAt, "tile_at"),
        (Builtin::PropsAt, "props_at"),
        (Builtin::Settile, "settile"),
        (Builtin::ClearEdits, "clear_edits"),
        (Builtin::Repaint, "repaint"),
        (Builtin::Blit, "blit"),
        (Builtin::Save, "save"),
        (Builtin::Restore, "restore"),
        (Builtin::HasSave, "has_save"),
        (Builtin::Rotated, "rotated"),
        (Builtin::AngleOf, "angle_of"),
        (Builtin::ScrollXAt, "scroll_x_at"),
        (Builtin::ScrollYAt, "scroll_y_at"),
        (Builtin::ShowAt, "show_at"),
    ];
    for (b, want) in names {
        let e = call(Callee::Builtin(b), vec![Arg::Value(x())], Type::U8);
        assert_eq!(show(&e), format!("{want}(x)"));
    }
}

#[test]
fn clear_carries_its_layer() {
    // `clear(fixed)`, `clear(bg)`: the layer is the built-in's operand,
    // with no argument and no value (01's `clear(fixed)`; 08's remedy of
    // W-SCENE-INHERITS-SCREEN, `clear(bg)`).
    for (layer, want) in [(Layer::Fixed, "clear(fixed)"), (Layer::Bg, "clear(bg)")] {
        let e = call(Callee::Builtin(Builtin::Clear(layer)), vec![], Type::Unit);
        assert_eq!(show(&e), want);
    }
}

#[test]
fn constructions() {
    let default_atk = ex(
        Type::U8,
        ExprKind::Default(DefaultOf::Field(RecordId(0), FieldIx(1))),
    );
    let record = ex(
        Type::Record(RecordId(0)),
        ExprKind::Record {
            record: RecordId(0),
            fields: vec![u8c(1), default_atk],
        },
    );
    assert_eq!(show(&record), "Stats { hp: 1u8, atk: default(Stats.atk) }");
    let action = |v, payload| {
        ex(
            Type::Union(UnionId(0)),
            ExprKind::Variant {
                variant: VariantIx(v),
                payload,
            },
        )
    };
    assert_eq!(show(&action(0, vec![u8c(3)])), "Action.Fight(target: 3u8)");
    assert_eq!(show(&action(1, Vec::new())), "Action.Fire");
    let target = ex(
        Type::U8,
        ExprKind::Default(DefaultOf::Payload(UnionId(0), VariantIx(0), FieldIx(0))),
    );
    assert_eq!(
        show(&action(0, vec![target])),
        "Action.Fight(target: default(Action.Fight.target))"
    );
    let choice = |v, payload| {
        ex(
            Type::Choice,
            ExprKind::Variant {
                variant: VariantIx(v),
                payload,
            },
        )
    };
    assert_eq!(show(&choice(0, vec![u8c(1)])), "Choice.Pick(index: 1u8)");
    assert_eq!(show(&choice(1, Vec::new())), "Choice.Back");
    let vector = |ty| {
        ex(
            ty,
            ExprKind::Vector {
                x: bx(konst(384, Scalar::Fx)),
                y: bx(x()),
            },
        )
    };
    assert_eq!(show(&vector(Type::V2)), "v2(1.5fx, x)");
    assert_eq!(show(&vector(Type::Vel2)), "vel2(1.5fx, x)");
    let u8s = Type::Array(Box::new(Type::U8), 2);
    assert_eq!(
        show(&ex(u8s, ExprKind::Array(vec![u8c(1), u8c(2)]))),
        "[1u8, 2u8]"
    );
    let doubled = bin(
        BinaryOp::Arith(BinOp::Mul),
        Operands::Scalar(Scalar::U8),
        Type::U8,
        i(),
        u8c(2),
    );
    let rule = ex(
        Type::Array(Box::new(Type::U8), 4),
        ExprKind::ArrayRule {
            binder: LocalSlot(6),
            from: bx(u8c(0)),
            to: bx(u8c(4)),
            element: bx(doubled),
        },
    );
    assert_eq!(show(&rule), "[for i in 0u8..4u8: (i * 2u8 : u8)]");
}

#[test]
fn is_spawn_and_await() {
    let is = ex(
        Type::BOOL,
        ExprKind::Is {
            value: bx(local(7, Type::Union(UnionId(0)))),
            variant: VariantIx(1),
        },
    );
    assert_eq!(show(&is), "(a is .Fire)");
    let spawn = |kind, into, args| {
        ex(
            Type::Kind(KindId(0)),
            ExprKind::Spawn(Spawn { kind, into, args }),
        )
    };
    let foe = Spawned::Kind(KindId(0));
    let hp = || {
        vec![SpawnArg {
            field: FieldIx(0),
            value: u8c(5),
        }]
    };
    assert_eq!(
        show(&spawn(foe, SpawnTarget::Pool(PoolId(0)), hp())),
        "spawn Foe(hp: 5u8) in foes"
    );
    assert_eq!(
        show(&spawn(foe, SpawnTarget::Single, Vec::new())),
        "spawn Foe"
    );
    // Into a pool parameter (03 ▸ Pool parameters), named as the enclosing
    // callable's parameter; a protocol's field named by the protocol.
    assert_eq!(
        show(&spawn(foe, SpawnTarget::Param(ParamIx(0)), Vec::new())),
        "spawn Foe in a"
    );
    assert_eq!(
        show(&spawn(
            Spawned::Protocol(ProtocolId(0)),
            SpawnTarget::Param(ParamIx(1)),
            hp()
        )),
        "spawn Hurt(hp: 5u8) in b"
    );
}

fn wait(w: Wait) -> Expr {
    ex(Type::Unit, ExprKind::Await(Box::new(w)))
}

#[test]
fn every_wait_under_await() {
    let walk = Call {
        callee: Callee::Task(CallableId(2)),
        args: vec![Arg::Value(u8c(1))],
    };
    assert_eq!(show(&wait(Wait::Task(walk))), "await task walk(1u8)");
    let say = |speed| Wait::Say {
        text: text("hi"),
        speed,
    };
    assert_eq!(show(&wait(say(None))), "await say \"hi\"");
    assert_eq!(
        show(&wait(say(Some(Speed::Max)))),
        "await say \"hi\" speed max"
    );
    assert_eq!(
        show(&wait(say(Some(Speed::Frames(u8c(2)))))),
        "await say \"hi\" speed 2u8"
    );
    let fade = |direction| Wait::Fade {
        direction,
        frames: u8c(8),
    };
    assert_eq!(show(&wait(fade(FadeDirection::In))), "await fade in 8u8");
    assert_eq!(show(&wait(fade(FadeDirection::Out))), "await fade out 8u8");
    let menu = Wait::Menu(Menu {
        source: MenuSource::Items(vec![text("a"), text("b")]),
        options: vec![
            MenuOption::At {
                x: u8c(1),
                y: u8c(2),
            },
            MenuOption::Wrap,
            MenuOption::Axis(Axis::Horizontal),
            MenuOption::Axis(Axis::Vertical),
            MenuOption::Disabled(vec![c()]),
            MenuOption::Cursor(AssetId(5)),
            MenuOption::Start(u8c(0)),
        ],
    });
    assert_eq!(
        show(&wait(menu)),
        "await menu [\"a\", \"b\"] at (1u8, 2u8) wrap axis horizontal axis vertical \
         disabled [c] cursor arrow start 0u8"
    );
    let targets = Wait::Menu(Menu {
        source: MenuSource::Targets(name(Type::Pool(KindId(0)), Name::Pool(PoolId(0)))),
        options: Vec::new(),
    });
    assert_eq!(show(&wait(targets)), "await menu targets foes");
    let dialog = |choice| Wait::Dialog {
        text: text("hi"),
        choice,
    };
    assert_eq!(
        show(&wait(dialog(Some(x())))),
        "await dialog \"hi\" choice x"
    );
    assert_eq!(show(&wait(dialog(None))), "await dialog \"hi\"");
}

#[test]
fn every_place_kind() {
    let n = place(Type::U16, PlaceBase::Name(Name::Local(LocalSlot(1))));
    assert_eq!(show_place(&n), "n");
    let v = place(Type::V2, PlaceBase::Name(Name::Local(LocalSlot(4))));
    let vx = v.field(FieldIx(0), Type::FX);
    assert_eq!(show_place(&vx), "v.x");
    assert_eq!(
        vx.segs,
        [PlaceSeg::Field {
            base_ty: Type::V2,
            field: FieldIx(0)
        }]
    );
    let grid_place = place(
        Type::Array(Box::new(Type::Record(RecordId(0))), 4),
        PlaceBase::Name(Name::Global(GlobalId(1))),
    );
    let element = grid_place.index(i(), Type::Record(RecordId(0)));
    assert_eq!(show_place(&element), "grid[i]");
    let hp = element.field(FieldIx(0), Type::U8);
    assert_eq!(show_place(&hp), "grid[i].hp");
    assert_eq!(hp.ty, Type::U8);
    let through = place(
        Type::U8,
        PlaceBase::ActorField {
            actor: bx(f()),
            field: FieldIx(0),
        },
    );
    assert_eq!(show_place(&through), "f.hp");
}

#[test]
fn ring_methods_take_the_receiver_place_first() {
    let ring = Type::Ring(Box::new(Type::U8), 4);
    let q = || {
        Arg::Inout(place(
            ring.clone(),
            PlaceBase::Name(Name::OwnerField(FieldIx(0))),
        ))
    };
    let maybe = Type::Optional(Box::new(Type::U8));
    let cases = [
        (
            RingOp::Push,
            vec![q(), Arg::Value(u8c(1))],
            Type::Unit,
            "ring.push(&@hp, 1u8)",
        ),
        (RingOp::Pop, vec![q()], maybe.clone(), "ring.pop(&@hp)"),
        (RingOp::Top, vec![q()], maybe, "ring.top(&@hp)"),
        (RingOp::Size, vec![q()], Type::U8, "ring.size(&@hp)"),
        (RingOp::Clear, vec![q()], Type::Unit, "ring.clear(&@hp)"),
    ];
    for (op, args, ty, want) in cases {
        assert_eq!(show(&call(Callee::Ring(op), args, ty)), want);
    }
}
