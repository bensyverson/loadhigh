//! The code catalog of design part 08 (`project/design/08-diagnostics.md`),
//! one row per code.
//!
//! Each row gives the variant, the code's name, its [`Fixability`], 08's
//! message and remedy as templates (08 ▸ Style guide 4: every code has both), and
//! the arguments that make the templates read exactly as 08's examples. A row
//! may add further message templates, 08's "also" wordings, each with its
//! own example arguments; they share the remedy (rulings ▸ Twenty-fourth
//! round 1, open question 18; more than one, Forty-ninth round 5). The test `crates/ldh-diag/tests/it/catalog_matches_08.rs`
//! reads 08 and holds this table to it in both directions.
//!
//! file-length: exempt (one table, one row per diagnostic code; split, it could not be scanned or audited whole)

use crate::code::Fixability;

macro_rules! catalog {
    ($(
        $variant:ident = $name:literal, $fix:ident,
            $message:expr, $remedy:expr,
            [$(($key:literal, $value:literal)),* $(,)?]
            $(, also $also:expr, [$(($akey:literal, $avalue:literal)),* $(,)?])*;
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

            /// 08's message wording with `{name}` holes.
            pub const fn message_template(self) -> &'static str {
                match self {
                    $(Code::$variant => $message,)*
                }
            }

            /// 08's remedy with `{name}` holes.
            pub const fn remedy_template(self) -> &'static str {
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

            /// 08's further wordings for the message, the ones its row gives
            /// after "also", in order; they share the remedy.
            pub const fn also_templates(self) -> &'static [&'static str] {
                match self {
                    $(Code::$variant => &[$($also,)*],)*
                }
            }

            /// The arguments that render each further wording as 08's
            /// example, in the order of [`Code::also_templates`].
            pub const fn also_examples(
                self,
            ) -> &'static [&'static [(&'static str, &'static str)]] {
                match self {
                    $(Code::$variant => &[$(&[$(($akey, $avalue),)*],)*],)*
                }
            }

            /// 08's second wording for the message, the first its row gives
            /// after "also", if it has one; it shares the remedy.
            pub const fn also_template(self) -> Option<&'static str> {
                match self.also_templates() {
                    [first, ..] => Some(first),
                    [] => None,
                }
            }

            /// The arguments that render the second wording as 08's example.
            pub const fn also_example_args(self) -> &'static [(&'static str, &'static str)] {
                match self.also_examples() {
                    [first, ..] => first,
                    [] => &[],
                }
            }
        }
    };
}

// Rows follow 08's order: the diagnostics, warnings and lint tables.
catalog! {
    TaskNeverWaits = "D-TASK-NEVER-WAITS", Sometimes,
        "task {task} never reaches a wait on any path",
        "declare it proc; call it without await",
        [("task", "arrive")];
    TaskWithoutAwait = "D-TASK-WITHOUT-AWAIT", Sometimes,
        "{task} is a task; calling it without await discards its waits",
        "write await {call}, or make {task} a proc",
        [("task", "step"), ("call", "step(d)")];
    AwaitNotTask = "D-AWAIT-NOT-TASK", Always,
        "await on proc {call}, which cannot wait",
        "drop the await",
        [("call", "control()")];
    WaitWithoutAwait = "D-WAIT-WITHOUT-AWAIT", Sometimes,
        "{form} waits, so it is written with await",
        "write await before {form} (ldh fix inserts it)",
        [("form", "say")];
    ProcWaits = "D-PROC-WAITS", Sometimes,
        "proc {proc} waits at :{line} ({via}); a proc finishes within one tick",
        "declare it task, and call it with await: await {call}",
        [("proc", "hurt"), ("line", "3"), ("via", "wait 3"), ("call", "hurt()")],
        also "proc {proc} waits at :{line} through its call of {callee}",
        [("proc", "hurt"), ("line", "3"), ("callee", "step"), ("call", "hurt()")],
        also "fn {fn_name} waits at :{line} ({via}); a fn cannot wait",
        [("fn_name", "f"), ("line", "2"), ("via", "wait 1"), ("call", "f()")],
        also "fn {fn_name} waits at :{line} through its call of {callee}",
        [("fn_name", "g"), ("line", "5"), ("callee", "f"), ("call", "g()")];
    FnImpure = "D-FN-IMPURE", Sometimes,
        "fn {fn_name} writes field {field} at :{line}",
        "make it a proc, or return the value; a proc call must be a statement or a whole right-hand side: let t = {fn_name}()",
        [("fn_name", "score_text"), ("field", "msg"), ("line", "2")],
        also "fn {fn_name} writes field {field} at :{line}; the checker cannot tell what {field} refers to here, so it counts as a write beyond the fn",
        [("fn_name", "w"), ("field", "j.hp"), ("line", "18")],
        also "fn {fn_name} calls {callee} {call} at :{line}",
        [("fn_name", "mk"), ("callee", "proc"), ("call", "one()"), ("line", "16")];
    ProcInExpression = "D-PROC-IN-EXPRESSION", Sometimes,
        "{call} is a proc call inside the expression {expr}",
        "let {local} = {call} on the line before (fix hoists it); a proc is a statement or a whole right-hand side",
        [("call", "rand(0, 1)"), ("expr", "if rand(0, 1) == 0 { … }"), ("local", "r")],
        also "{call} in the default of {field} would run at power-on, when var {var} starts, outside every trail",
        [("call", "bump()"), ("field", "Q.a"), ("var", "q"), ("local", "v")],
        also "{call} in the default of {field} would run in {place}, outside every trail",
        [("call", "bump()"), ("field", "Q.a"), ("place", "scene P's map index"), ("local", "v")];
    InoutInTask = "D-INOUT-IN-TASK", Never,
        "task {task} takes inout {param}: {ty}; a task would hold the caller's address across a wait",
        "take the value, or pass the actor itself",
        [("task", "slide"), ("param", "cell"), ("ty", "Cell")];
    InoutUnmarked = "D-INOUT-UNMARKED", Sometimes,
        "{callee} takes inout {param}: {ty}; pass &{arg}",
        "write &{arg}",
        [("callee", "racer.drive"), ("param", "car"), ("ty", "racer.Car"), ("arg", "me")],
        also "{callee} takes inout {param}: {ty}; {arg} is a value, and inout takes a place",
        [("callee", "bump"), ("param", "n"), ("ty", "u8"), ("arg", "x + 1")];
    LoopWithoutWait = "D-LOOP-WITHOUT-WAIT", Sometimes,
        "loop in {owner} can run forever within one tick: the path {path} reaches the loop head without a wait",
        "add yield at the end of the loop's body (:{end}), wait until …, or bound it with max N",
        [("owner", "scene Play"), ("path", "if leading { … }"), ("end", "9")];
    LoopUnbounded = "D-LOOP-UNBOUNDED", Sometimes,
        "{loop_kw} in {owner} has no bound",
        "bound it: {head} max N { … }, N the most passes it may make",
        [("loop_kw", "while"), ("owner", "proc find_target"), ("head", "while i < 9")],
        also "{loop_kw} in {owner} has no bound",
        [("loop_kw", "loop"), ("owner", "proc scan"), ("head", "while true")];
    RaceBranchNeverWaits = "D-RACE-BRANCH-NEVER-WAITS", Never,
        "race branch {branch} completes without waiting; the race would end at once",
        "wait in the branch (wait until …), or move its statements before the race",
        [("branch", "2")];
    Recursion = "D-RECURSION", Never,
        "{kind} {name} calls itself via {via}",
        "use a loop with a bound, or a ring",
        [("kind", "task"), ("name", "walk"), ("via", "step")],
        also "{kind} {name} reads itself via {via}",
        [("kind", "let"), ("name", "A"), ("via", "B")],
        also "{default} reaches itself via {via}",
        [("default", "the default of R.x"), ("via", "R()")],
        also "{kind} {name} calls itself at :{line}",
        [("kind", "proc"), ("name", "walk"), ("line", "3")];
    DivideByZero = "D-DIVIDE-BY-ZERO", Never,
        "{expr} divides by zero",
        "divide by a value that is never 0",
        [("expr", "hp / 0")];
    LiteralRange = "D-LITERAL-RANGE", Sometimes,
        "{value} does not fit {ty} (max {max}) in {place}",
        "use px, or a smaller value",
        [("value", "144"), ("ty", "fx"), ("max", "127.996"), ("place", "vel.x")],
        also "{value} does not fit {ty} in {place}",
        [("value", "0"), ("ty", "an index of slots"), ("place", "slots[0]")];
    RngSeedZero = "D-RNG-SEED-ZERO", Always,
        "rng {stream} seeded 0 never changes: a stream at state 0 stays at 0",
        "seed it with any other value, such as seeded 1",
        [("stream", "bag")],
        also "seed 0 never changes: the default stream at state 0 stays at 0",
        [],
        also "{stream}.reseed({seed}) seeds 0, which never changes: a stream at state 0 stays at 0",
        [("stream", "bag"), ("seed", "0")];
    RngUnseeded = "D-RNG-UNSEEDED", Always,
        "rng {stream} has no seed: a stream starts at the state it is seeded with",
        "write rng {stream} seeded 1, or seed it with any other value but 0",
        [("stream", "bag")];
    NegateUnsigned = "D-NEGATE-UNSIGNED", Sometimes,
        "-{operand} negates an unsigned {ty}; write the widening out",
        "write -({operand} as {wide})",
        [("operand", "hp"), ("ty", "u8"), ("wide", "i16")];
    Narrowing = "D-NARROWING", Sometimes,
        "assigning {from} ({expr}) to {to} {what} {field} loses bits",
        "write as {to} (interpreter-checked) or as! {to} (wraps); clamp first if it may be out of range: {clamp} as {to}",
        [("from", "u16"), ("expr", "total"), ("to", "u8"), ("what", "field"), ("field", "hp"), ("clamp", "min(total, 255)")],
        also "{expr} gives {got}, and {place} is {article} {want}",
        [("expr", "vel.x += pos.x"), ("got", "px"), ("place", "vel.x"), ("article", "an"), ("want", "fx"), ("to", "fx"), ("clamp", "clamp(vel.x + pos.x, -128, 127.99609375)")];
    TypeMismatch = "D-TYPE-MISMATCH", Sometimes,
        "expected {want} in {place}, found {got} ({expr})",
        "convert it (as), or change the declaration",
        [("want", "u8"), ("place", "field hp"), ("got", "bool"), ("expr", "alive")],
        also "{expr} gives {got}, and {place} is {article} {want}",
        [("expr", "vel += pos"), ("got", "v2"), ("place", "vel"), ("article", "a"), ("want", "vel2")];
    NoResult = "D-NO-RESULT", Sometimes,
        "{call} has no result, so it is no value",
        "call it as a statement",
        [("call", "settile(level, 0, 0, ts.wall)")];
    ArgCount = "D-ARG-COUNT", Never,
        "{callee} takes {takes}; this call passes {passes}",
        "pass one argument per parameter; one declared with a default may be left out",
        [("callee", "platformer.solid_at"), ("takes", "3 arguments"), ("passes", "4")],
        also "{callee}: nothing is passed for {params}, declared without a default",
        [("callee", "platformer.step"), ("params", "k: Body")];
    ArgOrder = "D-ARG-ORDER", Sometimes,
        "{callee}: the positional argument {arg} follows the labeled argument {label}",
        "write positional arguments first, then labeled ones, or label this one too",
        [("callee", "move_to"), ("arg", "4"), ("label", "speed")];
    ArgTwice = "D-ARG-TWICE", Never,
        "{callee}: {param} is passed twice",
        "pass each parameter once; a positional argument binds the parameter in its position",
        [("callee", "move_to"), ("param", "speed")];
    ArrayRuleNotFill = "D-ARRAY-RULE-NOT-FILL", Never,
        "an array rule outside a top-level let is a fill, so it cannot use {what} ({expr})",
        "compute the table in a top-level let, or fill it with a constant",
        [("what", "its name i"), ("expr", "i * 2")];
    LetNotConstant = "D-LET-NOT-CONSTANT", Sometimes,
        "let {name} is evaluated at compile time, so it cannot read {state} ({expr})",
        "read only literals, top-level lets and fns over them, or make it a var set at run time",
        [("name", "SWAY"), ("state", "var bend"), ("expr", "sway_at(i)")];
    LetFaults = "D-LET-FAULTS", Never,
        "let {name} cannot be computed: {fault}",
        "change {name}'s definition so it computes: every top-level let is computed before the game starts, read or not",
        [("name", "B"), ("fault", "division by zero")];
    VarNotStarted = "D-VAR-NOT-STARTED", Sometimes,
        "{reader} reads var {read}, which has not started: vars start in declaration order, and {read} is declared after {var}",
        "declare var {read} before var {var}, or start {var} at a constant and set it in a script",
        [("reader", "the initializer of var x"), ("read", "later"), ("var", "x")],
        also "{reader} reads var {var} itself, which has not started",
        [("reader", "the initializer of var x"), ("read", "x"), ("var", "x")];
    TableNotConstant = "D-TABLE-NOT-CONSTANT", Never,
        "table {table} is in ROM, built at compile time, so the default of {field} it leaves out cannot read {state} ({expr})",
        "name {column} among the columns of table {table} and give each row a constant",
        [("table", "foes"), ("field", "Foe.hp"), ("state", "var level"), ("expr", "level"), ("column", "hp")];
    MixedTypes = "D-MIXED-TYPES", Sometimes,
        "{expr} mixes {a_ty} {a} with {b_ty} {b}; two numbers that meet are one type",
        "write {fix}",
        [("expr", "hp - d"), ("a_ty", "u8"), ("a", "hp"), ("b_ty", "i8"), ("b", "d"), ("fix", "(hp as i16) - (d as i16)")];
    MatchNotExhaustive = "D-MATCH-NOT-EXHAUSTIVE", Always,
        "match on {ty} misses {missing}",
        "add the arms (fix inserts them with empty bodies)",
        [("ty", "Action"), ("missing", "Heal, Run")];
    PatternMissingPayload = "D-PATTERN-MISSING-PAYLOAD", Always,
        "pattern {written} matches no value: {ty}.{variant} carries a payload ({payload})",
        "write {ignored} to ignore it, or {written}({binds}) to bind it (fix writes {ignored}, one _ per field)",
        [("written", ".Heal"), ("ty", "Action"), ("variant", "Heal"), ("payload", "target: party.Index"), ("ignored", ".Heal(_)"), ("binds", "target")];
    BareMember = "D-BARE-MEMBER", Always,
        "{name} is a {what} of {ty}, written .{name}; a bare name is never a member or variant",
        "write .{name}, or qualify it with its type",
        [("name", "Heal"), ("what", "variant"), ("ty", "Action")],
        also "{name} after is names a variant, written .{name}; a bare name is never a member or variant",
        [("name", "Fire")];
    OptionalUnchecked = "D-OPTIONAL-UNCHECKED", Sometimes,
        "{name} may be none here ({reason})",
        "unwrap it: if let {name} { … }, or guard let {name} else { … }, or use spawn … else { }",
        [("name", "w"), ("reason", "spawn in walkers can fail")];
    NeverNone = "D-NEVER-NONE", Sometimes,
        "{subject} cannot be none here ({why}), so {test} {outcome}",
        "{action}",
        [("subject", "b"), ("why", "its type is Ball"), ("test", "b != none"),
         ("outcome", "is always true"), ("action", "drop the test; b is already known to exist")];
    UnwrapNotLocal = "D-UNWRAP-NOT-LOCAL", Sometimes,
        "let {name} unwraps a {what}, which anything may write between statements",
        "bind a new name: {example}",
        [("name", "target"), ("what", "field"), ("example", "if let t = target { … }")];
    AnnotationNeeded = "D-ANNOTATION-NEEDED", Sometimes,
        "the type of {name} is not known here: {why}",
        "write the type: {example}",
        [("name", "d"), ("why", ".down needs an expected type"), ("example", "let d: Dir = .down")];
    OptionalValue = "D-OPTIONAL-VALUE", Never,
        "{ty}? is not a type; only actor references and Dir are optional",
        "use a union or a sentinel",
        [("ty", "u8")];
    OptionalResult = "D-OPTIONAL-RESULT", Never,
        "{value} may be none, so it cannot be {use}",
        "give a default: {value} ?? {default}, or unwrap it: if let {name} = {value} { … }",
        [("value", "paddles[0]?.pos.y"), ("use", "stored in y"), ("default", "0"), ("name", "y")];
    RefAcrossWait = "D-REF-ACROSS-WAIT", Never,
        "{name}: {kind} is held across {wait}, and {kind} can be killed ({site})",
        "declare it {kind}? and narrow after the wait",
        [("name", "w"), ("kind", "Walker"), ("wait", "wait 30"), ("site", "level.ldh:88")];
    SingleKindUnguarded = "D-SINGLE-KIND-UNGUARDED", Sometimes,
        "{access} in {owner}, which neither spawns {kind} nor tests {kind}.alive",
        "wrap it in if {kind}.alive { … }, or spawn {kind} in this owner first",
        [("access", "Ball.pos.y read (or Ball.rest written)"), ("owner", "actor Paddle"), ("kind", "Ball")];
    NotSingleKind = "D-NOT-SINGLE-KIND", Sometimes,
        "{kind}.{field}: {kind} has pool {pool}, so {kind} names no one actor",
        "iterate the pool, or unwrap its first: if let p = {pool}.first",
        [("kind", "Paddle"), ("field", "pos"), ("pool", "paddles")],
        also "{test}: {kind} has pool {pool}, so {kind} names no one actor",
        [("test", "let Paddle"), ("kind", "Paddle"), ("pool", "paddles")];
    ProtocolFieldMissing = "D-PROTOCOL-FIELD-MISSING", Sometimes,
        "actor {actor} conforms to {protocol} but has no field {field}: {ty}",
        "add the field, or drop the conformance",
        [("actor", "Crate"), ("protocol", "Pushable"), ("field", "cell"), ("ty", "Cell")];
    PoolTypePlace = "D-POOL-TYPE-PLACE", Never,
        "{place} {name}: pool {kind}: a pool can be a parameter's type only",
        "take the pool as a parameter, proc f(into: pool {kind}), and pass it at each call",
        [("place", "field"), ("name", "targets"), ("kind", "Shot")];
    CycleKeepOver = "D-CYCLE-KEEP-OVER", Never,
        "scene {scene} keeps {count} objects ({sum}); the object table holds 40",
        "keep fewer kinds, or shrink a kept pool",
        [("scene", "Stage"), ("count", "44"), ("sum", "Boss 8, pool guards 18 × 2")];
    CycleActorTooBig = "D-CYCLE-ACTOR-TOO-BIG", Never,
        "actor {kind} ({objects}) can never be drawn in scene {scene}: kept kinds take {kept} of 40",
        "keep fewer kinds, or shrink the sprite",
        [("kind", "Boss"), ("objects", "8 objects"), ("scene", "Stage"), ("kept", "36")];
    ConstSpelling = "D-CONST-SPELLING", Always,
        "const is not a declaration in LoadHigh",
        "write let {name}: {ty} = {value}",
        [("name", "SPEED"), ("ty", "fx"), ("value", "1.5")];
    RecordSpelling = "D-RECORD-SPELLING", Always,
        "struct is not a declaration in LoadHigh",
        "write record {name}",
        [("name", "Stats")];
    VarInCondition = "D-VAR-IN-CONDITION", Sometimes,
        "there is no {kw} var in LoadHigh; a condition binds with let",
        "write {kw} let {clause}; to change it {place}, declare var {copy} = {name} there",
        [("kw", "if"), ("clause", "b"), ("place", "inside the block"), ("copy", "t"), ("name", "b")],
        also "there is no while var in LoadHigh; a while condition is one bool test",
        [("kw", "if"), ("clause", "b"), ("place", "inside the block"), ("copy", "t"), ("name", "b")];
    LetReassigned = "D-LET-REASSIGNED", Sometimes,
        "{name} is a let constant; this assigns it",
        "declare it with var at :{line}: {decl}",
        [("name", "x"), ("line", "2"), ("decl", "var x: u8 = 1")];
    LetRefutable = "D-LET-REFUTABLE", Sometimes,
        "let {pattern} = {value} may not match; a let pattern without else must match every value",
        "add else { … }, or use if let",
        [("pattern", ".right"), ("value", "turn(d)")];
    ElseMustLeave = "D-ELSE-MUST-LEAVE", Sometimes,
        "the else block of {form} reaches its end; it must leave",
        "end it with return, break, continue or goto",
        [("form", "guard let s = b")];
    NoReturn = "D-NO-RETURN", Never,
        "{kind} {name} returns {ty} but can reach its end at :{line} without return",
        "end every path with {ret}",
        [("kind", "proc"), ("name", "f"), ("ty", "u8"), ("line", "2"), ("ret", "a return of type u8")];
    SceneNotCurrent = "D-SCENE-NOT-CURRENT", Never,
        "{actor} can be spawned in {scene}, where {field} does not exist",
        "move the field to a program-wide var, or read it only from {owner}'s own code",
        [("actor", "Coin"), ("scene", "Bonus"), ("field", "Level.won"), ("owner", "Level")],
        also "{actor} can be spawned in {scene}, where {field} does not exist; and {more} in {item}",
        [("actor", "Coin"), ("scene", "Bonus"), ("field", "Level.won"), ("owner", "Level"),
         ("more", "2 more places"), ("item", "actor Coin")];
    ProtocolFieldReadonly = "D-PROTOCOL-FIELD-READONLY", Never,
        "{place} is read-only through {protocol} (declared let)",
        "write it through the concrete kind, or drop let from the protocol",
        [("place", "npc.name"), ("protocol", "Talkable")];
    TargetsShape = "D-TARGETS-SHAPE", Never,
        "menu targets {list}: record {record} has no {field}: {ty} field",
        "give the record name: text and {field}: {ty}, or build the menu from texts",
        [("list", "party"), ("record", "Member"), ("field", "hp"), ("ty", "u8")],
        also "menu targets {list}: {list} is {got}, not an array of records",
        [("list", "bats"), ("got", "a pool of Bat"), ("field", "hp"), ("ty", "u8")];
    ParamReadonly = "D-PARAM-READONLY", Sometimes,
        "{param} is a read-only parameter of {callable}; it writes {place}",
        "declare it inout {param}: {ty} and call {callable}(&{param}, …)",
        [("param", "body"), ("callable", "step"), ("place", "body.grounded"), ("ty", "State")];
    Exclusivity = "D-EXCLUSIVITY", Never,
        "{call}: two inout arguments may alias",
        "pass one, or split the call",
        [("call", "step(&party[i], &party[j])")],
        also "{call}: {written} is written by {callee}, and {beside} is passed beside it",
        [("call", "animate(self, self.body)"), ("written", "self"), ("callee", "animate"), ("beside", "self.body")],
        also "{call}: {passed} is written through {callee}'s parameter, and {callee} reads {read}",
        [("call", "p(&stats)"), ("passed", "stats"), ("callee", "p"), ("read", "stats")];
    ShadowsField = "D-SHADOWS-FIELD", Sometimes,
        "local {name} shadows field {name}",
        "this local hides field {name}; give it its own name",
        [("name", "cpu")];
    ShadowsLocal = "D-SHADOWS-LOCAL", Sometimes,
        "local {name} hides the {outer} {name}",
        "this local hides the {outer} {name}; give it its own name, since a name means one thing in one body",
        [("name", "n"), ("outer", "parameter")];
    ShadowsBuiltin = "D-SHADOWS-BUILTIN", Sometimes,
        "{decl} shadows the built-in {name}",
        "this hides the built-in {name}; give it its own name",
        [("decl", "let ticks = 0"), ("name", "ticks")];
    UnknownFrame = "D-UNKNOWN-FRAME", Sometimes,
        "sprite {sprite} has no {look} {name}; nearest: {nearest}",
        "fix the spelling, or add the {look} to sprite {sprite}",
        [("sprite", "hero"), ("look", "frame"), ("name", "jmup"), ("nearest", "jump")],
        also "sprite {sprite} has no {look} {name}",
        [("sprite", "hero"), ("look", "animation"), ("name", "nosuch")];
    UnknownName = "D-UNKNOWN-NAME", Sometimes,
        "{name} is not declared; nearest: {nearest}",
        "declare it, or fix the spelling",
        [("name", "hurt"), ("nearest", "hurt_t, Hurt")],
        also "{name} is not declared",
        [("name", "hurt")];
    AmbiguousName = "D-AMBIGUOUS-NAME", Never,
        "{name}: {first} and {second} both imported",
        "write {first_short} or {second_short}",
        [("name", "step"), ("first", "std.grid.step"), ("second", "std.platformer.step"),
         ("first_short", "grid.step"), ("second_short", "platformer.step")];
    TemplateHoleNotAddressable = "D-TEMPLATE-HOLE-NOT-ADDRESSABLE", Sometimes,
        "template stored in {place} has hole {{{expr}}}, which has no address",
        "let d = {expr} first",
        [("place", "msg"), ("expr", "atk * 2")];
    HoleFormat = "D-HOLE-FORMAT", Sometimes,
        "{hole} has the format {format}, which no template defines",
        "write {choices}",
        [("hole", "{n:02x}"), ("format", "02x"), ("choices", "{n:3}, {n:03}, {n:+} or {n}")],
        also "{hole} formats a {ty} value with {format}, which takes {takes}",
        [("hole", "{name:5}"), ("ty", "text"), ("format", "5"), ("takes", "a number"),
         ("choices", "{name}")],
        also "{hole} has the retired format fx; .1 shows one decimal",
        [("hole", "{x:fx}"), ("choices", "{x:.1}, {x:3}, {x:03}, {x:+} or {x}")],
        also "{hole} has the width {format}; a width is at most 255",
        [("hole", "{n:5000000000}"), ("format", "5000000000"),
         ("choices", "{n:3}, {n:03}, {n:+} or {n}")];
    HoleRowUnnamed = "D-HOLE-ROW-UNNAMED", Always,
        "{hole} shows a {ty} by its name, but row {row} of {table} has no name",
        "write {{{expr} as {int}}}, or name every row of {table}",
        [("hole", "{r}"), ("ty", "cs.Row"), ("row", "1"), ("table", "cs"), ("expr", "r"),
         ("int", "u8")];
    WaitZero = "D-WAIT-ZERO", Sometimes,
        "wait 0 waits nothing",
        "delete it, or yield",
        [],
        also "every 0 waits nothing between runs",
        [];
    EventCycle = "D-EVENT-CYCLE", Never,
        "emit {event} → {path}",
        "emit {event} somewhere a handler on {event} cannot reach, or set a field and emit it in the next tick",
        [("event", "Hit"), ("path", "on Hit emits Hit")];
    EmitMismatch = "D-EMIT-MISMATCH", Never,
        "emit {event} passes {count}; event {event} declares {first} at {at}",
        "pass what event {event} declares, in its order: {event}({params})",
        [("event", "Scored"), ("count", "2 values"), ("first", "1 value"), ("at", ":4"), ("params", "n: u16")],
        also "emit {event} passes {got} as value {n}; event {event} declares {want} at {at}",
        [("event", "Scored"), ("got", "bool"), ("n", "1"), ("want", "u16"), ("at", ":4"), ("params", "n: u16")];
    FinallyEffect = "D-FINALLY-EFFECT", Never,
        "finally block calls {effect}",
        "finally may only write; move the {effect} after the race",
        [("effect", "goto")],
        also "finally block calls {call}, which reaches {stmt} in {proc} at :{line}",
        [("call", "die()"), ("stmt", "kill"), ("proc", "die"), ("line", "12"), ("effect", "call to die()")];
    DefaultSpawnsOwnKind = "D-DEFAULT-SPAWNS-OWN-KIND", Never,
        "the default of {field} runs {call}, which spawns another {kind} at :{line} in {proc} before this one is made",
        "give {field} a default that spawns nothing, and spawn the other {kind} from {kind}'s script, which runs once this one is made",
        [("field", "Shot.k"), ("call", "more()"), ("kind", "Shot"), ("line", "8"), ("proc", "proc more")];
    DefaultNeedsTrail = "D-DEFAULT-NEEDS-TRAIL", Never,
        "the default of {field} runs {call}, which reaches {stmt} at :{line} in {proc}; a default runs outside every trail",
        "give {field} a default that reaches no goto, cut, await or suspend, and write {stmt} in {owner}'s script instead",
        [("field", "Coin.k"), ("call", "leave()"), ("stmt", "goto Won"), ("line", "3"), ("proc", "proc leave"), ("owner", "Coin")],
        also "{call} in the argument {field} of spawn {kind} reaches {stmt} at :{line} in {proc}; a spawn's arguments run outside every trail",
        [("call", "Q()"), ("field", "q"), ("kind", "Coin"), ("stmt", "goto Won"), ("line", "3"), ("proc", "proc leave"), ("owner", "Coin")],
        also "{call} in {place} reaches {stmt} at :{line} in {proc}; it is evaluated outside every trail",
        [("call", "Q()"), ("place", "a handler's condition"), ("stmt", "goto Won"), ("line", "3"), ("proc", "proc leave"), ("field", "Q()"), ("owner", "Coin")];
    BreakOutsideLoop = "D-BREAK-OUTSIDE-LOOP", Sometimes,
        "{word} is outside any loop",
        "delete the {word}, or write it inside the loop it should leave",
        [("word", "break")],
        also "{word} in a finally would leave it for the loop around its {stmt}; a finally is a proc body, with no loop outside it",
        [("word", "break"), ("stmt", "race")],
        also "{word} in a cut body would leave it for the loop around the cut; a cut body is a proc body, with no loop outside it",
        [("word", "break")];
    CutBodyWaits = "D-CUT-BODY-WAITS", Never,
        "{stmt} in the cut body in {owner} waits, and a cut body is a proc body, which never waits",
        "move it out of the cut body: write it after the cut, where its trail resumes",
        [("stmt", "wait 1"), ("owner", "scene S")],
        also "{stmt} in the cut body in {owner} cannot run between ticks: a race or par runs on the tick's walk, and a cut body runs between ticks",
        [("stmt", "par"), ("owner", "scene S")];
    TestWaits = "D-TEST-WAITS", Never,
        "{stmt} in {owner} waits, and a test's statements run between ticks, outside every trail",
        "let ticks pass with tick N, press or hold, and leave the waits to the game's scripts",
        [("stmt", "wait 1"), ("owner", "test T1")];
    RomWrite = "D-ROM-WRITE", Never,
        "{place} is in ROM",
        "copy the row into a record first",
        [("place", "foe_kinds.SLIME.hp")];
    WritesExceedBudget = "D-WRITES-EXCEED-BUDGET", Sometimes,
        "{stmt} writes {bytes} bytes in {entries} entries, {bytes} + {entries} × {e} + {h} = {total} in one tick; the budget is {b} outside a cut",
        "wrap it in cut { }, declare the map double, or opt in with allow tear { }",
        [("stmt", "blit title_pic"), ("bytes", "360"), ("entries", "18"), ("e", "5"), ("h", "8"), ("total", "458"), ("b", "170")];
    LabelSpelling = "D-LABEL-SPELLING", Always,
        "{call}: arguments are labeled with :, = assigns",
        "write {label}: {value} (ldh fix rewrites it)",
        [("call", "Stats(hp = 1)"), ("label", "hp"), ("value", "1")];
    MapNeedsStorage = "D-MAP-NEEDS-STORAGE", Never,
        "map {map} is written by {stmt} at :{line} but declares neither ram nor edits",
        "add ram to map {map}'s options ({bytes} bytes of RAM), or edits {edits} to log up to {edits} changes",
        [("map", "level"), ("stmt", "settile"), ("line", "40"), ("bytes", "80"), ("edits", "64")];
    DoubleWindowRows = "D-DOUBLE-WINDOW-ROWS", Never,
        "map {map} is double and {rows} rows tall; with {settings} the window needs {more} more rows than the map's 32",
        "shrink the map, or draw the panel on the background or with sprites",
        [("map", "arena"), ("rows", "28"), ("settings", "hud top 1 and messages rows 4"), ("more", "5")];
    LinkTwice = "D-LINK-TWICE", Never,
        "link called twice in tick: {first} at :{first_line} and {second} at :{second_line}",
        "one link exchange per tick; move one into the other",
        [("first", "handler on press a"), ("first_line", "12"), ("second", "script"), ("second_line", "30")];
    BandNotTable = "D-BAND-NOT-TABLE", Never,
        "band lines {lines} computes {expr} per line (≈ {cost} M-cycles)",
        "precompute into a table and index it by line",
        [("lines", "48..144"), ("expr", "curve * (line - 48) * (line - 48) / 256"), ("cost", "10k")];
    WramOverflow = "D-WRAM-OVERFLOW", Never,
        "scene {scene} needs {need} bytes; {available} available. Largest: {largest}",
        "shrink a pool, or move fields to var",
        [("scene", "Level1"), ("need", "9,120"), ("available", "8,192"), ("largest", "pool walkers 1,536 (6 × 256)")];
    RomOverflow = "D-ROM-OVERFLOW", Never,
        "bank {bank} overflows by {over} bytes: {contents}",
        "put the map in its own bank group (bank {group}), or split the scene",
        [("bank", "3"), ("over", "1,200"), ("contents", "map level2 (9,000) …"), ("group", "level2_data")];
    Rom32kOverflow = "D-ROM-32K-OVERFLOW", Never,
        "the game takes {total} bytes, past the {limit} of rom: 32k: code {code}, tables {tables}, tiles {tiles}",
        "shrink the largest, or delete rom: 32k to build for MBC5, which has banks",
        [("total", "33,120"), ("limit", "32,768"), ("code", "24,100"), ("tables", "5,000"), ("tiles", "4,020")],
        also "{section} takes at least {bytes} bytes by itself, past the {limit} of rom: 32k",
        [("section", "S0.main"), ("bytes", "40,596"), ("limit", "32,768")],
        also "{section} takes {bytes} bytes, and with the rest of the game passes the {limit} of rom: 32k",
        [("section", "constant arrays"), ("bytes", "31,000"), ("limit", "32,768")];
    AsmUndeclaredAccess = "D-ASM-UNDECLARED-ACCESS", Never,
        "asm {asm} writes {symbol}, not in writes []",
        "add {symbol} to its writes: writes [{symbol}]",
        [("asm", "present_road"), ("symbol", "wCamX")];
    AssetMissing = "D-ASSET-MISSING", Never,
        "{kind} {name}: {path} not found",
        "add {path}, or name the file: {kind} {name} from \"path\"",
        [("kind", "sprite"), ("name", "hero"), ("path", "assets/sprites/hero.png")];
    AssetFrameCount = "D-ASSET-FRAME-COUNT", Never,
        "{file} has {have} frames; the declaration names {named}",
        "declare {have} frames, or draw {named} in {file}",
        [("file", "hero.png"), ("have", "4"), ("named", "5")];
    AssetSize = "D-ASSET-SIZE", Never,
        "{kind} {name} is {size}; a {kind}'s sides are whole tiles, multiples of 8",
        "declare {name} {fix}, and draw its art to that size",
        [("kind", "picture"), ("name", "odd"), ("size", "12x8"), ("fix", "16x8")];
    TilesStripSize = "D-TILES-STRIP-SIZE", Never,
        "tiles {name}: {file} is {size}; its maps are cell {cell}, so its kinds are {cell}x{cell} and both sides are whole kinds, multiples of {cell}",
        "draw {file} as {fix}, in whole {cell}x{cell} kinds side by side",
        [("name", "world"), ("file", "assets/tiles/world.png"), ("size", "56x8"), ("cell", "16"), ("fix", "64x16")];
    ToneNote = "D-TONE-NOTE", Never,
        "sfx {name}: {note} is no note from C2 to C8 (a letter A to G, s for a sharp, then the octave)",
        "write a note from C2 to C8, such as E6 or Fs5",
        [("name", "blip"), ("note", "H5")];
    AssetPath = "D-ASSET-PATH", Never,
        "{kind} {name}: {path} is not in assets/bg/, assets/sprites/ or assets/tiles/",
        "move it to {suggested}",
        [("kind", "picture"), ("name", "title_pic"), ("path", "assets/pictures/title.png"), ("suggested", "assets/bg/title.png")];
    PaletteName = "D-PALETTE-NAME", Sometimes,
        "palette {name}: a palette name starts with a letter and is lowercase letters, digits and _ (and not dmg)",
        "rename it {suggested}",
        [("name", "Red"), ("suggested", "red")];
    PaletteLabel = "D-PALETTE-LABEL", Never,
        "palette {name} would define {symbol} for gbcli, as {other} does",
        "rename one of them: gbcli capitalizes each word of a palette's name and drops the _s, so x_2 is PaletteX2, as x2 is",
        [("name", "x_2"), ("symbol", "PaletteX2"), ("other", "palette x2")],
        also "palette {name} would define {symbol} for gbcli, as {sheet}'s frames do",
        [("name", "frame0"), ("symbol", "PaletteFrame0"), ("sheet", "sprite pal_ette")];
    SongSymbol = "D-SONG-SYMBOL", Never,
        "song {name} would define {symbol} for gbcli, as song {other} does",
        "rename one of them: a song NAME defines song_NAME, song_NAME_TIMER and song_NAME_TMA for gbcli",
        [("name", "a_TIMER"), ("symbol", "song_a_TIMER"), ("other", "a")];
    PaletteColors = "D-PALETTE-COLORS", Never,
        "palette {name}: a palette has 4 colors, not {count}",
        "write 4 colors, each white, lightgray, darkgray, black or a hex color such as #f00 or #ff0000",
        [("name", "sea"), ("count", "3")],
        also "palette {name}: {color} is no color; a hex color has 3 or 6 digits",
        [("name", "sea"), ("color", "#1234")];
    PaletteWriteOnly = "D-PALETTE-WRITE-ONLY", Never,
        "{place} is write-only; a program knows the palette it sets",
        "keep the palette you set in a var of its own",
        [("place", "bg.pal")];
    ShadeTwice = "D-SHADE-TWICE", Never,
        "{color} is pinned twice; the first pin is at :{line}",
        "delete one of the two pins; a color keeps one shade",
        [("color", "#346856"), ("line", "3")],
        also "{color} is {first} in RGB555, which keeps each channel's top 5 bits, so it is pinned twice; the first pin is at :{line}",
        [("color", "#ff8800"), ("first", "#f80"), ("line", "3")];
    Order = "D-ORDER", Sometimes,
        "{first} at :{first_line} comes before {second} at :{second_line}",
        "move {second} above {first}: fields, then handlers, then the script",
        [("first", "handler on press a"), ("first_line", "12"), ("second", "field hp"), ("second_line", "14")];
    LogicSpelling = "D-LOGIC-SPELLING", Always,
        "{word} is spelled {op} in LoadHigh",
        "write {op} (ldh fix rewrites it)",
        [("word", "and"), ("op", "&&")];
    RangeSpelling = "D-RANGE-SPELLING", Sometimes,
        "... is spelled ..= in LoadHigh",
        "write ..=; .. is the range that stops before its end",
        [];
    SavSpelling = "D-SAV-SPELLING", Always,
        "sram is spelled sav in a test",
        "write sav (ldh fix rewrites it)",
        [];
    SavAbsolute = "D-SAV-ABSOLUTE", Never,
        "sav \"{path}\" is an absolute path, which only one machine has",
        "write the path from this file's folder, such as sav \"saves/slot0.sav\"; .. reaches a folder games share",
        [("path", "/tmp/slot0.sav")];
    CondSpelling = "D-COND-SPELLING", Always,
        "{written} is spelled {canonical}",
        "write {canonical} (ldh fix rewrites it)",
        [("written", "a if c else b"), ("canonical", "if c { a } else { b }")];
    ElseOnNewLine = "D-ELSE-ON-NEW-LINE", Always,
        "{word} must share a line with the }} before it",
        "write }} {word} {{ on one line (ldh fix joins them)",
        [("word", "else")];
    MapEditsOverflow = "D-MAP-EDITS-OVERFLOW", Never,
        "map {map} recorded {edits} edits; capacity {capacity}",
        "raise the capacity: map {map} … edits {suggested}",
        [("map", "level1"), ("edits", "65"), ("capacity", "64"), ("suggested", "128")];
    SceneSettingInActor = "D-SCENE-SETTING-IN-ACTOR", Never,
        "{setting} is a scene setting; actor {actor} cannot declare it",
        "move it to the scene that shows this actor",
        [("setting", "hud top 1"), ("actor", "Hero")];
    ReservedName = "D-RESERVED-NAME", Sometimes,
        "{decl}: {word} is a reserved word ({why})",
        "rename it: {suggested}",
        [("decl", "proc hud"), ("word", "hud"), ("why", "it opens a scene's HUD declaration, hud top 1"), ("suggested", "draw_hud")];
    AsmTargetTwice = "D-ASM-TARGET-TWICE", Never,
        "asm proc {name} has two {target} bodies (the first at line {line})",
        "delete one, or tag it for its own target",
        [("name", "present_road"), ("target", "gb"), ("line", "12")];
    SpriteTargetTwice = "D-SPRITE-TARGET-TWICE", Never,
        "sprite {sprite} names an override for {target} twice ({paths})",
        "delete one",
        [("sprite", "boss"), ("target", "dmg"), ("paths", "\"b.dmg.png\", \"b2.dmg.png\"")];
    CallableNotTopLevel = "D-CALLABLE-NOT-TOP-LEVEL", Never,
        "{kind} {name} is declared inside another declaration; fn, proc and task are top level only",
        "move it out, and pass the actor or values it needs as parameters: {kind} {name}({params})",
        [("kind", "task"), ("name", "die"), ("params", "h: Hopper")];
    KeywordAsName = "D-KEYWORD-AS-NAME", Never,
        "{word} starts {construct} here",
        "give the {thing} its own name",
        [("word", "anim"), ("construct", "an anim statement"), ("thing", "variable")];
    StatementInArm = "D-STATEMENT-IN-ARM", Sometimes,
        "{word} starts a statement; a match arm's body is an expression or a block",
        "write the statement in a block: {{ {word} … }}",
        [("word", "return")],
        also "{word} starts a statement; an if standing as a match arm's body is an expression, and its branches are values",
        [("word", "break")];
    Syntax = "D-SYNTAX", Sometimes,
        "unexpected {found}; expected {expected}",
        "rewrite it as {help} shows",
        [("found", "="), ("expected", "an expression"), ("help", "ldh help scripts")];
    NestingTooDeep = "D-NESTING-TOO-DEEP", Never,
        "{found} nests deeper than {limit} levels",
        "bind an inner part to a let first, or move it into a fn",
        [("found", "("), ("limit", "256")];
    MapOutsideScene = "D-MAP-OUTSIDE-SCENE", Sometimes,
        "bare map in {owner} names no map: it is the current scene's map only inside a scene's body",
        "name the scene, Level.map, or pass the map in as a parameter",
        [("owner", "actor Crate")];
    KeysOpposing = "D-KEYS-OPPOSING", Never,
        "key script holds {a} and {b} together at tick {tick}; phase 1 reads that as neither",
        "release one before pressing the other",
        [("a", "left"), ("b", "right"), ("tick", "12")];
    PlatformerCellSize = "D-PLATFORMER-CELL-SIZE", Never,
        "platformer.step reads map {map}, which is cell {cell}; std.platformer needs cell 8 in edition 1",
        "declare the map cell 8 (the hero's size is free)",
        [("map", "level2"), ("cell", "16")];
    GridCellSize = "D-GRID-CELL-SIZE", Never,
        "grid.push is passed map {map}, which is cell {cell}; std.grid needs cell 16 in edition 1",
        "declare the map cell 16",
        [("map", "world"), ("cell", "8")];
    GridMapOpen = "D-GRID-MAP-OPEN", Never,
        "map {map} row {row}, column {column} is not solid and {actor} can reach it; grid.push would walk off the map",
        "make the edge cell solid in the map's tileprops",
        [("map", "level2"), ("row", "0"), ("column", "4"), ("actor", "Hero")];
    TileAtTilesets = "D-TILE-AT-TILESETS", Never,
        "{call}({map}, …): {map} is a map of any tileset ({tilesets}); a tile kind needs one",
        "write the handle's type as {tileset}.Map, naming its tileset, or use props_at, which needs none",
        [("call", "tile_at"), ("map", "m"), ("tilesets", "forest, cave"), ("tileset", "forest")],
        also "{call}({map}, …): {map} is a map of any tileset ({tilesets}); a tile kind needs one; and {more} in {item}",
        [("call", "tile_at"), ("map", "m"), ("tilesets", "forest, cave"), ("tileset", "forest"),
         ("more", "2 more places"), ("item", "proc probe")];
    RasterTarget = "D-RASTER-TARGET", Sometimes,
        "raster {raster} {target}: a band moves scroll.x, scroll.y or show",
        "write scroll.x, scroll.y or show",
        [("raster", "road"), ("target", "scroll.z")];
    RasterTargetTwice = "D-RASTER-TARGET-TWICE", Never,
        "scene {scene} gives {target} two values on lines {lines}: band {first} at :{first_line} and band {second} at :{second_line}",
        "move one band's lines off the other's, or merge them into one band",
        [("scene", "Race"), ("target", "scroll.x"), ("lines", "72..96"), ("first", "road"), ("first_line", "40"), ("second", "sway"), ("second_line", "41")],
        also "scene {scene} names band {band} twice, at :{first_line} and :{second_line}",
        [("scene", "Race"), ("band", "road"), ("first_line", "40"), ("second_line", "41")];
    ShowBesideDouble = "D-SHOW-BESIDE-DOUBLE", Never,
        "scene {scene} shows the show band {band} on its double map {map}: the two cannot share a scene",
        "drop double from map {map}, or wipe by scrolling with a scroll.x or scroll.y band",
        [("scene", "Floor"), ("band", "veil"), ("map", "level")];
    UnknownTarget = "D-UNKNOWN-TARGET", Sometimes,
        "{kind} {name}: {target} is not a target; nearest: {nearest}",
        "use a target name: {valid}",
        [("kind", "sprite"), ("name", "boss"), ("target", "nez"), ("nearest", "nes"), ("valid", "dmg")],
        also "{kind} {name}: {target} is not a target this ldh builds",
        [("kind", "game"), ("name", "Demo"), ("target", "nes"), ("valid", "dmg")];
    UnknownEdition = "D-UNKNOWN-EDITION", Sometimes,
        "game {name}: edition {edition} is not an edition this ldh builds",
        "use an edition this ldh builds: {valid}",
        [("name", "Demo"), ("edition", "2"), ("valid", "1")];
    TextOutsideMap = "D-TEXT-OUTSIDE-MAP", Never,
        "a text of {glyphs} glyphs from cell ({col}, {row}) runs outside the {target} tile map, whose last cell is ({lastcol}, {lastrow})",
        "start the text at a cell from (0, 0) to ({lastcol}, {lastrow}), with room for its glyphs",
        [("glyphs", "3"), ("col", "30"), ("row", "31"), ("target", "dmg"), ("lastcol", "31"), ("lastrow", "31")],
        also "{axis} {value} is outside the {target} tile map, whose {axis}s run from 0 to {last}",
        [("axis", "row"), ("value", "127"), ("target", "dmg"), ("last", "31"), ("lastcol", "31"), ("lastrow", "31")];
    TextTooLong = "D-TEXT-TOO-LONG", Never,
        "{form} shows a text of {glyphs} glyphs; a say or dialog shows at most {limit}",
        "shorten the text, or split it across two {form}s",
        [("form", "say"), ("glyphs", "129"), ("limit", "128")];
    ChoiceTooWide = "D-CHOICE-TOO-WIDE", Never,
        "{form} item {label} is {width} glyphs wide and ends in column {end}; a box row ends at column {last}",
        "shorten the labels, or set the item in a menu, one to a row",
        [("form", "dialog choice"), ("label", "\"TO LOOK\""), ("width", "7"), ("end", "21"), ("last", "19")];
    BlitOutsideMap = "D-BLIT-OUTSIDE-MAP", Sometimes,
        "{kind} {name} is {n} tiles {extent}; blitted from {axis} {value} it runs past the {target} tile map's last {axis}, {last}",
        "blit it from {axis} 0 to {max}, so its {n} tiles fit",
        [("kind", "picture"), ("name", "full"), ("n", "20"), ("extent", "wide"), ("axis", "column"), ("value", "13"),
         ("target", "dmg"), ("last", "31"), ("max", "12")],
        also "{kind} {name} is {n} tiles {extent}, more than the {target} tile map's {size}",
        [("kind", "picture"), ("name", "huge"), ("n", "33"), ("extent", "wide"), ("axis", "column"), ("target", "dmg"),
         ("size", "32"), ("max", "0")];
    CanvasSize = "D-CANVAS-SIZE", Never,
        "canvas {name} is {size}; each side is a multiple of 8 from 8 to 248",
        "declare each side a multiple of 8 from 8 to 248, and few enough tiles to fit",
        [("name", "pad"), ("size", "100x96")],
        also "canvas {name} needs {need} tiles; scene {scene} has {left} background tiles left",
        [("name", "pad"), ("need", "192"), ("scene", "Easel"), ("left", "64")],
        also "saved canvas {name} takes {bytes} bytes; a save slot holds {slot}",
        [("name", "pad"), ("bytes", "3,072"), ("slot", "2,044")];
    BlitCanvasHandle = "D-BLIT-CANVAS-HANDLE", Never,
        "{handle} holds a canvas in a variable or place; blit shows only a canvas named at the call",
        "name the canvas in the blit, as blit(pad, 2, 1), in the scene that shows it",
        [("handle", "c")];
    StampSpriteHandle = "D-STAMP-SPRITE-HANDLE", Never,
        "{handle} holds a sprite in a variable or place; stamp draws only a sprite named at the call",
        "name the sprite at the call, as stamp(pad, brush, 0, 8, 8); to choose between sprites, stamp in each branch of an if",
        [("handle", "s")];
    FixedRowUndeclared = "D-FIXED-ROW-UNDECLARED", Sometimes,
        "{what} at row {row} is on the fixed layer, outside the rows scene {scene} declares ({rows}), so it never shows",
        "declare row {row} in the HUD's overlay, hud top {hud} overlay {row}, or draw the text on bg",
        [("what", "text"), ("row", "9"), ("scene", "Stage"), ("rows", "row 0"), ("hud", "1")];
    HudOverlay = "D-HUD-OVERLAY", Never,
        "overlay {rows} overlaps {other}'s rows",
        "declare one overlay on a top HUD, of rows below it and on the screen: hud top 1 overlay 9",
        [("rows", "0..2"), ("other", "hud top 1")],
        also "overlay {rows} is on {hud}; only a top HUD has a second window segment",
        [("rows", "9"), ("hud", "hud bottom 2")],
        also "overlay {rows} runs past the screen's last row, {last}",
        [("rows", "17..20"), ("last", "17")],
        also "overlay {rows} holds no row",
        [("rows", "9..9")],
        also "scene {scene} declares a second overlay; the first is at :{line}",
        [("scene", "Stage"), ("line", "12")];
    AsmNoBodyForTarget = "D-ASM-NO-BODY-FOR-TARGET", Never,
        "asm proc {name} has no body for target {target} (it has {has})",
        r#"add a {target} """…""" body, or build for dmg"#,
        [("name", "present_road"), ("target", "nes"), ("has", "gb")];
    TargetOnly = "D-TARGET-ONLY", Never,
        "{name} is in {module}; this build targets {target}",
        "move the access into a gb-only asm body, or build for dmg",
        [("name", "reg"), ("module", "std.hw.gb"), ("target", "nes")];
    AnimtilesTileset = "D-ANIMTILES-TILESET", Never,
        "animtiles {name} ({frames}): {a} is a kind of tileset {a_set}, and {b} of tileset {b_set}",
        "take every frame from one tileset (add {a}'s art to {b_set}'s strip)",
        [("name", "falls"), ("frames", "fall1, fall2, lava1"), ("a", "lava1"), ("a_set", "cave"),
         ("b", "fall1"), ("b_set", "forest")];
    AnimtilesFramePlaced = "D-ANIMTILES-FRAME-PLACED", Never,
        "{site} places {frame}, which is frame {n} of animtiles {anim}; only its base, {base}, is in video memory",
        "place the base {base}; it shows each frame in turn",
        [("site", "map level1's legend"), ("frame", "water2"), ("n", "2"), ("anim", "waves"), ("base", "water")];
    AnimtilesUnequalLists = "D-ANIMTILES-UNEQUAL-LISTS", Sometimes,
        "animtiles {name}: ({a_head}, …) has {a_n} frames and ({b_head}, …) has {b_n}; the lists step together, so each needs the same count",
        "write the common length out, (a, b, a, b, a, b) (c, d, e, c, d, e), or make them two declarations, which the compiler staggers",
        [("name", "cascade"), ("a_head", "falls_top"), ("a_n", "2"), ("b_head", "falls"), ("b_n", "3")];
    AnimtilesBaseTwice = "D-ANIMTILES-BASE-TWICE", Never,
        "{base} heads a frame list of animtiles {a} and of animtiles {b}; two schedules would write one tile",
        "merge them into one declaration, or give one a base of its own",
        [("base", "water"), ("a", "waves"), ("b", "pond")];
    AnimtilesOverBudget = "D-ANIMTILES-OVER-BUDGET", Never,
        "scene {scene} runs animtiles {decls}; their rates share no factor, so all {count} step on one tick once every {period} ticks whatever the offsets: {cost}",
        "give two of them rates with a common factor (falls every 4 and lava every 6 never meet once staggered), drop one, or make one an 8x8 kind (16 + E)",
        [("scene", "Cave"), ("decls", "falls every 4, lava every 5 and gate every 7 (cell 16 each)"),
         ("count", "three"), ("period", "140"), ("cost", "3 × (64 + E) = 207, over B = 170")];
    LoopBoundNotConstant = "D-LOOP-BOUND-NOT-CONSTANT", Never,
        "{loop_kw} in {owner} has max {bound}, and {param} is not known at the call at :{line}",
        "pass a top-level let, or write a literal bound",
        [("loop_kw", "while"), ("owner", "proc touch"), ("bound", "span_cells(k.box_h)"), ("param", "k"), ("line", "70")];
    FontMissingGlyph = "D-FONT-MISSING-GLYPH", Never,
        "'{ch}' ({code_point}) is not in font {font}",
        "draw it in {file}, or add it with gbcli font import FILE.bdf --chars",
        [("ch", "¿"), ("code_point", "U+00BF"), ("font", "talk"), ("file", "assets/fonts/talk.yaff")];
    FontNotFixed = "D-FONT-NOT-FIXED", Never,
        "font {font} is declared fixed, but its glyph '{ch}' is {width} px wide; a fixed font's glyphs are all 8",
        "declare it variable, or widen '{ch}' to 8 px in {file}",
        [("font", "digits"), ("ch", "1"), ("width", "5"), ("file", "assets/fonts/digits.yaff")];
    FontTooManyGlyphs = "D-FONT-TOO-MANY-GLYPHS", Never,
        "the program draws {count} distinct glyphs in font {font}; a font's strings can encode 766",
        "draw some of the text in a second font, or use fewer distinct characters",
        [("count", "803"), ("font", "talk")];
    VariableFontNoWait = "D-VARIABLE-FONT-NO-WAIT", Sometimes,
        "{stmt} in {owner} draws in variable font {font}, which waits, and a {kind} cannot wait",
        "make {name} a task and await it, or draw the text in a fixed font",
        [("stmt", "text \"Game over\""), ("owner", "proc show_end"), ("font", "talk"), ("kind", "proc"),
         ("name", "show_end")],
        also "{stmt} in {owner} draws in variable font {font}, which waits, and a {kind} is a proc body, which never waits",
        [("stmt", "text \"Game over\""), ("owner", "the cut body in scene S"), ("font", "talk"),
         ("kind", "cut body"), ("name", "the drawing")];
    VariableFontFixedOnly = "D-VARIABLE-FONT-FIXED-ONLY", Sometimes,
        "{stmt} is in {place}; {rule}, and {font} is variable",
        "draw it in a fixed font: font {fixed} fixed",
        [("stmt", "text \"LIVES\" at (1, 16)"), ("place", "hud bottom 2's rows"), ("rule", "HUD text takes a fixed font"), ("font", "talk"),
         ("fixed", "digits")];
    SpeedFixedFont = "D-SPEED-FIXED-FONT", Always,
        "{stmt} has speed {speed}, but it draws in fixed font {font}, which draws at once",
        "drop speed {speed}, or draw the text in a variable font",
        [("stmt", "text \"PAUSE\" at (7, 8)"), ("speed", "2"), ("font", "digits")];
    UnknownDecomposed = "D-UNKNOWN-DECOMPOSED", Never,
        "{string} holds {base} followed by {mark}, a combining mark the composition table does not join to {base}",
        "write the composed character, or draw the cluster as a named glyph and write it by its name",
        [("string", "\"Cafe…\""), ("base", "e"), ("mark", "U+0331")];
    BuiltinReadonly = "D-BUILTIN-READONLY", Never,
        "{place} is read-only; the runtime sets it",
        "read {place} instead; a value the program sets belongs in a var of its own",
        [("place", "lead.pending")];
    RegisterWriteOnly = "D-REGISTER-WRITE-ONLY", Never,
        "{place} reads back $FF",
        "keep the value you wrote in a var of its own",
        [("place", "reg.nr13")];
    PartNameTaken = "D-PART-NAME-TAKEN", Never,
        "part {part} of sprite {sprite} has the name of {other}",
        "rename the part",
        [("part", "sing"), ("sprite", "lead"), ("other", "its frame sing")],
        also "{kind} pending of sprite {sprite} has the name of its built-in pending, which a sprite with parts has",
        [("kind", "frame"), ("sprite", "lead")];
    PartShift = "D-PART-SHIFT", Never,
        "{shift} is refused: {why}",
        "{fix}",
        [("shift", "shift who.froggy of part who"), ("why", "part who is sprite lead's first, whose sheet is the sprite's own"), ("fix", "put the shift on a later part, or delete it")];
    CountRange = "D-COUNT-RANGE", Sometimes,
        "{form} {value} is out of range: it counts ticks from {min} to {max}",
        "write a count from {min} to {max}",
        [("form", "seamless fade"), ("value", "0"), ("min", "1"), ("max", "255")];
    MemberTwice = "D-MEMBER-TWICE", Sometimes,
        "{member} is named twice in {owner}",
        "delete one, or rename it",
        [("member", "bare"), ("owner", "part hat of sprite lead")];
    VoiceUnknown = "D-VOICE-UNKNOWN", Sometimes,
        "voices {name} in scene {scene} names no voice; {target} has {voices}",
        "name a voice listed, or write voices all",
        [("name", "pulse3"), ("scene", "Stage"), ("target", "dmg"), ("voices", "pulse1, pulse2, wave and noise")];
    VoicesUndeclared = "D-VOICES-UNDECLARED", Sometimes,
        "the program calls {call}, but no scene declares the voices it plays",
        "declare them in each scene that plays them: voices pulse1, pulse2 (or voices all)",
        [("call", "sound.pulse")];
    VoiceNotOwned = "D-VOICE-NOT-OWNED", Never,
        "scene {scene} does not own {voice}, which {call} plays",
        "add {voice} to {scene}'s voices, or make the call only in a scene that declares it",
        [("scene", "Title"), ("voice", "pulse2"), ("call", "sound.pulse")];
    UnionEquality = "D-UNION-EQUALITY", Sometimes,
        "{expr} compares union {ty} with {op}; a union is tested with is or match",
        "write {test}, or match on {subject} to read its payload",
        [("expr", "a == .Idle"), ("ty", "Act"), ("op", "=="), ("test", "a is .Idle"), ("subject", "a")],
        also "{expr} compares record {record}, whose field {field} holds union {ty}, with {op}; a union is tested with is or match",
        [("expr", "p == q"), ("record", "R"), ("field", "m"), ("ty", "M"), ("op", "=="), ("test", "p.m is .On"), ("subject", "p.m")];
    TextEquality = "D-TEXT-EQUALITY", Never,
        "{expr} compares text with {op}; a text is shown, not compared",
        "compare what the text stands for instead: keep it in a number or an enum",
        [("expr", "t == \"YES\""), ("op", "==")],
        also "{expr} compares record {record}, whose field {field} holds text, with {op}; a text is shown, not compared",
        [("expr", "p == q"), ("record", "M"), ("field", "name"), ("op", "==")],
        also "{decl} pattern {pattern} compares text as == does; a text is shown, not compared",
        [("decl", "match"), ("pattern", "\"YES\"")];
    TestOnly = "D-TEST-ONLY", Never,
        "{name} is read only in a test block",
        "move the expect into a test, or keep the value in a var the test reads",
        [("name", "scroll_x_at")];
    TablePayloadUnion = "D-TABLE-PAYLOAD-UNION", Never,
        "column {column} of table {table} is {ty}, a union with a payload, which a table may not hold",
        "keep the variant in an enum column and its payload in columns of their own",
        [("column", "act"), ("table", "foes"), ("ty", "Action")];
    SettingTwice = "D-SETTING-TWICE", Sometimes,
        "scene {scene} has a second {setting} line; the first is at :{line}",
        "merge them into one {setting} line",
        [("scene", "Stage"), ("setting", "voices"), ("line", "12")];
    TypeAsValue = "D-TYPE-AS-VALUE", Never,
        "{name} is the {kind} {name}, a type, not a value",
        "write one of its {what}, {example}",
        [("name", "Mood"), ("kind", "enum"), ("what", "members"), ("example", "Mood.calm")],
        also "{name} is the enum of part {part}, a type, not a value",
        [("name", "lead.Hat"), ("part", "hat"), ("what", "variants"), ("example", "lead.Hat.bare")];
    SramSize = "D-SRAM-SIZE", Sometimes,
        "sram: {value} is no size a {target} cartridge offers",
        "write {sizes}",
        [("value", "8000"), ("target", "dmg"), ("sizes", "sram: 8192 (8 KiB) or sram: 32768 (32 KiB)")];
    RomLayout = "D-ROM-LAYOUT", Never,
        "rom: {value} is no layout a {target} cartridge offers",
        "write rom: 32k for 32 KB with no mapper, or leave rom: out for MBC5",
        [("value", "64k"), ("target", "dmg")];
    NoSaveRam = "D-NO-SAVE-RAM", Always,
        "var {name} is saved, but a rom: 32k cartridge has no save RAM",
        "delete rom: 32k to build for MBC5, which can carry save RAM, or save nothing",
        [("name", "best")],
        also "sram: {value} asks for save RAM, which a rom: 32k cartridge has none of",
        [("value", "8192")],
        also "{call} reads or writes save RAM, which a rom: 32k cartridge has none of",
        [("call", "save(0)")],
        also "canvas {name} is saved, but a rom: 32k cartridge has no save RAM",
        [("name", "pad")];
    SaveNeedsSram = "D-SAVE-NEEDS-SRAM", Sometimes,
        "game {game} saves at {at} but declares no sram:",
        "declare save RAM in a game block: sram: 8192 for 8 KiB, or 32768",
        [("game", "Demo"), ("at", ":12")],
        also "the program saves here but declares no game with sram:",
        [];
    MapOption = "D-MAP-OPTION", Never,
        "map {map} {problem}",
        "{fix}",
        [("map", "level"), ("problem", "declares both ram and edits 64"),
         ("fix", "keep one: ram keeps every cell in RAM, edits 64 logs up to 64 changes to a ROM map")];
    MapRowWidth = "D-MAP-ROW-WIDTH", Never,
        "map {map} row {row} is {cells} wide, and the map's width is {width}",
        "write {width} in row {row}, as every row of a map is one width",
        [("map", "level"), ("row", "2"), ("cells", "1 cell"), ("width", "2 cells")];
    MapCellCharacter = "D-MAP-CELL-CHARACTER", Never,
        "map {map} row {row} column {col} is {ch}, which the legend does not name",
        "add {ch} to the legend, or write a character it names",
        [("map", "level"), ("row", "2"), ("col", "2"), ("ch", "@")];
    MapNoTileset = "D-MAP-NO-TILESET", Never,
        "map {map} has no known tileset: {why}",
        "{fix}",
        [("map", "stage1"), ("why", "no tileset declares floor, its legend's first kind"),
         ("fix", "declare a tileset of the legend's kinds, tiles NAME (floor), and write tiles NAME in the map's options")];
    LegendNoTile = "D-LEGEND-NO-TILE", Never,
        "legend entry {ch} of map {map} names no tile kind, so no part says what its cells show",
        "name the tile under it: {entry}",
        [("ch", "'@'"), ("map", "room1"), ("entry", "'@': floor spawn Hero")];
    LegendSpawnSingle = "D-LEGEND-SPAWN-SINGLE", Always,
        "legend entry {ch} of map {map} spawns {kind} on {cells} cells, but {kind} with no pool is one actor, so only one cell would make it",
        "declare a pool, pool {pool}: {kind}[{cells}], and spawn into it: spawn {kind} in {pool}",
        [("ch", "'@'"), ("map", "field"), ("kind", "Dot"), ("cells", "11"), ("pool", "dots")];
    AnimNoEvery = "D-ANIM-NO-EVERY", Always,
        "animation {anim} of sprite {sprite} has no every, and an animation has no default rate",
        "give it a rate: {anim}: [{frames}] every 8, the ticks each frame shows",
        [("anim", "run"), ("sprite", "hero"), ("frames", "run1, run2")];
    TypeHoldsItself = "D-TYPE-HOLDS-ITSELF", Never,
        "{decl} holds itself via {via}, so it has no size",
        "hold an index into an array of them, or an actor reference, instead",
        [("decl", "record Q"), ("via", "Q.r")];
    TypeTooBig = "D-TYPE-TOO-BIG", Never,
        "a value of {decl} takes at least {bytes} bytes, more than the {ram} bytes of {target}'s work RAM",
        "shorten its arrays until it fits in {ram} bytes, or keep data that never changes in a table",
        [("decl", "record Level"), ("bytes", "8193"), ("ram", "8192"), ("target", "dmg")];
    IndexOfEmpty = "D-INDEX-OF-EMPTY", Never,
        "{ty} has no value: {owner} has no {what}",
        "add {what} to {owner}, or use a plain u8 instead",
        [("ty", "tb.Index"), ("owner", "table tb"), ("what", "rows")];
    SavedReference = "D-SAVED-REFERENCE", Never,
        "{place}: a saved var cannot hold an actor reference, which always reads none",
        "save what identifies the actor instead: an index, or a field of its kind",
        [("place", "var target: Ball?")];
    SavedTagClash = "D-SAVED-TAG-CLASH", Never,
        "saved var {name} has the save tag of {other} at {at} ({tag}), so a restore cannot tell them apart",
        "rename {name} or {other}: a saved var's tag comes from its name and its type, a saved canvas's from its name and its size",
        [("name", "v401"), ("other", "v328"), ("at", ":1"), ("tag", "0xEA70")],
        also "saved canvas {name} has the save tag of {other} at {at} ({tag}), so a restore cannot tell them apart",
        [("name", "calm"), ("other", "caey"), ("at", ":1"), ("tag", "0x33CF")];
    SaveSlots = "D-SAVE-SLOTS", Never,
        "save_slots: {slots} leaves each slot {stride} bytes, fewer than the {need} the saved vars take",
        "write save_slots as 1 to {most}, or save fewer or smaller vars",
        [("slots", "255"), ("stride", "30"), ("need", "46"), ("most", "170")],
        also "save_slots: {value} is no slot count from 1 to 255",
        [("value", "0"), ("most", "255")],
        also "save_slots: {slots} leaves each slot {stride} bytes, fewer than the {need} the saved vars and canvases take",
        [("slots", "4"), ("stride", "2044"), ("need", "2194"), ("most", "3")],
        also "the saved vars and canvases take {need} bytes; with no save_slots, one slot of the save RAM holds {stride}",
        [("need", "8306"), ("stride", "8182"), ("most", "0")];
    Title = "D-TITLE", Never,
        "title: {value} is {count} characters; the cartridge header holds 15",
        "write at most 15 printable ASCII characters in quotes, or leave title: out for the game's name",
        [("value", "\"The Quest Begins\""), ("count", "16")],
        also "title: {value} holds {held}, which is not printable ASCII",
        [("value", "\"Café\""), ("held", "é")],
        also "title: {value} is not a string in quotes",
        [("value", "QUEST")];
    CheckerGap = "D-CHECKER-GAP", Never,
        "the checker cannot type this yet: {what}",
        "write it another way for now: this is a gap in ldh check, not a rule of the language",
        [("what", "a range outside a for loop")];

    InexactLiteral = "W-INEXACT-LITERAL", Always,
        "{literal} is not exact in {ty}; using {value} ({num}/256); neighbor {neighbor} ({neighbor_num}/256)",
        "write {value}, the value it stores (ldh fix writes it), or the neighbor if that is what you meant",
        [("literal", "0.05"), ("ty", "fx"), ("value", "0.05078125"), ("num", "13"),
         ("neighbor", "0.046875"), ("neighbor_num", "12")],
        also "{literal} is not exact in {ty}; using {value} ({num}/256), the {end} {ty}",
        [("literal", "127.998"), ("ty", "fx"), ("value", "127.99609375"), ("num", "32767"),
         ("end", "largest")];
    ShiftSignedDivide = "W-SHIFT-SIGNED-DIVIDE", Never,
        "{expr} shifts a signed {ty} and feeds arithmetic; it floors (-1 >> {n} is -1) where {quotient} truncates (0)",
        "write {quotient} to truncate, or move the shift into a fn whose whole body it is, the spelling of floor division",
        [("expr", "dx >> 3"), ("ty", "i16"), ("n", "3"), ("quotient", "dx / 8")];
    TextOverflows = "W-TEXT-OVERFLOWS", Never,
        "this template can show {max} glyphs ({why}); a text shows at most {limit}",
        "shorten the literal parts or the longest text a hole can take, or keep a text from feeding on itself",
        [("max", "133"), ("why", "name up to 130"), ("limit", "128")],
        also "this template has no bound: {name} can grow without end, a text that feeds on itself; a text shows at most {limit}",
        [("name", "t"), ("limit", "128")];
    TextWraps = "W-TEXT-WRAPS", Never,
        "{form}'s line is {glyphs} glyphs; in a fixed font a box row holds {room}, so it wraps after \"{first}\" (glyph {at})",
        "keep the line {room} glyphs or shorter, or test one row of the wrap",
        [("form", "say"), ("glyphs", "19"), ("room", "18"), ("first", "The woods are"), ("at", "13")];
    ChoiceWidth = "W-CHOICE-WIDTH", Never,
        "{form} item {label} has a hole, so whether it ends by a box row's last column, {last}, is not known",
        "write the label as a literal, or keep it short enough to fit",
        [("form", "menu"), ("label", "\"BUY {t}\""), ("last", "19")];
    IndexUnchecked = "W-INDEX-UNCHECKED", Never,
        "{array}[{index}]: {index} is a u16, and the ROM does not check it against the {len} entries of {array}",
        "index with {array}.Index ({index} as {array}.Index, interpreter-checked), or a u8 known to be in range",
        [("array", "tiles"), ("index", "i"), ("len", "64")];
    OamOversubscribed = "W-OAM-OVERSUBSCRIBED", Always,
        "scene {scene} can show {count} objects at once ({sum}); OAM holds 40",
        "shrink a pool, or declare sprites cycle in the scene so the excess takes turns",
        [("scene", "Stage"), ("count", "48"), ("sum", "pool shots 16 × 1, pool foes 12 × 2, Ship 8")];
    CycleKeepLine = "W-CYCLE-KEEP-LINE", Never,
        "scene {scene} keeps {count} objects ({sum}); a line shows 10, so a kept sprite can still drop out",
        "keep 10 objects or fewer to guarantee they never flicker",
        [("scene", "Stage"), ("count", "12"), ("sum", "Ship 2, Boss 8, Option 2")];
    RawRegister = "W-RAW-REGISTER", Never,
        "reg.{reg} is written at :{line} outside a raster band or asm; the raster schedule may overwrite it",
        "declare a band, raster NAME {target} { … }, or move the write into asm",
        [("reg", "scx"), ("line", "40"), ("target", "scroll.x")];
    Unreachable = "W-UNREACHABLE", Always,
        "{stmt} at :{line} follows {exit} at :{exit_line} in the same block and never runs",
        "delete it, or move it before the {exit_kw}",
        [("stmt", "play coin"), ("line", "14"), ("exit", "goto Title"), ("exit_line", "13"), ("exit_kw", "goto")];
    PaletteColorsMerge = "W-PALETTE-COLORS-MERGE", Never,
        "palette {palette}: {a} and {b} are one color in RGB555, which keeps each channel's top 5 bits",
        "make the two colors differ in some channel's top 5 bits, or drop one",
        [("palette", "sea"), ("a", "#10a810"), ("b", "#13af14")],
        also "palette {palette}: {a} and {b} both build shade {shade}, which shade {pin} pins",
        [("palette", "p"), ("a", "lightgray"), ("b", "#aaaaaa"), ("shade", "1"), ("pin", "#aaaaaa")];
    PaletteNameBuiltin = "W-PALETTE-NAME-BUILTIN", Never,
        "palette {name} spells the built-in {lower}",
        "rename it to a name that is no built-in",
        [("name", "Bg"), ("lower", "bg")];
    SceneInheritsScreen = "W-SCENE-INHERITS-SCREEN", Never,
        "scene {scene} has no map and writes no background in its first tick, so it shows what the previous scene left",
        "declare its map, draw in its first tick, or clear(bg) if a blank screen is meant",
        [("scene", "Pause")];
    SeamlessLag = "W-SEAMLESS-LAG", Never,
        "goto {scene} seamless at :{line} costs {cost} M-cycles to change scenes, more than a frame (17,556): the screen holds for {frames} frames",
        "drop seamless (the change then runs with the display off), or shrink {scene}'s initialization",
        [("scene", "Level"), ("line", "41"), ("cost", "19,800"), ("frames", "2")];
    SeamlessMayExceed = "W-SEAMLESS-MAY-EXCEED", Never,
        "goto {scene} seamless at :{line} fits a frame alone ({alone} M) but may not with the rest of its tick (upper bound {bound} M)",
        "check with ldh measure, or drop seamless",
        [("scene", "Shop"), ("line", "88"), ("alone", "6,200"), ("bound", "21,900")];
    SeamlessStreams = "W-SEAMLESS-STREAMS", Never,
        "goto {scene} seamless at :{line} streams {tiles} tiles over {ticks} ticks in view of the old screen",
        "add fade N: goto {scene} seamless fade 4",
        [("scene", "Options"), ("line", "88"), ("tiles", "150"), ("ticks", "22")];
    PartClipped = "W-PART-CLIPPED", Never,
        "part {part} of sprite {sprite}: {pixels} pixels of {variant} are shifted outside the {size} frame in {frame} under {look}, and dropped",
        "shrink the shift, or redraw {variant} inside the margin the shift leaves",
        [("part", "hat"), ("sprite", "lead"), ("pixels", "12"), ("variant", "quarter"), ("size", "32x32"), ("frame", "sing"), ("look", "who.froggy")];
    PartsShared = "W-PARTS-SHARED", Never,
        "scene {scene} can hold two actors showing sprite {sprite}, which has parts: both show one look",
        "give each actor its own sprite, or drop the parts",
        [("scene", "Stage"), ("sprite", "lead")];
    SongSetsMix = "W-SONG-SETS-MIX", Never,
        "scene {scene} declares voices and plays song {song}, whose effect {effect} rewrites the {setting} that std.sound sets",
        "remove effects 5 and 8 from {song}, or leave the mix to the song in this scene",
        [("scene", "Stage"), ("song", "theme"), ("effect", "5"), ("setting", "master volume")];
    TaskCopiesArg = "W-TASK-COPIES-ARG", Never,
        "task {task} copies {param}: {ty}, {bytes} bytes, at each call",
        "pass an actor that holds it, or call a proc from a loop",
        [("task", "spiral"), ("param", "path"), ("ty", "Path"), ("bytes", "24")];
    TickOverran = "W-TICK-OVERRAN", Never,
        "ldh measure: scene {scene}, tick {tick} took {cost} M-cycles, over the frame (17,556); the previous frame showed twice",
        "see the tick's top routines in the report",
        [("scene", "Level"), ("tick", "412"), ("cost", "18,940")];
    CameraClamped = "W-CAMERA-CLAMPED", Never,
        "camera.{axis} = {value} is outside 0 to {max} in scene {scene}, so the camera holds at {held}",
        "keep camera.{axis} within 0 to {max}, or ignore this where the hold is meant",
        [("axis", "x"), ("value", "300"), ("max", "96"), ("scene", "Stage"), ("held", "96")];
    FontComposedOverlap = "W-FONT-COMPOSED-OVERLAP", Never,
        "{glyph} in font {font} is composed from {base} and {mark}, and gbcli reports: {gbcli}",
        "draw {glyph} by hand in {file} (gbcli font edit)",
        [("glyph", "É"), ("font", "talk"), ("base", "E"), ("mark", "U+0301"),
         ("gbcli", "the acute overlaps E at row 1"), ("file", "assets/fonts/talk.yaff")];
    BuildRefuses = "W-BUILD-REFUSES", Never,
        "ldh build does not lower {what} yet, so it refuses this game; the interpreter runs it",
        "write it another way before ldh build; ldh run runs the game on the interpreter meanwhile",
        [("what", "a saved var holding an array of text")],
        also "ldh build refuses this game: {why}",
        [("why", "internal lowering error: no slot group")];
    KindNeverSpawned = "W-KIND-NEVER-SPAWNED", Never,
        "no scene can spawn actor {kind} (in its code, through an actor it spawns, or by its map's legend), so its code never runs",
        "spawn {kind} from a scene, or delete it",
        [("kind", "Shot")],
        also "actor {kind} never runs: the program has no scene to spawn it",
        [("kind", "Shot")];
    VarNeverMutated = "L-VAR-NEVER-MUTATED", Always,
        "var {name} is never written after its initializer",
        "declare it with let (ldh fix rewrites it)",
        [("name", "x")];
    CounterWrap = "L-COUNTER-WRAP", Always,
        "{field} -= 1 in {handler} can wrap {ty} {field} past 0 while {trigger} is waiting",
        "guard it, if {field} > 0 { {field} -= 1 }, or saturate with {field} -|= 1",
        [("field", "hp"), ("handler", "handler on hit Shot"), ("ty", "u8"), ("trigger", "when hp == 0")];
    KillAfterAwait = "L-KILL-AFTER-AWAIT", Never,
        "kill at :{line} follows await {call} in handler {handler}; the trigger keeps firing while it waits",
        "kill first and spawn the explosion as its own actor, or set a dying field the handler's guard tests",
        [("line", "157"), ("call", "explode()"), ("handler", "when hp == 0")];
    HandlerWaits = "L-HANDLER-WAITS", Never,
        "handler {handler} waits ({wait} at :{line}); hits during the wait are dropped",
        "set a timer field in the handler and wait in the script, so the handler returns at once",
        [("handler", "on hit Slime"), ("wait", "wait 30"), ("line", "63")];
    HitEdgeWantsLevel = "L-HIT-EDGE-WANTS-LEVEL", Never,
        "on hit {kind} changes {field} with no guard; on hit fires in every tick the pair overlaps, so one touch changes {field} in each of its ticks",
        "guard the handler with a timer field it sets, on hit {kind} when {timer} == 0, or kill one of the pair so the touch ends",
        [("kind", "Spike"), ("field", "hp"), ("timer", "invuln")];
    EveryAwaitCadence = "L-EVERY-AWAIT-CADENCE", Never,
        "every {n} { await {call} } at :{line}: {task} waits {m}, and the period stays {n}, not {sum}",
        "if {sum} is meant, write loop { await {call}; wait {n} }",
        [("n", "30"), ("call", "blink()"), ("line", "162"), ("task", "blink"), ("m", "8"), ("sum", "38")];
    SfxVoiceOwned = "L-SFX-VOICE-OWNED", Never,
        "play {sfx} in scene {scene} strikes {voice}, which {scene} declares in voices: the strike is dropped",
        "play an effect on a voice the scene leaves to the music, or drop {voice} from voices",
        [("sfx", "coin"), ("scene", "Stage"), ("voice", "pulse2")];
    LinkNotFirst = "L-LINK-NOT-FIRST", Never,
        "link in handler {handler} is not {owner}'s first handler; link exchanges once per tick, in handler order",
        "move the link call into the owner's first handler",
        [("handler", "on press a"), ("owner", "actor Board")];
    VarResetInScene = "L-VAR-RESET-IN-SCENE", Sometimes,
        "var {name} is set at scene {scene}'s start and read only in {scene}",
        "make it a field of scene {scene}, which starts at its default each time {scene} does; a proc that reads it needs it top-level",
        [("name", "combo"), ("scene", "Play")];
    WaitInLoopNoGuard = "L-WAIT-IN-LOOP-NO-GUARD", Always,
        "{wait} in {owner}'s loop at :{line} counts on while task {task} suspends {set}, a set that leaves {name} out",
        "add {name} to the suspended set, or use suspend others",
        [("wait", "wait 90"), ("owner", "actor OldMan"), ("line", "22"), ("task", "shop"),
         ("set", "walkers, shots"), ("name", "OldMan")];
    SpawnOrderDependence = "L-SPAWN-ORDER-DEPENDENCE", Never,
        "{a} and {b} read each other's pos in {phase}; which sees the other's new value depends on kind order",
        "read the other's pos in only one of them, or move the shared step into the scene's script",
        [("a", "Lift"), ("b", "Hero"), ("phase", "every frame")];
    DivideInLoop = "L-DIVIDE-IN-LOOP", Never,
        "{expr} in every frame at :{line} divides by a non-constant, a software loop on the SM83, every tick",
        "divide by a constant power of two, which an unsigned value does by shifting, or compute it only when {divisor} changes",
        [("expr", "score / rate"), ("line", "88"), ("divisor", "rate")],
        also "{expr} in a loop at :{line} divides by a non-constant, a software loop on the SM83, every round",
        [("expr", "n % d"), ("line", "40"), ("divisor", "d")];
    WaitUntilSpin = "L-WAIT-UNTIL-SPIN", Never,
        "wait until {cond} at :{line} reads only buttons, which hold all tick, so once it holds the loop around it never leaves the tick",
        "end the loop's body with yield, so it comes round once a tick",
        [("cond", "pressed.a"), ("line", "5")];
    SharedCursor = "L-SHARED-CURSOR", Never,
        "menu results at :{a} and :{b} are both assigned to field {field}",
        "give each menu its own field (pick_action, pick_target)",
        [("a", "133"), ("b", "140"), ("field", "choice")];
    SaveWithoutHas = "L-SAVE-WITHOUT-HAS", Sometimes,
        "restore({slot}) in scene {scene} at :{line} is not guarded by has_save({slot})",
        "test has_save({slot}) first, or check restore's bool result",
        [("slot", "0"), ("scene", "Title"), ("line", "274")];
    TextOnBgScrolling = "L-TEXT-ON-BG-SCROLLING", Sometimes,
        "{stmt} on bg in scene {scene}, whose camera moves; the text scrolls away",
        "draw it with on fixed in a row scene {scene} declares, such as row {row}",
        [("stmt", "text \"PAUSE\" at (7, 8)"), ("scene", "Stage"), ("row", "16")];
    HardcodedMap = "L-HARDCODED-MAP", Never,
        "{owner} passes map {map} at :{line}, where its scene's current map is meant",
        "take the map as a parameter, and pass map from the scene",
        [("owner", "actor Walker"), ("map", "level1"), ("line", "153")];
    LongFile = "L-LONG-FILE", Never,
        "{file} is {lines} lines; a module stays under 400",
        "move part of it into another .ldh in the same folder: a folder is one program, with no use line",
        [("file", "battle.ldh"), ("lines", "512")];
    Unused = "L-UNUSED", Sometimes,
        "{what} is never read",
        "delete it, or use it",
        [("what", "field combo of actor Hero")];
    WordWiderThanBox = "L-WORD-WIDER-THAN-BOX", Never,
        "say at :{line}: the word {word} is {width} px wide and the box {room}; it breaks after the last glyph that fits",
        "shorten the word, or add a hyphen where it may break",
        [("line", "30"), ("word", "Llanfairpwllgwyngyll"), ("width", "160"), ("room", "144")];
    ShadowsFrame = "L-SHADOWS-FRAME", Never,
        "{name} in actor {actor} names {what}, which hides {look} {name} of sprite {sprite}",
        "rename one of the two, or write the {look} as {sprite}.{name}",
        [("name", "dead"), ("actor", "Hero"), ("what", "its field"), ("look", "frame"), ("sprite", "hero")];
    NoneTest = "L-NONE-TEST", Sometimes,
        "if {name} != none tests {name} and leaves it optional",
        "unwrap it where you test it: if let {name} { … }, or guard let {name} else { … } (ldh fix rewrites it)",
        [("name", "b")],
        also "if {name} == none { … } tests {name} and leaves it optional",
        [("name", "b")];
}
