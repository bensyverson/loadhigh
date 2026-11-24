//! Each statement kind of design part 12 ▸ The core language, and each
//! pattern kind, constructed and printed in the scope of `fn add` inside
//! actor `Foe` (ast_fixture).

use ldh_ir::Button;
use ldh_ir::ast::*;
use ldh_tables::Value;

use crate::ast_fixture::*;

fn show(stmts: Vec<Stmt>) -> String {
    let p = program();
    let ls = locals();
    Printer::new(&p).in_scope(scope(&ls)).block(&stmts)
}

fn one(kind: StmtKind) -> String {
    show(vec![st(kind)])
}

fn grid() -> Expr {
    name(
        Type::Array(Box::new(Type::Record(RecordId(0))), 4),
        Name::Global(GlobalId(1)),
    )
}

fn n_place() -> Place {
    place(Type::U16, PlaceBase::Name(Name::Local(LocalSlot(1))))
}

#[test]
fn bindings_and_assignment() {
    let let0 = StmtKind::Let {
        binder: binder(0),
        value: u8c(3),
    };
    assert_eq!(one(let0), "let x: u8 = 3u8\n");
    let var1 = StmtKind::Let {
        binder: binder(1),
        value: konst(0, ldh_tables::Scalar::U16),
    };
    assert_eq!(one(var1), "var n: u16 = 0u16\n");
    let hidden = StmtKind::Let {
        binder: binder(2),
        value: x(),
    };
    assert_eq!(one(hidden), "let %2: u8 = x\n");
    let swap = StmtKind::Destructure {
        bindings: vec![(binder(0), i()), (binder(6), x())],
    };
    assert_eq!(one(swap), "let (x: u8, i: u8) = (i, x)\n");
    let widened = ex(
        Type::U16,
        ExprKind::Convert {
            conversion: Conversion::Widen,
            value: bx(x()),
        },
    );
    let assign = StmtKind::Assign {
        place: n_place(),
        value: widened,
    };
    assert_eq!(one(assign), "n = widen<u16>(x)\n");
    let call = StmtKind::Call(Call {
        callee: Callee::Fn(CallableId(0)),
        args: vec![
            Arg::Value(x()),
            Arg::Value(ex(
                Type::U8,
                ExprKind::Default(DefaultOf::Param(CallableId(0), ParamIx(1))),
            )),
        ],
    });
    assert_eq!(one(call), "fn add(x, default(add.b))\n");
}

#[test]
fn if_and_guard_with_clauses() {
    let opt = Type::Optional(Box::new(Type::Kind(KindId(0))));
    let clause = Clause::Let {
        pattern: pat(Type::Kind(KindId(0)), PatternKind::Bind(binder(3))),
        value: local(3, opt),
    };
    let full = StmtKind::If {
        clauses: vec![Clause::Test(c()), clause],
        then: vec![st(StmtKind::Break)],
        otherwise: Some(vec![st(StmtKind::Continue)]),
    };
    assert_eq!(
        one(full),
        "if c, let f = f {\n    break\n} else {\n    continue\n}\n"
    );
    let bare = StmtKind::If {
        clauses: vec![Clause::Test(c())],
        then: Vec::new(),
        otherwise: None,
    };
    assert_eq!(one(bare), "if c {\n}\n");
    let guard = StmtKind::Guard {
        clauses: vec![Clause::Test(c())],
        otherwise: vec![st(StmtKind::Return(None))],
    };
    assert_eq!(one(guard), "guard c else {\n    return\n}\n");
}

#[test]
fn match_arms_with_patterns_and_guards() {
    let action = Type::Union(UnionId(0));
    let fight = pat(
        action.clone(),
        PatternKind::Variant {
            variant: VariantIx(0),
            fields: vec![pat(Type::U8, PatternKind::Bind(binder(6)))],
        },
    );
    let arms = vec![
        Arm {
            origin: at(),
            pattern: fight,
            guard: Some(c()),
            body: vec![st(StmtKind::Return(Some(x())))],
        },
        Arm {
            origin: at(),
            pattern: pat(action.clone(), PatternKind::Wild),
            guard: None,
            body: Vec::new(),
        },
    ];
    let m = StmtKind::Match {
        scrutinee: local(7, action),
        arms,
    };
    assert_eq!(
        one(m),
        "match a {\n    .Fight(i) if c => {\n        return x\n    }\n    _ => {\n    }\n}\n"
    );
}

#[test]
fn every_pattern_kind() {
    let p = program();
    let ls = locals();
    let printer = Printer::new(&p).in_scope(scope(&ls));
    let cases = [
        (pat(Type::U8, PatternKind::Wild), "_"),
        (pat(Type::U8, PatternKind::Bind(binder(0))), "x"),
        (
            pat(
                Type::U8,
                PatternKind::Const(Value::new(3, ldh_tables::Scalar::U8)),
            ),
            "3u8",
        ),
        (
            pat(Type::Text, PatternKind::Text(Glyphs::plain("a"))),
            "\"a\"",
        ),
        (pat(Type::Dir, PatternKind::Member(MemberIx(0))), ".up"),
        (
            pat(Type::Enum(EnumId(0)), PatternKind::Member(MemberIx(1))),
            ".jump",
        ),
        (
            pat(
                Type::Row(TableId(0), IndexWidth::U8),
                PatternKind::Row(TableId(0), RowIx(0)),
            ),
            ".SLIME",
        ),
        (
            pat(
                Type::Union(UnionId(0)),
                PatternKind::Variant {
                    variant: VariantIx(1),
                    fields: Vec::new(),
                },
            ),
            ".Fire",
        ),
        (
            pat(
                Type::V2,
                PatternKind::Tuple(vec![
                    pat(Type::FX, PatternKind::Bind(binder(0))),
                    pat(Type::FX, PatternKind::Wild),
                ]),
            ),
            "(x, _)",
        ),
        (pat(opt_foe(), PatternKind::None), "none"),
    ];
    for (pattern, want) in cases {
        assert_eq!(printer.pattern(&pattern), want);
    }
}

#[test]
fn loops() {
    let w = StmtKind::While {
        cond: c(),
        max: Some(u8c(10)),
        body: vec![st(StmtKind::Wait(WaitFor::Yield))],
    };
    assert_eq!(one(w), "while c max 10u8 {\n    yield\n}\n");
    let plain = StmtKind::While {
        cond: c(),
        max: None,
        body: Vec::new(),
    };
    assert_eq!(one(plain), "while c {\n}\n");
    let r = StmtKind::Repeat {
        count: u8c(3),
        body: vec![st(StmtKind::Wait(WaitFor::Frames(u8c(1))))],
    };
    assert_eq!(one(r), "repeat 3u8 {\n    wait 1u8\n}\n");
}

fn for_of(source: ForSource) -> String {
    one(StmtKind::For {
        source,
        body: Vec::new(),
    })
}

#[test]
fn every_for_form() {
    let range = |inclusive| ForSource::Range {
        binder: binder(6),
        from: u8c(0),
        to: u8c(4),
        inclusive,
    };
    assert_eq!(for_of(range(false)), "for i in 0u8..4u8 {\n}\n");
    assert_eq!(for_of(range(true)), "for i in 0u8..=4u8 {\n}\n");
    let elements = |index| ForSource::Elements {
        index,
        item: binder(0),
        source: grid(),
    };
    assert_eq!(
        for_of(elements(Some(binder(6)))),
        "for (i, x) in grid {\n}\n"
    );
    assert_eq!(for_of(elements(None)), "for x in grid {\n}\n");
    let pool = |index| ForSource::Pool {
        index,
        item: binder(3),
        pool: name(Type::Pool(KindId(0)), Name::Pool(PoolId(0))),
    };
    assert_eq!(for_of(pool(None)), "for f in foes {\n}\n");
    // `for (i, r) in rivals` over a pool (fixtures/parse/s4/raster.ldh).
    assert_eq!(for_of(pool(Some(binder(6)))), "for (i, f) in foes {\n}\n");
    let protocol = ForSource::Protocol {
        item: binder(3),
        protocol: ProtocolId(0),
    };
    assert_eq!(for_of(protocol), "for f in Hurt {\n}\n");
    let table = |row| ForSource::Table {
        row,
        item: binder(0),
        table: TableId(0),
    };
    assert_eq!(for_of(table(Some(binder(6)))), "for (i, x) in kinds {\n}\n");
    assert_eq!(for_of(table(None)), "for x in kinds {\n}\n");
}

#[test]
fn jumps_and_waits() {
    assert_eq!(one(StmtKind::Break), "break\n");
    assert_eq!(one(StmtKind::Continue), "continue\n");
    assert_eq!(one(StmtKind::Return(Some(x()))), "return x\n");
    assert_eq!(one(StmtKind::Wait(WaitFor::Frames(u8c(1)))), "wait 1u8\n");
    assert_eq!(one(StmtKind::Wait(WaitFor::Until(c()))), "wait until c\n");
    assert_eq!(
        one(StmtKind::Wait(WaitFor::Press(Button::A))),
        "wait press a\n"
    );
    assert_eq!(
        one(StmtKind::Wait(WaitFor::Release(Button::B))),
        "wait release b\n"
    );
    assert_eq!(one(StmtKind::Wait(WaitFor::Yield)), "yield\n");
    let fade = Wait::Fade {
        direction: FadeDirection::Out,
        frames: u8c(4),
    };
    assert_eq!(one(StmtKind::Await(fade)), "await fade out 4u8\n");
}

#[test]
fn race_and_par() {
    let branches = || {
        vec![
            vec![st(StmtKind::Wait(WaitFor::Yield))],
            vec![st(StmtKind::Wait(WaitFor::Frames(u8c(1))))],
        ]
    };
    let race = StmtKind::Race {
        branches: branches(),
        finally: Some(vec![st(StmtKind::Break)]),
    };
    assert_eq!(
        one(race),
        "race {\n    yield\n} with {\n    wait 1u8\n} finally {\n    break\n}\n"
    );
    let par = StmtKind::Par {
        branches: branches(),
        finally: None,
    };
    assert_eq!(one(par), "par {\n    yield\n} with {\n    wait 1u8\n}\n");
}

#[test]
fn actors_events_and_scenes() {
    let spawn = || Spawn {
        kind: Spawned::Kind(KindId(0)),
        into: SpawnTarget::Pool(PoolId(0)),
        args: Vec::new(),
    };
    let with_else = StmtKind::Spawn {
        spawn: spawn(),
        otherwise: Some(vec![st(StmtKind::Break)]),
    };
    assert_eq!(one(with_else), "spawn Foe in foes else {\n    break\n}\n");
    let bare = StmtKind::Spawn {
        spawn: spawn(),
        otherwise: None,
    };
    assert_eq!(one(bare), "spawn Foe in foes\n");
    let emit = |args| StmtKind::Emit {
        event: EventId(0),
        args,
    };
    assert_eq!(one(emit(vec![x()])), "emit Hit(x)\n");
    assert_eq!(one(emit(Vec::new())), "emit Hit\n");
    assert_eq!(one(StmtKind::Kill(KillTarget::SelfActor)), "kill self\n");
    assert_eq!(one(StmtKind::Kill(KillTarget::Actor(f()))), "kill f\n");
    let goto = |seamless| StmtKind::Goto {
        scene: SceneId(0),
        seamless,
    };
    assert_eq!(one(goto(None)), "goto Level\n");
    assert_eq!(
        one(goto(Some(Seamless { fade: None }))),
        "goto Level seamless\n"
    );
    assert_eq!(
        one(goto(Some(Seamless { fade: Some(8) }))),
        "goto Level seamless fade 8\n"
    );
    let cut = |fade| StmtKind::Cut {
        fade,
        body: Vec::new(),
    };
    assert_eq!(one(cut(Some(8))), "cut fade 8 {\n}\n");
    assert_eq!(one(cut(None)), "cut {\n}\n");
}

#[test]
fn blocks_with_a_property() {
    let suspend = |which| StmtKind::Suspend {
        which,
        body: Vec::new(),
    };
    assert_eq!(one(suspend(Suspended::Others)), "suspend others {\n}\n");
    // `Suspended::Kinds` became `Named`, whose names may be pools too (04
    // ▸ 5: "freezes named pools or kinds").
    assert_eq!(
        one(suspend(Suspended::Named(vec![Frozen::Kind(KindId(0))]))),
        "suspend Foe {\n}\n"
    );
    assert_eq!(
        one(suspend(Suspended::Named(vec![
            Frozen::Pool(PoolId(0)),
            Frozen::Kind(KindId(0)),
        ]))),
        "suspend foes, Foe {\n}\n"
    );
    assert_eq!(one(StmtKind::AllowTear(Vec::new())), "allow tear {\n}\n");
}

#[test]
fn presentation() {
    // `play` and `music` take a handle expression since a sound or song
    // held in a value plays too (09 ▸ Handles are run-time values).
    let sfx = Type::Asset(AssetKind::Sfx);
    let song = Type::Asset(AssetKind::Song);
    let boom = name(sfx.clone(), Name::Asset(AssetId(1)));
    assert_eq!(one(StmtKind::Play(boom)), "play boom\n");
    let theme = name(song, Name::Asset(AssetId(2)));
    assert_eq!(one(StmtKind::Music(Music::Play(theme))), "music theme\n");
    assert_eq!(one(StmtKind::Play(local(0, sfx))), "play x\n");
    assert_eq!(one(StmtKind::Music(Music::Stop)), "music stop\n");
    assert_eq!(one(StmtKind::Music(Music::Pause)), "music pause\n");
    assert_eq!(one(StmtKind::Music(Music::Rewind)), "music rewind\n");
    assert_eq!(one(StmtKind::Anim(Some(AnimIx(1)))), "anim jump\n");
    assert_eq!(one(StmtKind::Anim(None)), "anim none\n");
    let full = TextStmt {
        text: text("hi"),
        x: u8c(1),
        y: u8c(2),
        layer: Some(Layer::Fixed),
        font: Some(AssetId(3)),
        speed: Some(Speed::Frames(u8c(2))),
    };
    assert_eq!(
        one(StmtKind::Text(full)),
        "text \"hi\" at (1u8, 2u8) on fixed font big speed 2u8\n"
    );
    let plain = TextStmt {
        text: text("hi"),
        x: u8c(1),
        y: u8c(2),
        layer: Some(Layer::Bg),
        font: None,
        speed: Some(Speed::Max),
    };
    assert_eq!(
        one(StmtKind::Text(plain)),
        "text \"hi\" at (1u8, 2u8) on bg speed max\n"
    );
}

#[test]
fn every_test_statement() {
    let t = |s| one(StmtKind::Test(s));
    let set = TestStmt::Set {
        place: n_place(),
        value: konst(1, ldh_tables::Scalar::U16),
    };
    assert_eq!(t(set), "set n = 1u16\n");
    assert_eq!(
        t(TestStmt::Press(vec![Button::A, Button::Start])),
        "press a, start\n"
    );
    assert_eq!(t(TestStmt::Release(Button::Select)), "release select\n");
    let hold = TestStmt::HoldFor {
        button: Button::Right,
        frames: u8c(4),
    };
    assert_eq!(t(hold), "hold right for 4u8\n");
    let until = TestStmt::HoldUntil {
        button: Button::Left,
        cond: c(),
        within: u8c(60),
    };
    assert_eq!(t(until), "hold left until c within 60u8\n");
    assert_eq!(t(TestStmt::Tick(u8c(3))), "tick 3u8\n");
    assert_eq!(t(TestStmt::Expect(c())), "expect c\n");
    let within = TestStmt::ExpectWithin {
        frames: u8c(10),
        cond: c(),
    };
    assert_eq!(t(within), "expect within 10u8: c\n");
    let screen = |masks| TestStmt::Screen {
        path: "a.png".into(),
        masks,
    };
    assert_eq!(
        t(screen(vec![Mask::Hud, Mask::Named("sprites".into())])),
        "screen \"a.png\" masking hud, sprites\n"
    );
    assert_eq!(t(screen(Vec::new())), "screen \"a.png\"\n");
    assert_eq!(t(TestStmt::Seed(7)), "seed 7\n");
    assert_eq!(t(TestStmt::Sav("s.sav".into())), "sav \"s.sav\"\n");
    assert_eq!(t(TestStmt::PowerCycle), "power_cycle\n");
}

#[test]
fn origins_print_at_the_end_of_each_statement_line() {
    let p = program();
    let ls = locals();
    let inner = Stmt {
        origin: Origin::hidden(FileId(0), Span { start: 4, end: 9 }, Hidden::Copy),
        kind: StmtKind::Break,
    };
    let outer = Stmt {
        origin: Origin::cst(FileId(0), Span { start: 0, end: 12 }, CstKind(7))
            .with_sugar(Sugar::Loop),
        kind: StmtKind::While {
            cond: c(),
            max: None,
            body: vec![inner],
        },
    };
    let out = Printer::new(&p)
        .with_origins()
        .in_scope(scope(&ls))
        .block(&vec![outer]);
    assert_eq!(
        out,
        "while c {  # f0:0..12 cst#7 from loop\n    break  # f0:4..9 hidden copy\n}\n"
    );
}
