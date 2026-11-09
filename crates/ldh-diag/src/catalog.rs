//! The code catalog of design part 08 (`project/design/08-diagnostics.md`),
//! one row per code.
//!
//! Each row gives the variant, the code's name, its [`Fixability`], 08's
//! message and remedy as templates (`None` where 08 has no wording yet), and
//! the arguments that make the templates read exactly as 08's examples. The
//! test `crates/ldh-diag/tests/catalog_matches_08.rs` reads 08 and holds this
//! table to it in both directions.

use crate::code::Fixability;

macro_rules! catalog {
    ($(
        $variant:ident = $name:literal, $fix:ident,
            $message:expr, $remedy:expr,
            [$(($key:literal, $value:literal)),* $(,)?];
    )*) => {
        /// A diagnostic code: one variant per code row in design part 08.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Code {
            $($variant,)*
        }

        impl Code {
            /// Every code, in 08's order.
            pub const ALL: &'static [Code] = &[$(Code::$variant,)*];

            /// The code as 08 writes it: `D-TASK-NEVER-WAITS`.
            pub const fn name(self) -> &'static str {
                match self {
                    $(Code::$variant => $name,)*
                }
            }

            /// Whether `ldh fix` can apply this code's fix.
            pub const fn fixability(self) -> Fixability {
                match self {
                    $(Code::$variant => Fixability::$fix,)*
                }
            }

            /// 08's message wording with `{name}` holes, if 08 gives one.
            pub const fn message_template(self) -> Option<&'static str> {
                match self {
                    $(Code::$variant => $message,)*
                }
            }

            /// 08's remedy with `{name}` holes, if 08 gives one.
            pub const fn remedy_template(self) -> Option<&'static str> {
                match self {
                    $(Code::$variant => $remedy,)*
                }
            }

            /// The arguments that render the templates as 08's example.
            pub const fn example_args(self) -> &'static [(&'static str, &'static str)] {
                match self {
                    $(Code::$variant => &[$(($key, $value),)*],)*
                }
            }
        }
    };
}

// Rows follow 08's order: the diagnostics table (errors, with the three
// warnings it holds in place), the warnings paragraph, then the lint table.
catalog! {
    TaskNeverWaits = "D-TASK-NEVER-WAITS", Always,
        Some("task {task} never reaches a wait on any path"),
        Some("declare it proc; call it without await"),
        [("task", "arrive")];
    TaskWithoutAwait = "D-TASK-WITHOUT-AWAIT", Always,
        Some("{task} is a task; calling it without await discards its waits"),
        Some("write await {call}, or make {task} a proc"),
        [("task", "step"), ("call", "step(d)")];
    AwaitNotTask = "D-AWAIT-NOT-TASK", Always,
        Some("await on proc {call}, which cannot wait"),
        Some("drop the await"),
        [("call", "control()")];
    ProcWaits = "D-PROC-WAITS", Never,
        Some("proc {proc} reaches wait at :{line} via {via}"),
        Some("declare it task and call it with await"),
        [("proc", "hurt"), ("line", "3"), ("via", "say")];
    FnImpure = "D-FN-IMPURE", Sometimes,
        Some("fn {fn_name} writes field {field} at :{line}"),
        Some("make it a proc, or return the value; a proc call must be a statement or a whole right-hand side: let t = {fn_name}()"),
        [("fn_name", "score_text"), ("field", "msg"), ("line", "2")];
    ProcInExpression = "D-PROC-IN-EXPRESSION", Always,
        Some("{call} is a proc call inside the expression {expr}"),
        Some("let {local} = {call} on the line before (fix hoists it); a proc is a statement or a whole right-hand side"),
        [("call", "rand(0, 1)"), ("expr", "if rand(0, 1) == 0 { … }"), ("local", "r")];
    InoutInTask = "D-INOUT-IN-TASK", Never,
        Some("task {task} takes inout {param}: {ty}; a task would hold the caller's address across a wait"),
        Some("take the value, or pass the actor itself"),
        [("task", "slide"), ("param", "cell"), ("ty", "Cell")];
    LoopWithoutWait = "D-LOOP-WITHOUT-WAIT", Never,
        Some("loop in {owner} can run forever within one tick: the path {path} reaches the loop head without a wait"),
        Some("add yield on that path, wait until …, or bound it with max N"),
        [("owner", "scene Play"), ("path", "if leading { … }")];
    LoopUnbounded = "D-LOOP-UNBOUNDED", Never,
        Some("{loop_kw} in {owner} has no bound"),
        Some("write while c max 8 { }"),
        [("loop_kw", "while"), ("owner", "proc find_target")];
    RaceBranchNeverWaits = "D-RACE-BRANCH-NEVER-WAITS", Never,
        Some("race branch {branch} contains only {stmt}, which does not block; the race would end at once"),
        Some("move the handler outside the race, or wait until … in the branch"),
        [("branch", "2"), ("stmt", "every frame")];
    Recursion = "D-RECURSION", Never,
        Some("{kind} {name} calls itself via {via}"),
        Some("use a loop with a bound, or a ring"),
        [("kind", "task"), ("name", "walk"), ("via", "step")];
    LiteralRange = "D-LITERAL-RANGE", Never,
        Some("{value} does not fit {ty} (max {max}) in {place}"),
        Some("use px, or a smaller value"),
        [("value", "144"), ("ty", "fx"), ("max", "127.996"), ("place", "vel.x")];
    Narrowing = "D-NARROWING", Never,
        Some("assigning {from} ({expr}) to {to} field {field} loses bits"),
        Some("write as {to} (interpreter-checked) or as! {to} (wraps); clamp first if it may be negative: max(0, …) as {to}"),
        [("from", "i16"), ("expr", "hp - d"), ("to", "u8"), ("field", "hp")];
    MixedWidth = "D-MIXED-WIDTH", Never,
        Some("{a_ty} {a} with {b_ty} {b}: {b_ty} holds {range}"),
        Some("({a} as {b_ty}) {op} {b} (interpreter-checked), or use px"),
        [("a_ty", "u16"), ("a", "ticks"), ("b_ty", "fx"), ("b", "0.5"), ("range", "±127.996"), ("op", "*")];
    MatchNotExhaustive = "D-MATCH-NOT-EXHAUSTIVE", Always,
        Some("match on {ty} misses {missing}"),
        Some("add the arms (fix inserts them with empty bodies)"),
        [("ty", "Action"), ("missing", "Heal, Run")];
    PatternMissingPayload = "D-PATTERN-MISSING-PAYLOAD", Always,
        Some("pattern {variant} matches no value: {ty}.{variant} carries a payload ({payload})"),
        Some("write {variant}(_) to ignore it, or {variant}({binds}) to bind it (fix writes {variant}(_), one _ per field)"),
        [("variant", "Heal"), ("ty", "Action"), ("payload", "target: party.Index"), ("binds", "target")];
    OptionalUnchecked = "D-OPTIONAL-UNCHECKED", Never,
        Some("{name} may be none here ({reason})"),
        Some("use spawn … else { }, or if let {name} = …"),
        [("name", "w"), ("reason", "spawn in walkers can fail")];
    OptionalValue = "D-OPTIONAL-VALUE", Never,
        Some("{ty}? is not a type; only actor references and Dir are optional"),
        Some("use a union or a sentinel"),
        [("ty", "u8")];
    RefAcrossWait = "D-REF-ACROSS-WAIT", Never,
        Some("{name}: {kind} is held across {wait}, and {kind} can be killed ({site})"),
        Some("declare it {kind}? and narrow after the wait"),
        [("name", "w"), ("kind", "Walker"), ("wait", "wait 30"), ("site", "level.ldh:88")];
    SingleKindUnguarded = "D-SINGLE-KIND-UNGUARDED", Never,
        Some("{access} in {owner}, which neither spawns {kind} nor tests {kind}.alive"),
        Some("wrap it in if {kind}.alive { … }, or spawn {kind} in this owner first"),
        [("access", "Ball.pos.y read (or Ball.rest written)"), ("owner", "actor Paddle"), ("kind", "Ball")];
    NotSingleKind = "D-NOT-SINGLE-KIND", Never,
        Some("{kind}.{field}: {kind} has pool {pool}, so there is no single slot"),
        Some("iterate the pool, or use {pool}.first"),
        [("kind", "Paddle"), ("field", "pos"), ("pool", "paddles")];
    ProtocolFieldMissing = "D-PROTOCOL-FIELD-MISSING", Never,
        Some("actor {actor} conforms to {protocol} but has no field {field}: {ty}"),
        Some("add the field, or drop the conformance"),
        [("actor", "Crate"), ("protocol", "Pushable"), ("field", "cell"), ("ty", "Cell")];
    ConstSpelling = "D-CONST-SPELLING", Always,
        Some("const is not a declaration in LoadHigh"),
        Some("write let {name}: {ty} = {value}"),
        [("name", "SPEED"), ("ty", "fx"), ("value", "1.5")];
    LetReassigned = "D-LET-REASSIGNED", Always,
        Some("{name} is a let constant; this assigns it"),
        Some("declare it with var"),
        [("name", "x")];
    SceneNotCurrent = "D-SCENE-NOT-CURRENT", Never,
        Some("{actor} can be spawned in {scene}, where {field} does not exist"),
        Some("move the field to a program-wide var, or read it only from {owner}'s own code"),
        [("actor", "Coin"), ("scene", "Bonus"), ("field", "Level.won"), ("owner", "Level")];
    ProtocolFieldReadonly = "D-PROTOCOL-FIELD-READONLY", Never,
        Some("{place} is read-only through {protocol} (declared let)"),
        Some("write it through the concrete kind, or drop let from the protocol"),
        [("place", "npc.name"), ("protocol", "Talkable")];
    TargetsShape = "D-TARGETS-SHAPE", Never,
        Some("menu targets {list}: record {record} has no {field}: {ty} field"),
        Some("give the record name: text and {field}: {ty}, or build the menu from texts"),
        [("list", "party"), ("record", "Member"), ("field", "hp"), ("ty", "u8")];
    ParamReadonly = "D-PARAM-READONLY", Never,
        Some("{param} is a read-only parameter of {callable}; it writes {place}"),
        Some("declare it inout {param}: {ty} and call {callable}(&{param}, …)"),
        [("param", "body"), ("callable", "step"), ("place", "body.grounded"), ("ty", "State")];
    Exclusivity = "D-EXCLUSIVITY", Never,
        Some("{call}: two inout arguments may alias"),
        Some("pass one, or split the call"),
        [("call", "step(&party[i], &party[j])")];
    ShadowsField = "D-SHADOWS-FIELD", Never,
        Some("local {name} shadows field {name}"),
        Some("rename one"),
        [("name", "cpu")];
    ShadowsBuiltin = "D-SHADOWS-BUILTIN", Never,
        Some("{decl} shadows the built-in {name}"),
        Some("rename it"),
        [("decl", "let ticks = 0"), ("name", "ticks")];
    UnknownFrame = "D-UNKNOWN-FRAME", Sometimes,
        Some("sprite {sprite} has no frame {frame}; nearest: {nearest}"),
        Some("use {nearest}, or add the frame to the sheet"),
        [("sprite", "hero"), ("frame", "jmup"), ("nearest", "jump")];
    UnknownName = "D-UNKNOWN-NAME", Never,
        Some("{name} is not declared; nearest: {nearest}"),
        Some("declare it, or fix the spelling"),
        [("name", "hurt"), ("nearest", "hurt_t, Hurt")];
    AmbiguousName = "D-AMBIGUOUS-NAME", Never,
        Some("{name}: {first} and {second} both imported"),
        Some("write {first_short} or {second_short}"),
        [("name", "step"), ("first", "std.grid.step"), ("second", "std.platformer.step"),
         ("first_short", "grid.step"), ("second_short", "platformer.step")];
    TemplateHoleNotAddressable = "D-TEMPLATE-HOLE-NOT-ADDRESSABLE", Never,
        Some("template stored in {place} has hole {{{expr}}}, which has no address"),
        Some("let d = {expr} first"),
        [("place", "msg"), ("expr", "atk * 2")];
    WaitZero = "D-WAIT-ZERO", Never,
        Some("wait 0 waits nothing"),
        Some("delete it, or yield"),
        [];
    EventCycle = "D-EVENT-CYCLE", Never,
        Some("emit {event} → {path}"),
        Some("break the cycle"),
        [("event", "Hit"), ("path", "on Hit emits Hit")];
    FinallyEffect = "D-FINALLY-EFFECT", Never,
        Some("finally block calls {effect}"),
        Some("finally may only write; move the {effect} after the race"),
        [("effect", "goto")];
    RomWrite = "D-ROM-WRITE", Never,
        Some("{place} is in ROM"),
        Some("copy the row into a record first"),
        [("place", "foe_kinds.SLIME.hp")];
    WritesExceedBudget = "D-WRITES-EXCEED-BUDGET", Never,
        Some("{stmt} writes {bytes} bytes in {entries} entries = {bytes} + {entries} × {e} in one tick; the budget is {b} outside a cut"),
        Some("wrap it in cut { }, declare the map double, or opt in with allow tear { }"),
        [("stmt", "blit title_pic"), ("bytes", "360"), ("entries", "18"), ("e", "E"), ("b", "B")];
    LabelSpelling = "D-LABEL-SPELLING", Always,
        Some("{call}: arguments are labeled with :, = assigns"),
        Some("ldh fix rewrites it to {label}: {value}"),
        [("call", "Stats(hp = 1)"), ("label", "hp"), ("value", "1")];
    MapNeedsStorage = "D-MAP-NEEDS-STORAGE", Never,
        Some("map {map} is written by {stmt} at :{line} but declares neither ram nor edits"),
        Some("map {map} … ram ({bytes} bytes) or … edits {edits}"),
        [("map", "level"), ("stmt", "settile"), ("line", "40"), ("bytes", "80"), ("edits", "64")];
    DoubleWindowRows = "D-DOUBLE-WINDOW-ROWS", Never,
        Some("map {map} is double and {rows} rows tall; with {settings} the window needs {more} more rows than the map's 32"),
        Some("shrink the map, or draw the panel on the background or with sprites"),
        [("map", "arena"), ("rows", "28"), ("settings", "hud top 1 and messages rows 4"), ("more", "5")];
    LinkTwice = "D-LINK-TWICE", Never,
        Some("link called twice in tick: {first} at :{first_line} and {second} at :{second_line}"),
        Some("one link exchange per tick; move one into the other"),
        [("first", "handler on press a"), ("first_line", "12"), ("second", "script"), ("second_line", "30")];
    BandNotTable = "D-BAND-NOT-TABLE", Never,
        Some("band lines {lines} computes {expr} per line (≈ {cost} M-cycles)"),
        Some("precompute into a table and index it by line"),
        [("lines", "48..144"), ("expr", "curve * (line - 48) * (line - 48) / 256"), ("cost", "10k")];
    WramOverflow = "D-WRAM-OVERFLOW", Never,
        Some("scene {scene} needs {need} bytes; {available} available. Largest: {largest}"),
        Some("shrink a pool, or move fields to var"),
        [("scene", "Level1"), ("need", "9,120"), ("available", "8,192"), ("largest", "pool walkers 1,536 (6 × 256)")];
    RomOverflow = "D-ROM-OVERFLOW", Never,
        Some("bank {bank} overflows by {over} bytes: {contents}"),
        Some("put the map in its own bank group (bank {group}), or split the scene"),
        [("bank", "3"), ("over", "1,200"), ("contents", "map level2 (9,000) …"), ("group", "level2_data")];
    AsmUndeclaredAccess = "D-ASM-UNDECLARED-ACCESS", Never,
        Some("asm {asm} writes {symbol}, not in writes []"),
        Some("add it to writes"),
        [("asm", "present_road"), ("symbol", "wCamX")];
    AssetMissing = "D-ASSET-MISSING", Never,
        Some("{kind} {name}: {path} not found"),
        Some("add the file, or from \"path\""),
        [("kind", "sprite"), ("name", "hero"), ("path", "assets/sprites/hero.png")];
    AssetFrameCount = "D-ASSET-FRAME-COUNT", Never,
        Some("{file} has {have} frames; the declaration names {named}"),
        Some("match the declaration to the sheet"),
        [("file", "hero.png"), ("have", "4"), ("named", "5")];
    AssetPath = "D-ASSET-PATH", Never,
        Some("{kind} {name}: {path} is not in assets/bg/, assets/sprites/ or assets/tiles/"),
        Some("move it to {suggested}"),
        [("kind", "picture"), ("name", "title_pic"), ("path", "assets/pictures/title.png"), ("suggested", "assets/bg/title.png")];
    PaletteName = "D-PALETTE-NAME", Never,
        Some("palette {name}: a palette name is lowercase letters, digits and _ (and not dmg)"),
        Some("rename it {suggested}"),
        [("name", "Red"), ("suggested", "red")];
    Order = "D-ORDER", Never,
        Some("{first} at :{first_line} comes before {second} at :{second_line}"),
        Some("fields, then handlers, then the script (ldh fmt --check names it)"),
        [("first", "handler on press a"), ("first_line", "12"), ("second", "field hp"), ("second_line", "14")];
    LogicSpelling = "D-LOGIC-SPELLING", Always,
        Some("{word} is spelled {op} in LoadHigh"),
        Some("ldh fix rewrites it"),
        [("word", "and"), ("op", "&&")];
    CondSpelling = "D-COND-SPELLING", Always,
        Some("{written} is spelled {canonical}"),
        Some("ldh fix rewrites it"),
        [("written", "a if c else b"), ("canonical", "if c { a } else { b }")];
    ElseOnNewLine = "D-ELSE-ON-NEW-LINE", Always,
        Some("{word} must share a line with the }} before it"),
        Some("ldh fix joins them"),
        [("word", "else")];
    MapEditsOverflow = "D-MAP-EDITS-OVERFLOW", Never,
        Some("map {map} recorded {edits} edits; capacity {capacity}"),
        Some("map … edits {suggested}"),
        [("map", "level1"), ("edits", "65"), ("capacity", "64"), ("suggested", "128")];
    SceneSettingInActor = "D-SCENE-SETTING-IN-ACTOR", Never,
        Some("{setting} is a scene setting; actor {actor} cannot declare it"),
        Some("move it to the scene that shows this actor"),
        [("setting", "hud top 1"), ("actor", "Hero")];
    ReservedName = "D-RESERVED-NAME", Never,
        Some("{decl}: {word} is a reserved word ({why})"),
        Some("rename it: {suggested}"),
        [("decl", "proc hud"), ("word", "hud"), ("why", "it opens a scene's HUD declaration, hud top 1"), ("suggested", "draw_hud")];
    AsmTargetTwice = "D-ASM-TARGET-TWICE", Never,
        Some("asm proc {name} has two {target} bodies (the first at line {line})"),
        Some("delete one, or tag it for its own target"),
        [("name", "present_road"), ("target", "gb"), ("line", "12")];
    SpriteTargetTwice = "D-SPRITE-TARGET-TWICE", Never,
        Some("sprite {sprite} names an override for {target} twice ({paths})"),
        Some("delete one"),
        [("sprite", "boss"), ("target", "dmg"), ("paths", "\"b.dmg.png\", \"b2.dmg.png\"")];
    CallableNotTopLevel = "D-CALLABLE-NOT-TOP-LEVEL", Never,
        Some("{kind} {name} is declared inside another declaration; fn, proc and task are top level only"),
        Some("move it out, and pass the actor or values it needs as parameters: {kind} {name}({params})"),
        [("kind", "task"), ("name", "die"), ("params", "h: Hopper")];
    MapOutsideScene = "D-MAP-OUTSIDE-SCENE", Never,
        Some("bare map in {owner} names no map: it is the current scene's map only inside a scene's body"),
        Some("name the scene, Level.map, or pass the map in as a parameter"),
        [("owner", "actor Crate")];
    SeamlessLag = "W-SEAMLESS-LAG", Never,
        Some("goto {scene} seamless at :{line} costs {cost} M-cycles to change scenes, more than a frame (17,556): the screen holds for {frames} frames"),
        Some("drop seamless (the change then runs with the display off), or shrink {scene}'s initialization"),
        [("scene", "Level"), ("line", "41"), ("cost", "19,800"), ("frames", "2")];
    SeamlessMayExceed = "W-SEAMLESS-MAY-EXCEED", Never,
        Some("goto {scene} seamless at :{line} fits a frame alone ({alone} M) but may not with the rest of its tick (upper bound {bound} M)"),
        Some("check with ldh measure, or drop seamless"),
        [("scene", "Shop"), ("line", "88"), ("alone", "6,200"), ("bound", "21,900")];
    TickOverran = "W-TICK-OVERRAN", Never,
        Some("ldh measure: scene {scene}, tick {tick} took {cost} M-cycles, over the frame (17,556); the previous frame showed twice"),
        Some("see the tick's top statements in the report"),
        [("scene", "Level"), ("tick", "412"), ("cost", "18,940")];
    KeysOpposing = "D-KEYS-OPPOSING", Never,
        Some("key script holds {a} and {b} together at tick {tick}; phase 1 reads that as neither"),
        Some("release one before pressing the other"),
        [("a", "left"), ("b", "right"), ("tick", "12")];
    PlatformerCellSize = "D-PLATFORMER-CELL-SIZE", Never,
        Some("platformer.step reads map {map}, which is cell {cell}; std.platformer needs cell 8 in edition 1"),
        Some("declare the map cell 8 (the hero's size is free)"),
        [("map", "level2"), ("cell", "16")];
    GridCellSize = "D-GRID-CELL-SIZE", Never,
        Some("grid.push is passed map {map}, which is cell {cell}; std.grid needs cell 16 in edition 1"),
        Some("declare the map cell 16"),
        [("map", "world"), ("cell", "8")];
    GridMapOpen = "D-GRID-MAP-OPEN", Never,
        Some("map {map} row {row}, column {column} is not solid and {actor} can reach it; grid.push would walk off the map"),
        Some("make the edge cell solid in the map's tileprops"),
        [("map", "level2"), ("row", "0"), ("column", "4"), ("actor", "Hero")];
    TileAtTilesets = "D-TILE-AT-TILESETS", Never,
        Some("tile_at({map}, …): {map} can hold {options}; a tile kind needs one tileset"),
        Some("split the set, or use props_at, which needs none"),
        [("map", "m"), ("options", "level1 (tiles forest) and level2 (tiles cave)")];
    RasterTarget = "D-RASTER-TARGET", Never,
        Some("raster {raster} {target}: a band moves scroll.x or scroll.y"),
        Some("name one of the targets listed"),
        [("raster", "road"), ("target", "scroll.z")];
    UnknownTarget = "D-UNKNOWN-TARGET", Never,
        Some("{kind} {name}: {target} is not a target; nearest: {nearest}"),
        Some("use a target name: {valid}"),
        [("kind", "sprite"), ("name", "boss"), ("target", "nez"), ("nearest", "nes"), ("valid", "dmg")];
    AsmNoBodyForTarget = "D-ASM-NO-BODY-FOR-TARGET", Never,
        Some("asm proc {name} has no body for target {target} (it has {has})"),
        Some(r#"add a {target} """…""" body, or build for dmg"#),
        [("name", "present_road"), ("target", "nes"), ("has", "gb")];
    TargetOnly = "D-TARGET-ONLY", Never,
        Some("{name} is in {module}; this build targets {target}"),
        Some("move the access into a gb-only asm body, or build for dmg"),
        [("name", "reg"), ("module", "std.hw.gb"), ("target", "nes")];
    AnimtilesTileset = "D-ANIMTILES-TILESET", Never,
        Some("animtiles {name} ({frames}): {a} is a kind of tileset {a_set}, and {b} of tileset {b_set}"),
        Some("take every frame from one tileset (add {a}'s art to {b_set}'s strip)"),
        [("name", "falls"), ("frames", "fall1, fall2, lava1"), ("a", "lava1"), ("a_set", "cave"),
         ("b", "fall1"), ("b_set", "forest")];
    AnimtilesFramePlaced = "D-ANIMTILES-FRAME-PLACED", Never,
        Some("{site} places {frame}, which is frame {n} of animtiles {anim}; only its base, {base}, is in video memory"),
        Some("place the base {base}; it shows each frame in turn"),
        [("site", "map level1's legend"), ("frame", "water2"), ("n", "2"), ("anim", "waves"), ("base", "water")];
    AnimtilesUnequalLists = "D-ANIMTILES-UNEQUAL-LISTS", Never,
        Some("animtiles {name}: ({a_head}, …) has {a_n} frames and ({b_head}, …) has {b_n}; the lists step together, so each needs the same count"),
        Some("write the common length out, (a, b, a, b, a, b) (c, d, e, c, d, e), or make them two declarations, which the compiler staggers"),
        [("name", "cascade"), ("a_head", "falls_top"), ("a_n", "2"), ("b_head", "falls"), ("b_n", "3")];
    AnimtilesBaseTwice = "D-ANIMTILES-BASE-TWICE", Never,
        Some("{base} heads a frame list of animtiles {a} and of animtiles {b}; two schedules would write one tile"),
        Some("merge them into one declaration, or give one a base of its own"),
        [("base", "water"), ("a", "waves"), ("b", "pond")];
    AnimtilesOverBudget = "D-ANIMTILES-OVER-BUDGET", Never,
        Some("scene {scene} runs animtiles {decls}; their rates share no factor, so all {count} step on one tick once every {period} ticks whatever the offsets: {cost}"),
        Some("give two of them rates with a common factor (falls every 4 and lava every 6 never meet once staggered), drop one, or make one an 8x8 kind (16 + E)"),
        [("scene", "Cave"), ("decls", "falls every 4, lava every 5 and gate every 7 (cell 16 each)"),
         ("count", "three"), ("period", "140"), ("cost", "3 × (64 + E) = 207, over B = 170")];
    LoopBoundNotConstant = "D-LOOP-BOUND-NOT-CONSTANT", Never,
        Some("{loop_kw} in {owner} has max {bound}, and {param} is not known at the call at :{line}"),
        Some("pass a top-level let, or write a literal bound"),
        [("loop_kw", "while"), ("owner", "proc touch"), ("bound", "span_cells(k.box_h)"), ("param", "k"), ("line", "70")];

    InexactLiteral = "W-INEXACT-LITERAL", Always,
        Some("{literal} is not exact in {ty}; using {value} ({num}/256); neighbor {neighbor} ({neighbor_num}/256)"),
        None,
        [("literal", "0.05"), ("ty", "fx"), ("value", "0.05078125"), ("num", "13"),
         ("neighbor", "0.046875"), ("neighbor_num", "12")];
    ShiftSignedDivide = "W-SHIFT-SIGNED-DIVIDE", Never, None, None, [];
    TextOverflows = "W-TEXT-OVERFLOWS", Never, None, None, [];
    IndexUnchecked = "W-INDEX-UNCHECKED", Never, None, None, [];
    OamOversubscribed = "W-OAM-OVERSUBSCRIBED", Never, None, None, [];
    RawRegister = "W-RAW-REGISTER", Never, None, None, [];
    MixedU32 = "W-MIXED-U32", Never, None, None, [];
    Unreachable = "W-UNREACHABLE", Never, None, None, [];
    PaletteColorsMerge = "W-PALETTE-COLORS-MERGE", Never, None, None, [];
    SceneInheritsScreen = "W-SCENE-INHERITS-SCREEN", Never, None, None, [];

    VarNeverMutated = "L-VAR-NEVER-MUTATED", Always,
        Some("var {name} is never written after its initializer"),
        None,
        [("name", "x")];
    CounterWrap = "L-COUNTER-WRAP", Never, None, None, [];
    KillAfterAwait = "L-KILL-AFTER-AWAIT", Never, None, None, [];
    HandlerWaits = "L-HANDLER-WAITS", Never, None, None, [];
    HitEdgeWantsLevel = "L-HIT-EDGE-WANTS-LEVEL", Never, None, None, [];
    EveryAwaitCadence = "L-EVERY-AWAIT-CADENCE", Never, None, None, [];
    LinkNotFirst = "L-LINK-NOT-FIRST", Never, None, None, [];
    VarResetInScene = "L-VAR-RESET-IN-SCENE", Never, None, None, [];
    WaitInLoopNoGuard = "L-WAIT-IN-LOOP-NO-GUARD", Never, None, None, [];
    SpawnOrderDependence = "L-SPAWN-ORDER-DEPENDENCE", Never, None, None, [];
    DivideInLoop = "L-DIVIDE-IN-LOOP", Never, None, None, [];
    SharedCursor = "L-SHARED-CURSOR", Never, None, None, [];
    SaveWithoutHas = "L-SAVE-WITHOUT-HAS", Never, None, None, [];
    TextOnBgScrolling = "L-TEXT-ON-BG-SCROLLING", Never, None, None, [];
    HardcodedMap = "L-HARDCODED-MAP", Never, None, None, [];
    InexactDefaultField = "L-INEXACT-DEFAULT-FIELD", Never, None, None, [];
    LongFile = "L-LONG-FILE", Never, None, None, [];
    Unused = "L-UNUSED", Never, None, None, [];
    MagicNumber = "L-MAGIC-NUMBER", Never, None, None, [];
}
