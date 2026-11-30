//! The music app (design part 05-kernel-sequencer ▸ What it looks like in
//! a program; leaf cCaLig) run end to end, from the frozen snapshot in
//! fixtures/band/ (fixtures/README.md ▸ band/): `music.ldh` there is 05's
//! program with its sprite sheets named for art/. Its
//! four scenes and Begin are `scenes.ldh`, one file because a scene's
//! declaration order is the ROM's (the folder is read sorted, so four files
//! named for their scenes would renumber them), and its test blocks are
//! `tests_*.ldh`, a file for each part of the app they exercise. It checks
//! clean, its test blocks pass, and a key script walks the four scenes
//! pressing every button each gives,
//! with the placement's tables given by the host as `ldh run` gives none
//! (question 475). The band view's notes were compared with spike S12's
//! ROM by `scripts/music_s12_compare.py`, retired with that ROM on
//! 2026-11-20 (05-kernel-sequencer ▸ It runs).

use ldh_interp::{
    Control, Interp, Placement, RunOptions, STEPS_PER_TICK, TestOptions, TestOutcome, TraceShape,
};
use ldh_ir::{Button, TraceRecord};

use crate::support::{check, parse_clean};

const SOURCE: &str = include_str!("../../../../fixtures/band/music.ldh");
const SCENES: &str = include_str!("../../../../fixtures/band/scenes.ldh");
const DRAW: &str = include_str!("../../../../fixtures/band/draw.ldh");
const UI: &str = include_str!("../../../../fixtures/band/ui.ldh");
const SCREENS: &str = include_str!("../../../../fixtures/band/screens.ldh");
const PICK: &str = include_str!("../../../../fixtures/band/pick.ldh");
const FLAIR: &str = include_str!("../../../../fixtures/band/flair.ldh");
const OPTS: &str = include_str!("../../../../fixtures/band/opts.ldh");
const TESTS_BAND: &str = include_str!("../../../../fixtures/band/tests_band.ldh");
const TESTS_NOTES: &str = include_str!("../../../../fixtures/band/tests_notes.ldh");
const TESTS_HELD: &str = include_str!("../../../../fixtures/band/tests_held.ldh");
const TESTS_DRUMS: &str = include_str!("../../../../fixtures/band/tests_drums.ldh");
const TESTS_CHOOSER: &str = include_str!("../../../../fixtures/band/tests_chooser.ldh");
const TESTS_FLAIR: &str = include_str!("../../../../fixtures/band/tests_flair.ldh");
const TESTS_OPTIONS: &str = include_str!("../../../../fixtures/band/tests_options.ldh");
const TESTS_VIEW: &str = include_str!("../../../../fixtures/band/tests_view.ldh");
const SPRITES: [&str; 4] = ["lead", "harmony", "bass", "drums"];

fn files() -> Vec<ldh_syntax::Parse> {
    [
        ("music.ldh", SOURCE),
        ("scenes.ldh", SCENES),
        ("draw.ldh", DRAW),
        ("ui.ldh", UI),
        ("screens.ldh", SCREENS),
        ("pick.ldh", PICK),
        ("flair.ldh", FLAIR),
        ("opts.ldh", OPTS),
        ("tests_band.ldh", TESTS_BAND),
        ("tests_notes.ldh", TESTS_NOTES),
        ("tests_held.ldh", TESTS_HELD),
        ("tests_drums.ldh", TESTS_DRUMS),
        ("tests_chooser.ldh", TESTS_CHOOSER),
        ("tests_flair.ldh", TESTS_FLAIR),
        ("tests_options.ldh", TESTS_OPTIONS),
        ("tests_view.ldh", TESTS_VIEW),
    ]
    .into_iter()
    .flat_map(|(name, source)| parse_clean(name, source))
    .collect()
}

/// The placement's tables as a host would give them. The parts' tiles are
/// the art's counts (three poses; two tiles for each video-memory slot a part draws
/// in, frames sharing a cell's slot where their base unit is the same for
/// every creature, 04 §7 ▸ Sprite parts, Revision 168: the most an
/// assignment streams, question 484 (a)). The stream sets are not given:
/// the interpreter reads them from the shared tile slots (ldh-ir
/// tile_slots.rs), which the cartridge's streams read too, and while the
/// four screens draw one tileset, as they do now, every change streams
/// none.
fn placement() -> Placement {
    let mut p = Placement::default();
    let parts = [(40, 24, 40), (40, 24, 40), (24, 4, 24), (24, 8, 24)];
    for (sprite, (who, hat, trick)) in SPRITES.iter().zip(parts) {
        for (part, n) in [("who", who), ("hat", hat), ("trick", trick)] {
            p.part_tiles.insert(((*sprite).into(), part.into()), n);
        }
        for scene in ["Stage", "Chooser", "Flair"] {
            p.holds.insert((scene.into(), (*sprite).into()));
        }
    }
    p
}

/// The program is 05's two blocks word for word: the first is music.ldh's
/// text from `use std.sound` on, and the second scenes.ldh's, so a change to
/// either file or its block shows here.
#[test]
fn the_program_is_05s_block() {
    let design = include_str!("../../../../project/design/05-kernel-sequencer.md");
    let section = design
        .split("## What it looks like in a program")
        .nth(1)
        .expect("05's section")
        .split("\n## ")
        .next()
        .expect("the section's own text");
    let blocks: Vec<&str> = section
        .split("```ldh\n")
        .skip(1)
        .map(|b| b.split("\n```").next().expect("a closed block"))
        .collect();
    assert_eq!(blocks.len(), 2, "the program's two files");
    let program = |source: &'static str| {
        source
            .split_once("use std.sound")
            .map(|(_, rest)| format!("use std.sound{rest}"))
            .unwrap()
    };
    assert_eq!(program(SOURCE).trim_end(), blocks[0].trim_end());
    assert_eq!(program(SCENES).trim_end(), blocks[1].trim_end());
}

/// `ldh check` gives the program no diagnostic at all.
#[test]
#[ignore = "pre-release: runs the music app"]
fn prerelease_the_app_checks_clean() {
    let files = files();
    let checked = check(&files);
    let all: Vec<String> = checked
        .diagnostics
        .iter()
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect();
    assert!(all.is_empty(), "{all:#?}");
    assert!(checked.runnable().is_some());
}

/// `ldh test` on the app: every test block passes.
#[test]
#[ignore = "pre-release: runs the music app"]
fn prerelease_its_test_blocks_pass() {
    let files = files();
    let checked = check(&files);
    let options = TestOptions {
        only: None,
        step_budget: STEPS_PER_TICK,
    };
    let run = ldh_interp::run_tests(&checked, &options, &mut || Control::Go).unwrap();
    let failed: Vec<_> = run
        .reports
        .iter()
        .filter(|r| r.outcome != TestOutcome::Passed)
        .map(|r| (r.name.clone(), r.outcome.clone()))
        .collect();
    assert!(failed.is_empty(), "{failed:#?}");
    assert_eq!(run.reports.len(), 79);
}

/// A player at the buttons: each press is one tick held and one let go.
struct Walk<'a> {
    interp: Interp<'a>,
    last: Option<TraceRecord>,
    scenes: Vec<String>,
}

impl<'a> Walk<'a> {
    fn new(checked: &'a ldh_check::Checked<'a>, placement: Option<Placement>) -> Self {
        let mut interp = Interp::new(checked).unwrap();
        interp.set_shape(TraceShape {
            stream: true,
            ..TraceShape::default()
        });
        if let Some(p) = placement {
            interp.set_placement(p);
        }
        Walk {
            interp,
            last: None,
            scenes: Vec::new(),
        }
    }

    fn step(&mut self, held: &[Button]) {
        let t = self.interp.ticks();
        self.interp
            .tick(held)
            .unwrap_or_else(|e| panic!("tick {t}: {e:?}"));
        let r = self.interp.record();
        if self.scenes.last() != Some(&r.scene) {
            self.scenes.push(r.scene.clone());
        }
        self.last = Some(r);
    }

    fn tick(&mut self, n: u32) {
        for _ in 0..n {
            self.step(&[]);
        }
    }

    fn press(&mut self, b: Button) {
        self.step(&[b]);
        self.step(&[]);
    }

    /// Ticks until no scene change is in progress: `loading` false and no
    /// fade, and no part's tiles waiting.
    fn settle(&mut self) -> u32 {
        for n in 1..=200 {
            self.step(&[]);
            let s = self.stream();
            if !s.loading && s.fade.is_none() && s.tiles == 0 {
                return n;
            }
        }
        panic!("the change did not settle in 200 ticks");
    }

    fn stream(&self) -> &ldh_ir::Stream {
        self.last.as_ref().unwrap().stream.as_ref().unwrap()
    }

    fn var(&self, name: &str) -> i64 {
        self.last.as_ref().unwrap().vars[name]
    }

    fn look(&self, sprite: &str, part: &str) -> String {
        let looks = &self.stream().sprites;
        looks[sprite].variants[part].clone()
    }

    /// The frame the actor of `kind` shows, as the trace gives it: its
    /// index in the sprite's frames.
    fn frame(&self, kind: &str) -> i64 {
        let r = self.last.as_ref().unwrap();
        let a = r.actors.iter().find(|a| a.kind == kind).expect(kind);
        a.fields["frame"]
    }

    fn pending(&self, sprite: &str) -> bool {
        self.stream().sprites[sprite].pending
    }

    fn scene(&self) -> &str {
        &self.last.as_ref().unwrap().scene
    }
}

/// Walks Stage, Chooser, Flair and Options and back with Select, presses
/// every button each scene gives, and leaves Chooser and Options by B (Chooser
/// by A too; B steps a choice back in Flair, which Select leaves), with no
/// stop of any kind.
fn walk(placement: Option<Placement>) {
    let placed = placement.is_some();
    let files = files();
    let checked = check(&files);
    let mut w = Walk::new(&checked, placement);
    w.settle();
    assert_eq!(w.scene(), "Stage");
    // Stage, the band view.
    w.press(Button::Down);
    assert_eq!(w.var("pick"), 1);
    w.press(Button::B);
    w.press(Button::A);
    w.press(Button::Down);
    w.press(Button::Down);
    assert_eq!(w.var("pick"), 3);
    w.press(Button::Down); // past the last row: the Play mark
    assert_eq!(w.var("play_mark"), 1);
    w.press(Button::Down); // and back to the first row
    assert_eq!(w.var("pick"), 0);
    w.press(Button::Right);
    assert_eq!(w.var("asked"), 2, "right while playing asks for pattern 2");
    w.press(Button::Left);
    assert_eq!(w.var("asked"), 1);
    // The creature view: a note played in, held, taken out; paused.
    w.press(Button::A);
    assert_eq!(w.var("close"), 1);
    w.press(Button::Up);
    w.press(Button::Down);
    w.press(Button::Down);
    assert_eq!(w.var("place"), 6);
    w.step(&[Button::A]);
    w.tick(1);
    w.step(&[Button::A, Button::B]);
    w.step(&[]);
    w.press(Button::Start);
    assert_eq!(w.var("clock.playing"), 0);
    w.press(Button::Right);
    w.press(Button::Left);
    w.press(Button::A);
    w.press(Button::B);
    w.press(Button::Start);
    assert_eq!(w.var("clock.playing"), 1);
    w.press(Button::Select);
    assert_eq!(w.var("close"), 0);
    // Chooser, the Band tab, its bar focused.
    w.press(Button::Select);
    w.settle();
    assert_eq!(w.scene(), "Chooser");
    assert_eq!(w.var("bar"), 1);
    assert_eq!(w.var("focus"), 0);
    // The bar's right and left switch tabs, and back.
    w.press(Button::Right);
    w.settle();
    assert_eq!(w.scene(), "Options");
    assert_eq!(w.var("bar"), 1);
    w.press(Button::Left);
    w.settle();
    assert_eq!(w.scene(), "Chooser");
    // Down enters the first row, up returns to the bar.
    w.press(Button::Down);
    assert_eq!(w.var("bar"), 0);
    assert_eq!(w.var("focus"), 0);
    w.press(Button::Up);
    assert_eq!(w.var("bar"), 1);
    w.press(Button::Down);
    w.press(Button::Right);
    assert_eq!(w.pending("lead"), placed, "the who part's tiles");
    w.settle();
    assert!(!w.pending("lead"));
    assert_eq!(w.look("lead", "who"), "sophia");
    w.press(Button::Left);
    w.settle();
    assert_eq!(w.look("lead", "who"), "froggy", "left steps back");
    w.press(Button::Right);
    w.settle();
    // A on a row opens Flair for that row.
    w.press(Button::A);
    w.settle();
    assert_eq!(w.scene(), "Flair");
    assert_eq!(w.var("bar"), 0);
    assert_eq!(w.var("focus"), 0);
    assert_eq!(w.var("pick"), 0);
    w.press(Button::Down);
    assert_eq!(w.var("focus"), 1);
    // A pulse row's trick is 32 tiles since frames share slots (04 §7 ▸
    // Sprite parts, Revision 168), which land within a press's two ticks,
    // so `pending` is read on the tick A is held.
    w.step(&[Button::A]);
    assert_eq!(w.pending("lead"), placed, "the trick part's tiles");
    w.step(&[]);
    w.settle();
    assert!(!w.pending("lead"));
    assert_eq!(w.look("lead", "trick"), "shades");
    w.press(Button::Left);
    w.settle();
    assert_eq!(w.look("lead", "trick"), "plain", "left steps back");
    w.press(Button::Right);
    w.settle();
    assert_eq!(w.look("lead", "trick"), "shades");
    // Up to the Back bar, Down back to the first row.
    w.press(Button::Up);
    assert_eq!(w.var("focus"), 0);
    w.press(Button::Up);
    assert_eq!(w.var("bar"), 1);
    w.press(Button::Down);
    assert_eq!(w.var("bar"), 0);
    assert_eq!(w.var("focus"), 0);
    // B returns to the Band tab, whose bar has the focus.
    w.press(Button::B);
    w.settle();
    assert_eq!(w.scene(), "Chooser");
    assert_eq!(w.var("bar"), 1);
    w.press(Button::B);
    w.settle();
    assert_eq!(w.scene(), "Stage");
    // Song, the other tab, from the Chooser's bar.
    w.press(Button::Select);
    w.settle();
    w.press(Button::Right);
    w.settle();
    assert_eq!(w.scene(), "Options");
    assert_eq!(w.var("bar"), 1);
    w.press(Button::Down);
    assert_eq!(w.var("bar"), 0);
    w.press(Button::Down);
    w.press(Button::Right);
    w.press(Button::Left);
    w.press(Button::Left);
    assert_eq!(w.var("piece.key.root"), 11);
    w.press(Button::Down);
    w.press(Button::Right);
    w.press(Button::Left);
    assert_eq!(w.var("piece.key.scale"), 0);
    w.press(Button::Down);
    w.press(Button::Right);
    w.press(Button::Left);
    w.press(Button::Left);
    assert_eq!(w.var("piece.tempo"), 5);
    w.press(Button::Up);
    w.press(Button::Up);
    w.press(Button::Up);
    assert_eq!(w.var("focus"), 0);
    w.press(Button::Right);
    assert_eq!(w.var("slot"), 1, "the next song slot, an empty one");
    assert_eq!(w.var("piece.key.root"), 0);
    w.press(Button::Left);
    assert_eq!(w.var("slot"), 0);
    assert_eq!(
        w.var("piece.key.root"),
        11,
        "slot 0 kept the song as it was left"
    );
    assert_eq!(w.var("piece.tempo"), 5);
    // B leaves the Song tab, and Select leaves it too.
    w.press(Button::B);
    w.settle();
    assert_eq!(w.scene(), "Stage");
    w.press(Button::Select);
    w.settle();
    w.press(Button::Right);
    w.settle();
    assert_eq!(w.scene(), "Options");
    w.press(Button::Select);
    w.settle();
    assert_eq!(w.scene(), "Stage");
    w.tick(240);
    assert_eq!(
        w.scenes,
        [
            "Stage", "Chooser", "Options", "Chooser", "Flair", "Chooser", "Stage", "Chooser",
            "Options", "Stage", "Chooser", "Options", "Stage"
        ]
    );
}

/// With no placement, as `ldh run` gives: no stream set and no part tiles,
/// so a change is the map clear alone and a part's `pending` never reads
/// true.
#[test]
#[ignore = "pre-release: about 1 s alone; the walk with the host's placement stays warm"]
fn prerelease_a_key_script_walks_all_four_screens_with_no_placement() {
    walk(None);
}

/// With the host's placement: each change streams its set before the
/// fade-in, and a part's tiles are pending until they land.
#[test]
#[ignore = "pre-release: runs the music app"]
fn prerelease_a_key_script_walks_all_four_screens_with_the_hosts_placement() {
    walk(Some(placement()));
}

/// Chooser's `when !loading` drops a right pressed while its tiles
/// stream, and a change of creature keeps `lead.pending` true for the who
/// part's 40 tiles. With no host table the interpreter reads the shared
/// tile slots (ldh-ir tile_slots.rs): Chooser's own tileset, 185 tiles,
/// streams at 7 a tick behind the map clear; a host table of none for the
/// pair ends `loading` with the fade-out and the map clear (eleven ticks
/// after Select, where 185 tiles still stream at twelve), and a right then
/// lands with `pending` false.
#[test]
#[ignore = "pre-release: runs the music app"]
fn prerelease_choosers_right_waits_for_loading_and_its_look_for_the_stream() {
    let files = files();
    let checked = check(&files);
    let mut w = Walk::new(&checked, None);
    w.settle();
    w.press(Button::Select);
    w.tick(12);
    assert!(w.stream().loading, "Chooser's own 185 tiles stream");
    w.press(Button::Down);
    w.press(Button::Right);
    assert_eq!(w.look("lead", "who"), "froggy", "dropped while loading");
    let mut none = Placement::default();
    none.stream_sets
        .insert(("Stage".into(), "Chooser".into()), 0);
    let mut w = Walk::new(&checked, Some(none));
    w.settle();
    w.press(Button::Select);
    w.tick(12);
    assert!(!w.stream().loading, "the fade-out and the map clear alone");
    w.press(Button::Down);
    w.press(Button::Right);
    assert_eq!(w.look("lead", "who"), "sophia", "lands with no stream set");
    assert!(!w.pending("lead"));
    // A host's own table wins for the pair it names: 197 tiles here.
    let mut with = placement();
    with.stream_sets
        .insert(("Stage".into(), "Chooser".into()), 197);
    let mut w = Walk::new(&checked, Some(with));
    w.settle();
    w.press(Button::Select);
    w.tick(12);
    assert!(w.stream().loading, "197 tiles stream behind the map clear");
    w.press(Button::Down);
    w.press(Button::Right);
    assert_eq!(w.look("lead", "who"), "froggy", "dropped while loading");
    w.settle();
    w.press(Button::Right);
    assert_eq!(w.look("lead", "who"), "sophia");
    let looks = &w.stream().sprites;
    assert!(looks["lead"].pending);
    // The parts stream takes one unit, two tiles, a tick (04 §7 ▸ Sprite
    // parts, Revision 1966: the room is two units and `parts_limit` is 1),
    // so the press's 40 tiles take 20 ticks, shared with the chooser's own
    // redraw (the name, the marks and the other pulse row's candidates).
    w.tick(2);
    let looks = &w.stream().sprites;
    assert!(
        looks["lead"].pending,
        "40 tiles at a unit a tick take 20 ticks"
    );
    let n = w.settle();
    assert_eq!(n, 16, "40 tiles at a unit (two) a tick: 4 + {n} is 20");
    let looks = &w.stream().sprites;
    assert!(!looks["lead"].pending);
}

/// Leaf a5SD72: a creature change streams its parts for several ticks, and
/// the frame belongs to the song (playtest decision 1), so the picture
/// yields: while any part is `pending` a tick looks at no cell, and the
/// cells it owed are drawn once the stream has landed.
#[test]
#[ignore = "pre-release: runs the music app"]
fn prerelease_a_tick_draws_nothing_while_a_portraits_parts_are_pending() {
    let files = files();
    let checked = check(&files);
    let mut w = Walk::new(&checked, Some(placement()));
    w.settle();
    w.press(Button::Select);
    w.settle();
    w.press(Button::Down);
    w.press(Button::Right);
    assert!(w.pending("lead"), "row 0's creature changed: 40 tiles");
    let mut ticks = 0;
    while w.pending("lead") && ticks < 40 {
        w.tick(1);
        ticks += 1;
        assert_eq!(w.var("wrote"), 0, "the picture yields, tick {ticks}");
    }
    assert!(ticks < 40, "the stream lands");
    w.tick(1);
    assert!(w.var("wrote") > 0, "and the row is drawn once it has");
}

/// Each row shows `change`, the mouth half open, for `CLOSING` ticks after
/// its note ends (05 ▸ What it looks like in a program, Revision 45): sing,
/// then change, then rest or the next note's sing; never rest straight
/// from sing, and never change but after sing.
#[test]
#[ignore = "pre-release: about 3.5 s alone; four rows over 480 ticks each; the key-script walks and the app's own test blocks keep the music app warm"]
fn prerelease_a_row_half_closes_its_mouth_between_notes() {
    const REST: i64 = 0;
    const SING: i64 = 1;
    const CHANGE: i64 = 2;
    const CLOSING: usize = 4;
    let files = files();
    let checked = check(&files);
    for (row, kind) in ["Lead", "Harmony", "Bass", "Drums"].into_iter().enumerate() {
        // A note played into the row's creature view, two steps long, which
        // the bar then plays each time round.
        let mut w = Walk::new(&checked, None);
        w.settle();
        for _ in 0..row {
            w.press(Button::Down);
        }
        w.press(Button::A);
        for _ in 0..16 {
            w.step(&[Button::A]);
        }
        w.step(&[]);
        let mut shown = Vec::new();
        for _ in 0..480 {
            w.tick(1);
            shown.push(w.frame(kind));
        }
        assert!(shown.contains(&CHANGE), "{kind}: {shown:?}");
        let mut run = 0;
        for pair in shown.windows(2) {
            let (was, now) = (pair[0], pair[1]);
            assert!(
                !(was == SING && now == REST),
                "{kind}: sing straight to rest in {shown:?}"
            );
            assert!(
                !(was == REST && now == CHANGE),
                "{kind}: change after rest in {shown:?}"
            );
            run = if now == CHANGE { run + 1 } else { 0 };
            assert!(
                run <= CLOSING,
                "{kind}: change past {CLOSING} ticks in {shown:?}"
            );
        }
    }
}

/// Each screen holds its own tileset, so a change streams the new scene's
/// whole tileset at the stream limit, 4 tiles a tick, behind the fade-out and
/// the map draw: ldh-ir tile_slots.rs counts Stage 244, Chooser 185, Flair 173
/// and Options 163 tiles (`ldh budget --rom`, each under the 255 a scene
/// holds), and the interpreter's `loading` holds
/// for them. The ticks from a press to a settled change are the tiles over 4,
/// plus the fade-out and the map's draw, plus the fade-in.
#[test]
#[ignore = "pre-release: runs the music app"]
fn prerelease_each_scene_changes_within_its_tileset_stream_and_the_fades() {
    let files = files();
    let checked = check(&files);
    let mut w = Walk::new(&checked, None);
    w.settle();
    let mut took = Vec::new();
    let profile = ldh_target::Target::Dmg.profile();
    let b = &profile.write_budget;
    let per = b.tiles_share(profile.vram.tile_bytes, b.group_header) as usize;
    for (to, tiles, key) in [
        ("Chooser", 185, Button::Select),
        ("Options", 163, Button::Right),
        ("Chooser", 185, Button::Left),
        ("Stage", 244, Button::Select),
    ] {
        w.press(key);
        let n = w.settle();
        assert_eq!(w.scene(), to);
        let least = tiles / per;
        assert!(
            (least..=least + 16).contains(&(n as usize)),
            "to {to}: {n} ticks for {tiles} tiles"
        );
        took.push((to, n));
    }
    // The measured ticks, for the record: the loop above fails on drift.
    assert_eq!(took.len(), 4, "{took:?}");
}

/// A build from before the song format byte: `piece` is this app's own `Song` without `ver` (so
/// its save tag differs), and no format byte sits in it. A slot saved then must open as the
/// default song, not as a half-restored one (05 Revision 1967; `RestoreSlot` answers true for a
/// slot that holds records, matched or not). Its notes sit in the first and last patterns its
/// `piece` holds, so a record that landed in part, from its head, would show in both.
const OLD_APP: &str = "use std.sequencer
game Old { target: dmg, edition: 1, sram: 8192, save_slots: 4 }
record Pattern { parts: sequencer.Part[4], own: bool = false }
record Song {
  key: sequencer.Key = sequencer.Key(),
  tempo: u8 = 6,
  lineup: u8[4],
  insts: sequencer.Inst[4],
  patterns: Pattern[8],
}
var piece: Song saved
var later: Pattern[4] saved
var slot: u8 saved
scene S {
  piece.key.root = 5
  piece.key.scale = .minor
  piece.tempo = 9
  piece.lineup[0] = 4
  piece.patterns[0].own = true
  piece.patterns[0].parts[0].steps[3].note = 7
  piece.patterns[0].parts[0].steps[3].len = 2
  piece.patterns[7].own = true
  piece.patterns[7].parts[0].steps[1].note = 6
  piece.patterns[7].parts[0].steps[1].len = 1
  save(0)
  loop { yield }
}
start S
";

/// A song saved by the app before dorian and the six others joined the scale: its `Song` record
/// is the current one (so the save is a current-format song, `ver` 2), and its scale is the tag
/// 3 the enum gave blues. The enum grows after blues, so that tag still means blues and the row
/// still names it.
const OLD_SCALE_APP: &str = "use std.sequencer
game Old3 { target: dmg, edition: 1, sram: 32768, save_slots: 4 }
record Pattern { parts: sequencer.Part[4], own: bool = false }
record Song {
  key: sequencer.Key = sequencer.Key(),
  tempo: u8 = 6,
  lineup: u8[4],
  insts: sequencer.Inst[4],
  patterns: Pattern[16],
  ver: u8 = 0,
}
var piece: Song saved
scene S {
  piece.key.root = 7
  piece.key.scale = 3 as sequencer.Scale
  piece.tempo = 8
  piece.ver = 2
  save(0)
  loop { yield }
}
start S
";

#[test]
#[ignore = "pre-release: runs the music app"]
fn prerelease_a_song_saved_before_the_new_scales_keeps_blues() {
    let old = parse_clean("old3.ldh", OLD_SCALE_APP);
    let checked = check(&old);
    let mut old_app = Interp::start(&checked, &RunOptions::default()).expect("the old app runs");
    old_app
        .tick(&[])
        .expect("the old app's first tick saves slot 0");
    let battery = old_app.battery().expect("the old app saved").to_vec();
    let fresh = options_record(None);
    let saved = options_record(Some(battery));
    assert_eq!(
        saved.vars["piece.key.scale"], 3,
        "the tag blues had keeps meaning blues"
    );
    assert_eq!(
        saved.vars["piece.key.root"], 7,
        "and the rest of the song came too"
    );
    assert_eq!(saved.vars["piece.tempo"], 8);
    // The row names the song's own scale and draws its notes: blues has no eleventh
    // semitone where major does, so the two agree on step 0 and differ on step 11.
    let major = fresh.maps.as_ref().expect("the fresh song's cells").clone();
    let blues = saved.maps.as_ref().expect("the saved song's cells").clone();
    assert_ne!(
        major["opmap"]["r10c9"], blues["opmap"]["r10c9"],
        "the saved song's name is not the default's"
    );
    assert_eq!(
        major["opmap"]["r11c5"], major["opmap"]["r11c16"],
        "C major has B"
    );
    assert_ne!(
        blues["opmap"]["r11c5"], blues["opmap"]["r11c16"],
        "blues has no eleventh"
    );
}

/// `ver` is what refuses a song whose record still matches: one written by the
/// format before this one opens as the default.
#[test]
#[ignore = "pre-release: runs the music app"]
fn prerelease_a_song_of_an_older_format_byte_opens_as_the_default_song() {
    let older = OLD_SCALE_APP.replace("piece.ver = 2", "piece.ver = 1");
    let battery = battery_of("older.ldh", &older);
    let r = options_record(Some(battery));
    assert_eq!(r.vars["piece.key.root"], 0, "the default key");
    assert_eq!(r.vars["piece.key.scale"], 0);
    assert_eq!(r.vars["piece.tempo"], 6);
}

/// The app's Song tab after power-on, opened from a battery, its scale row's name and
/// steps' cells traced: x 9, y 10 (the name's first tile) and steps 0 and 11.
fn options_record(battery: Option<Vec<u8>>) -> ldh_ir::TraceRecord {
    let files = files();
    let checked = check(&files);
    let options = RunOptions {
        battery,
        ..RunOptions::default()
    };
    let mut app = Interp::start(&checked, &options).expect("the app runs");
    app.set_shape(TraceShape {
        cells: vec![
            ("opmap".into(), 10, 9),
            ("opmap".into(), 11, 5),
            ("opmap".into(), 11, 16),
        ],
        arrays: true,
        ..TraceShape::default()
    });
    for _ in 0..20 {
        app.tick(&[]).expect("the app's power-on");
    }
    app.tick(&[Button::Select])
        .expect("Select opens the Band tab");
    for _ in 0..90 {
        app.tick(&[]).expect("the Band tab settles");
    }
    app.tick(&[Button::Right])
        .expect("Right opens the Song tab");
    for _ in 0..160 {
        app.tick(&[]).expect("the Song tab settles");
    }
    app.record()
}

/// The twelve-pattern build: `piece` held eight patterns and the format byte, so
/// its record's form was the one this app had, and the rest were in `later:
/// Pattern[4]`. A restore that took `piece` and skipped `later` left a half
/// that was the previous slot's, so the whole record must now fail to match.
/// It saves into slot 0 and slot 1.
const OLD_SPLIT: &str = "use std.sequencer
game Old8 { target: dmg, edition: 1, sram: 32768, save_slots: 4 }
record Pattern { parts: sequencer.Part[4], own: bool = false }
record Song {
  key: sequencer.Key = sequencer.Key(),
  tempo: u8 = 6,
  lineup: u8[4],
  insts: sequencer.Inst[4],
  patterns: Pattern[8],
  ver: u8 = 0,
}
var piece: Song saved
var later: Pattern[4] saved
var slot: u8 saved
scene S {
  piece.key.root = 5
  piece.key.scale = .minor
  piece.tempo = 9
  piece.lineup[0] = 4
  piece.patterns[5].own = true
  piece.patterns[5].parts[0].steps[3].note = 7
  piece.patterns[5].parts[0].steps[3].len = 2
  piece.ver = 1
  save(0)
  save(1)
  loop { yield }
}
start S
";

/// The battery a build of `source` leaves after its first tick.
fn battery_of(name: &str, source: &str) -> Vec<u8> {
    let old = parse_clean(name, source);
    let checked = check(&old);
    let mut app = Interp::start(&checked, &RunOptions::default()).expect("the old app runs");
    app.tick(&[]).expect("the old app's first tick saves");
    app.battery().expect("the old app saved").to_vec()
}

#[test]
#[ignore = "pre-release: runs the music app"]
fn prerelease_a_save_from_before_the_one_sixteen_pattern_record_opens_as_the_default_song() {
    let battery = battery_of("old8.ldh", OLD_SPLIT);
    let files = files();
    let checked = check(&files);
    let options = RunOptions {
        battery: Some(battery),
        ..RunOptions::default()
    };
    let mut app = Interp::start(&checked, &options).expect("the app runs on the old battery");
    app.set_shape(TraceShape {
        arrays: true,
        ..TraceShape::default()
    });
    for _ in 0..4 {
        app.tick(&[]).expect("the app's power-on");
    }
    let r = app.record();
    assert_eq!(r.vars["piece.key.root"], 0, "the default key");
    assert_eq!(r.vars["piece.tempo"], 6);
    assert_eq!(r.vars["piece.lineup[0]"], 0, "the default lineup");
    assert_eq!(r.vars["piece.patterns[5].own"], 0, "not the saved sixth");
    assert_eq!(r.vars["piece.patterns[5].parts[0].steps[3].note"], 0);
}

/// A note in pattern 16 of the song in hand must not show up in the old song
/// opened over it.
#[test]
#[ignore = "pre-release: runs the music app"]
fn prerelease_an_old_slot_opened_over_a_new_song_keeps_none_of_its_patterns() {
    let battery = battery_of("old8.ldh", OLD_SPLIT);
    let files = files();
    let checked = check(&files);
    let options = RunOptions {
        battery: Some(battery),
        ..RunOptions::default()
    };
    let mut interp = Interp::start(&checked, &options).expect("the app runs on the old battery");
    interp.set_shape(TraceShape {
        stream: true,
        arrays: true,
        ..TraceShape::default()
    });
    let mut w = Walk {
        interp,
        last: None,
        scenes: Vec::new(),
    };
    w.settle();
    // Paused on step 1, left goes to pattern 16, where a note is played in.
    w.press(Button::Start);
    w.press(Button::Left);
    assert_eq!(w.var("shown"), 15);
    w.press(Button::A);
    w.press(Button::A);
    assert_eq!(
        w.var("piece.patterns[15].own"),
        1,
        "pattern 16 has the note"
    );
    w.press(Button::Select);
    w.press(Button::Select);
    w.settle();
    w.press(Button::Right);
    w.settle();
    assert_eq!(w.scene(), "Options");
    w.press(Button::Down);
    w.press(Button::Right);
    assert_eq!(w.var("slot"), 1, "the old build's slot");
    assert_eq!(
        w.var("piece.patterns[15].own"),
        0,
        "and none of the song before"
    );
    assert_eq!(w.var("piece.key.root"), 0, "opened as the default song");
}

#[test]
#[ignore = "pre-release: runs the music app"]
fn prerelease_a_save_from_before_the_version_record_opens_as_the_default_song() {
    let old = parse_clean("old.ldh", OLD_APP);
    let checked = check(&old);
    let mut old_app = Interp::start(&checked, &RunOptions::default()).expect("the old app runs");
    old_app.set_shape(TraceShape {
        arrays: true,
        ..TraceShape::default()
    });
    old_app
        .tick(&[])
        .expect("the old app's first tick saves slot 0");
    let battery = old_app.battery().expect("the old app saved").to_vec();
    assert_eq!(battery.len(), 8192);
    let files = files();
    let checked = check(&files);
    let options = RunOptions {
        battery: Some(battery),
        ..RunOptions::default()
    };
    let mut app = Interp::start(&checked, &options).expect("the app runs on the old battery");
    app.set_shape(TraceShape {
        arrays: true,
        ..TraceShape::default()
    });
    for _ in 0..4 {
        app.tick(&[]).expect("the app's power-on");
    }
    let r = app.record();
    assert_eq!(
        r.vars["piece.key.root"], 0,
        "the default key, not the saved one"
    );
    assert_eq!(r.vars["piece.key.scale"], 0, "major");
    assert_eq!(r.vars["piece.tempo"], 6);
    assert_eq!(
        r.vars["piece.lineup[0]"], 0,
        "Froggy leads, not the slot's 4"
    );
    assert_eq!(r.vars["piece.lineup[1]"], 1);
    assert_eq!(
        r.vars["piece.patterns[0].own"], 1,
        "the default song's first pattern is its own, blank"
    );
    assert_eq!(
        r.vars["piece.patterns[0].parts[0].steps[3].note"], 0,
        "the slot's note is gone"
    );
    assert_eq!(
        r.vars["piece.patterns[7].own"], 0,
        "the slot's eighth pattern is gone"
    );
    assert_eq!(
        r.vars["piece.patterns[7].parts[0].steps[1].note"], 0,
        "the slot's note in it is gone"
    );
    assert_eq!(
        r.vars["piece.insts[0].kit[0].rate"], 32,
        "the default kit, from the cast"
    );
}
