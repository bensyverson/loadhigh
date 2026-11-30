//! Each declaration kind, printed as a whole program: the fixture, then the
//! fixture with a game, an rng, a typed `let`, handlers of every trigger,
//! every scene setting, a test and a start scene.

use ldh_ir::Button;
use ldh_ir::ast::*;
use ldh_tables::Scalar;

use crate::ast_fixture::*;

const FIXTURE: &str = "\
enum Mode { run, jump }
union Action { Fight(target: u8), Fire }
record Stats { hp: u8 = 1u8, atk: u8 }
protocol Hurt { hp: u8, pos: v2 }
actor Foe: Hurt 16x16 hitbox 8x8 at (4, 4) sprite hero {
    hp: u8 = 3u8
    pos: v2 (root)
    frame: frame of hero (root)
    flip: bool (root)
    pal: palette (root)
    visible: bool (root)
    anim: animation of hero? (root)
    conforms Hurt: hp, pos
}
scene Level {
    lives: u8 = 3u8
}
var score: u16 = 0u16
var grid: Stats[4]
table kinds: Stats (hp, atk) {
    SLIME: 12u8 5u8
}
sprite hero from \"hero.png\" frames idle, run1, run2 anims run, jump
sfx boom
song theme
font big
map level
sprite arrow
fn add(a: u8, b: u8 = 1u8) -> u8 {
    return (a + b : u8)
}
proc hurt(inout hp: u8) {
}
task walk(n: u8) {
}
pool foes: Foe[8]
event Hit(u8)
raster road scroll.x {
    lines 0..10: 1u8
}
tileprops solid, hazard
";

#[test]
fn the_fixture_prints_every_declaration() {
    let p = program();
    assert_eq!(Printer::new(&p).program(), FIXTURE);
}

fn handler(trigger: Trigger, when: Option<Expr>, locals: Vec<Local>, block: Block) -> Handler {
    Handler {
        origin: at(),
        trigger,
        when,
        body: Body { locals, block },
    }
}

fn x_local() -> Vec<Local> {
    vec![Local {
        name: Some("x".into()),
        ty: Type::U8,
        mutability: Mutability::Let,
    }]
}

fn extras() -> Program {
    let mut p = program();
    p.game = Some(Game {
        title: None,
        name: "Pong".into(),
        origin: at(),
        target: Target::Dmg,
        edition: Some(1),
        rom: ldh_target::RomLayout::Mbc5,
        sram: Some(8192),
        save_slots: None,
        font: Some(AssetId(3)),
    });
    p.globals.push(GlobalDecl {
        name: "K".into(),
        origin: at(),
        ty: Type::U8,
        mutability: Mutability::Let,
        value: Some(u8c(3)),
        saved: false,
    });
    p.globals.push(GlobalDecl {
        name: "best".into(),
        origin: at(),
        ty: Type::U16,
        mutability: Mutability::Var,
        value: Some(konst(0, Scalar::U16)),
        saved: true,
    });
    p.rngs = vec![
        RngDecl {
            name: "dice".into(),
            origin: at(),
            seed: Some(7),
        },
        RngDecl {
            name: "loose".into(),
            origin: at(),
            seed: None,
        },
    ];
    let hp = name(Type::U8, Name::OwnerField(FieldIx(0)));
    let x = || name(Type::U8, Name::Local(LocalSlot(0)));
    let dead = ex(
        Type::BOOL,
        ExprKind::Binary {
            op: BinaryOp::Arith(ldh_tables::BinOp::Eq),
            operands: Operands::Scalar(Scalar::U8),
            lhs: bx(hp),
            rhs: bx(u8c(0)),
        },
    );
    let foe = &mut p.kinds[0];
    foe.handlers = vec![
        handler(
            Trigger::Press(Button::A),
            Some(dead.clone()),
            Vec::new(),
            vec![st(StmtKind::Wait(WaitFor::Yield))],
        ),
        handler(Trigger::Release(Button::B), None, Vec::new(), Vec::new()),
        handler(
            Trigger::Hit {
                target: HitTarget::Kind(KindId(0)),
                binder: Some(binder(0)),
            },
            Some(ex(
                Type::BOOL,
                ExprKind::Const(ldh_tables::Value::bool(true)),
            )),
            vec![Local {
                name: Some("other".into()),
                ty: Type::Kind(KindId(0)),
                mutability: Mutability::Let,
            }],
            Vec::new(),
        ),
        handler(
            Trigger::Hit {
                target: HitTarget::Protocol(ProtocolId(0)),
                binder: None,
            },
            None,
            Vec::new(),
            Vec::new(),
        ),
        handler(
            Trigger::Event {
                event: EventId(0),
                binders: vec![binder(0)],
            },
            None,
            x_local(),
            vec![st(StmtKind::Return(Some(x())))],
        ),
        handler(Trigger::Every(4), None, Vec::new(), Vec::new()),
        handler(Trigger::EveryFrame, None, Vec::new(), Vec::new()),
        handler(Trigger::When(dead), None, Vec::new(), Vec::new()),
    ];
    foe.script = Body {
        locals: x_local(),
        block: vec![st(StmtKind::Let {
            binder: binder(0),
            value: u8c(1),
        })],
    };
    let level = &mut p.scenes[0];
    level.allow_tear = true;
    level.settings = vec![
        SceneSetting::Map(name(Type::Asset(AssetKind::Map), Name::Asset(AssetId(4)))),
        SceneSetting::Hud {
            edge: Edge::Top,
            rows: 2,
            overlay: Some((9, 2)),
        },
        SceneSetting::Hud {
            edge: Edge::Bottom,
            rows: 1,
            overlay: None,
        },
        SceneSetting::Hud {
            edge: Edge::Top,
            rows: 1,
            overlay: Some((12, 1)),
        },
        SceneSetting::Messages {
            rows: 2,
            at_row: 16,
            font: Some(AssetId(3)),
        },
        SceneSetting::SpritesCycle {
            keep: vec![KindId(0)],
        },
        SceneSetting::Voices(Some(vec![
            Voice::Pulse1,
            Voice::Pulse2,
            Voice::Wave,
            Voice::Noise,
        ])),
        SceneSetting::Voices(None),
        SceneSetting::Raster(RasterId(0)),
    ];
    level.handlers = vec![handler(
        Trigger::Press(Button::Start),
        None,
        Vec::new(),
        Vec::new(),
    )];
    level.script = Body {
        locals: Vec::new(),
        block: vec![st(StmtKind::Wait(WaitFor::Frames(u8c(1))))],
    };
    p.tests = vec![
        TestDecl {
            name: "jumps".into(),
            origin: at(),
            description: "it jumps".into(),
            scene: Some(SceneId(0)),
            body: Body {
                locals: Vec::new(),
                block: vec![st(StmtKind::Test(TestStmt::Tick(u8c(1))))],
            },
        },
        TestDecl {
            name: "boots".into(),
            origin: at(),
            description: "it boots".into(),
            scene: None,
            body: Body::default(),
        },
    ];
    p.start = Some(SceneId(0));
    p
}

const EXTRAS: &str = "\
game Pong { target: dmg, edition: 1, sram: 8192, font: big }
enum Mode { run, jump }
union Action { Fight(target: u8), Fire }
record Stats { hp: u8 = 1u8, atk: u8 }
protocol Hurt { hp: u8, pos: v2 }
actor Foe: Hurt 16x16 hitbox 8x8 at (4, 4) sprite hero {
    hp: u8 = 3u8
    pos: v2 (root)
    frame: frame of hero (root)
    flip: bool (root)
    pal: palette (root)
    visible: bool (root)
    anim: animation of hero? (root)
    conforms Hurt: hp, pos
    on press a when (@hp == 0u8 : u8) {
        yield
    }
    on release b {
    }
    on hit Foe as other when true {
    }
    on hit Hurt {
    }
    on Hit(x) {
        return x
    }
    every 4 {
    }
    every frame {
    }
    when (@hp == 0u8 : u8) {
    }
    let x: u8 = 1u8
}
scene Level allow tear {
    map level
    hud top 2 overlay 9..11
    hud bottom 1
    hud top 1 overlay 12
    messages rows 2 at row 16 font big
    sprites cycle keep Foe
    voices pulse1, pulse2, wave, noise
    voices all
    raster road
    lives: u8 = 3u8
    on press start {
    }
    wait 1u8
}
var score: u16 = 0u16
var grid: Stats[4]
let K: u8 = 3u8
var best: u16 = 0u16 saved
rng dice seeded 7
rng loose
table kinds: Stats (hp, atk) {
    SLIME: 12u8 5u8
}
sprite hero from \"hero.png\" frames idle, run1, run2 anims run, jump
sfx boom
song theme
font big
map level
sprite arrow
fn add(a: u8, b: u8 = 1u8) -> u8 {
    return (a + b : u8)
}
proc hurt(inout hp: u8) {
}
task walk(n: u8) {
}
pool foes: Foe[8]
event Hit(u8)
raster road scroll.x {
    lines 0..10: 1u8
}
test jumps \"it jumps\" in Level {
    tick 1u8
}
test boots \"it boots\" {
}
tileprops solid, hazard
start Level
";

#[test]
fn every_other_declaration_and_setting_prints() {
    let p = extras();
    assert_eq!(Printer::new(&p).program(), EXTRAS);
}

/// A `shade` pin's printer reads ldh-ir's one gray-name list: a list of its
/// own would keep printing a name `GRAY_NAMES` no longer has (review
/// rv231 F3). Both lists hold the same four names today, so this pins the
/// output rather than failing on the second list.
#[test]
fn a_shade_pin_prints_its_shade_by_gray_names() {
    let mut p = program();
    for shade in 0..4u8 {
        p.assets.push(AssetDecl {
            name: String::new(),
            origin: at(),
            kind: AssetKind::Shade,
            path: None,
            members: Vec::new(),
            anims: Vec::new(),
            parts: Vec::new(),
            data: AssetData::ShadePin {
                color: [0xaa, 0xaa, 0xaa],
                shade,
            },
        });
    }
    let out = Printer::new(&p).program();
    for name in GRAY_NAMES {
        assert!(
            out.contains(&format!("pins #aaaaaa to {name}\n")),
            "no pin printed to {name}:\n{out}"
        );
    }
}

#[test]
fn an_unnamed_row_a_recycled_pool_and_other_raster_targets() {
    let mut p = program();
    p.tables[0].rows.push(TableRow {
        name: None,
        origin: at(),
        cells: vec![u8c(3), u8c(4)],
    });
    p.pools[0].recycle = true;
    p.rasters[0].target = RasterTarget::ScrollY;
    let mut show = p.rasters[0].clone();
    show.target = RasterTarget::Show;
    show.name = "blink".into();
    show.bands = Vec::new();
    p.rasters.push(show);
    let out = Printer::new(&p).program();
    assert!(out.contains("    SLIME: 12u8 5u8\n    3u8 4u8\n"), "{out}");
    assert!(out.contains("pool foes: Foe[8] recycle\n"), "{out}");
    assert!(out.contains("raster road scroll.y {\n"), "{out}");
    assert!(out.contains("raster blink show {\n}\n"), "{out}");
}

/// What a scene's settings declare of the fixed layer, which the checker
/// and the interpreter read alike (rulings ▸ Eighty-ninth round 1,
/// question 570): the HUDs' rows, the box, a top HUD's overlay.
#[test]
fn a_scenes_settings_give_its_fixed_layer() {
    let settings = [
        SceneSetting::Hud {
            edge: Edge::Top,
            rows: 1,
            overlay: Some((9, 2)),
        },
        SceneSetting::Messages {
            rows: 4,
            at_row: 14,
            font: None,
        },
    ];
    let layer = fixed_layer(&settings);
    assert_eq!(layer.hud_top, 1);
    assert_eq!(layer.hud_bottom, 0);
    assert_eq!(layer.overlay, Some((9, 2)));
    assert_eq!(layer.messages, Some((14, 4)));
    assert_eq!(default_text_layer(&settings), Layer::Fixed);
}

/// A text with no `on` goes to the background in a scene with no `hud` or
/// `messages` (04 §7).
#[test]
fn a_scene_with_no_fixed_layer_draws_text_on_the_background() {
    assert_eq!(default_text_layer(&[]), Layer::Bg);
    let bottom = [SceneSetting::Hud {
        edge: Edge::Bottom,
        rows: 2,
        overlay: None,
    }];
    assert_eq!(fixed_layer(&bottom).hud_bottom, 2);
    assert_eq!(default_text_layer(&bottom), Layer::Fixed);
}
