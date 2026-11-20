//! The formatter over every program the repository holds: it is idempotent
//! on each (criterion sMg), it reaches every construct of the grammar, and
//! the example games are already canonical (criterion Lgp).

use std::collections::BTreeSet;
use std::path::PathBuf;

use ldh_fmt::{FmtError, format};
use ldh_syntax::{NodeKind, SyntaxNode};

use crate::support::{EXAMPLE_GAMES, ldh_files, root};

/// Every program the formatter is held to: the frozen parse fixtures, the
/// interpreter's programs, the S4 corpus, the standard library and the
/// example games.
fn corpus() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for dir in [
        "fixtures/parse/s4",
        "fixtures/parse/design",
        "fixtures/parse/checker",
        "fixtures/programs",
        "spikes/s4",
        "crates/ldh-std/std",
    ] {
        out.extend(ldh_files(dir));
    }
    out.extend(EXAMPLE_GAMES.iter().map(|g| root().join(g)));
    out
}

fn read(path: &PathBuf) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn formatting_is_idempotent_on_every_program() {
    let mut failures = Vec::new();
    let mut count = 0;
    for path in corpus() {
        let src = read(&path);
        let name = path.display().to_string();
        match format(&name, &src) {
            Ok(once) => match format(&name, &once) {
                Ok(twice) if twice == once => count += 1,
                Ok(twice) => failures.push(format!(
                    "{name}: not idempotent\n{}",
                    first_diff(&once, &twice)
                )),
                Err(e) => failures.push(format!("{name}: its own output refused: {e:?}")),
            },
            Err(FmtError::Internal(why)) => failures.push(format!("{name}: internal: {why}")),
            Err(FmtError::Diagnostics(d)) => failures.push(format!("{name}: refused: {d:?}")),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
    assert!(count > 300, "only {count} programs");
}

#[test]
fn the_example_games_are_canonical() {
    for game in EXAMPLE_GAMES {
        let src = read(&root().join(game));
        let out = format(game, &src).unwrap_or_else(|e| panic!("{game}: {e:?}"));
        assert!(
            out == src,
            "{game} is not canonical\n{}",
            first_diff(&src, &out)
        );
    }
}

/// Where two texts first differ, by line.
fn first_diff(a: &str, b: &str) -> String {
    for (i, (x, y)) in a.lines().zip(b.lines()).enumerate() {
        if x != y {
            return format!("line {}:\n  - {x}\n  + {y}", i + 1);
        }
    }
    format!(
        "lengths differ: {} and {} lines",
        a.lines().count(),
        b.lines().count()
    )
}

/// The kind's place in [`ALL_KINDS`]; the match is exhaustive, so a new
/// kind does not compile until it is listed and the corpus reaches it.
fn index(kind: NodeKind) -> usize {
    use NodeKind::*;
    match kind {
        SourceFile => 0,
        Error => 1,
        Game => 2,
        Use => 3,
        Path => 4,
        Const => 5,
        Var => 6,
        Rng => 7,
        Enum => 8,
        Union => 9,
        Variant => 10,
        Record => 11,
        Protocol => 12,
        ProtoField => 13,
        Params => 14,
        Param => 15,
        Table => 16,
        Row => 17,
        Cell => 18,
        Map => 19,
        MapOpt => 20,
        LegendEntry => 21,
        Sprite => 22,
        SpriteOverride => 23,
        SpritePart => 24,
        Anims => 25,
        AnimDef => 26,
        Tiles => 27,
        Animtiles => 28,
        Animframes => 29,
        Picture => 30,
        Font => 31,
        Sfx => 32,
        SfxTone => 33,
        Song => 34,
        Palette => 35,
        Tilepal => 36,
        Tileprops => 37,
        Prop => 38,
        Fn => 39,
        Proc => 40,
        Task => 41,
        AsmItem => 42,
        AsmParams => 43,
        AsmParam => 44,
        AsmBody => 45,
        Effect => 46,
        Actor => 47,
        Conforms => 48,
        Scene => 49,
        OwnerBody => 50,
        MapDecl => 51,
        HudDecl => 52,
        HudOverlay => 53,
        MessagesDecl => 54,
        SpritesDecl => 55,
        VoicesDecl => 56,
        RasterDecl => 57,
        Field => 58,
        Pool => 59,
        StartItem => 60,
        Handler => 61,
        Trigger => 62,
        Raster => 63,
        Event => 64,
        Band => 65,
        Test => 66,
        TestBlock => 67,
        TestStmt => 68,
        Block => 69,
        LetStmt => 70,
        VarStmt => 71,
        Assign => 72,
        CallStmt => 73,
        IfStmt => 74,
        IfLet => 75,
        GuardStmt => 76,
        LetClause => 77,
        UnwrapClause => 78,
        MatchStmt => 79,
        Arm => 80,
        WhileStmt => 81,
        LoopStmt => 82,
        RepeatStmt => 83,
        ForStmt => 84,
        BreakStmt => 85,
        ContinueStmt => 86,
        ReturnStmt => 87,
        SpawnStmt => 88,
        KillStmt => 89,
        GotoStmt => 90,
        EmitStmt => 91,
        PlayStmt => 92,
        MusicStmt => 93,
        AnimStmt => 94,
        TextStmt => 95,
        Speed => 96,
        AwaitStmt => 97,
        WaitStmt => 98,
        YieldStmt => 99,
        RaceStmt => 100,
        ParStmt => 101,
        SuspendStmt => 102,
        CutStmt => 103,
        AllowStmt => 104,
        WaitExpr => 105,
        MenuSrc => 106,
        MenuOpt => 107,
        Pattern => 108,
        Place => 109,
        BinExpr => 110,
        UnaryExpr => 111,
        CastExpr => 112,
        IsExpr => 113,
        FieldExpr => 114,
        OptFieldExpr => 115,
        CoalesceExpr => 116,
        MapOf => 117,
        IndexExpr => 118,
        CallExpr => 119,
        SceneMap => 120,
        ImplicitMember => 121,
        Literal => 122,
        Hole => 123,
        NameRef => 124,
        ParenExpr => 125,
        TupleExpr => 126,
        ListExpr => 127,
        ArrayRule => 128,
        IfExpr => 129,
        SpawnExpr => 130,
        AwaitExpr => 131,
        Args => 132,
        Arg => 133,
        FieldInit => 134,
        Kilobytes => 135,
        Type => 136,
    }
}

const KIND_COUNT: usize = 137;

fn kinds(node: &SyntaxNode, seen: &mut BTreeSet<usize>) {
    for n in node.descendants() {
        seen.insert(index(n.kind));
    }
}

/// Programs written for this test where the corpus lacks a construct.
const EXTRA: &[&str] =
    &["game G { target: dmg, edition: 1, rom: 32k }\nevent Scored(points: u8, at: v2)\n"];

#[test]
fn the_programs_formatted_reach_every_construct() {
    let mut seen = BTreeSet::new();
    for path in corpus() {
        let src = read(&path);
        kinds(ldh_syntax::parse("x.ldh", &src).root(), &mut seen);
    }
    for src in EXTRA {
        assert_eq!(
            &crate::support::fmt(src),
            src,
            "an extra program is not canonical"
        );
        kinds(ldh_syntax::parse("x.ldh", src).root(), &mut seen);
    }
    // An error node is what a program with a syntax error holds, and the
    // formatter refuses those.
    seen.insert(index(NodeKind::Error));
    let missing: Vec<usize> = (0..KIND_COUNT).filter(|i| !seen.contains(i)).collect();
    assert!(
        missing.is_empty(),
        "no program reaches the kinds at {missing:?}"
    );
}
