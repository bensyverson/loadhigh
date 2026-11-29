//! Leaf aI7HDK: the oracle compares the music app's own sound writes with
//! gbcli's audio log (05-kernel-sequencer ▸ Timing and the oracle, "What is
//! compared" 2). The app links no driver: its notes are `sound.pulse` and
//! its kin, struck by std.sequencer and written by the sound step, so a
//! record's `sound` is the rows gbcli logged from the step's code, read a
//! boundary late (ldh-oracle ▸ run_rom, `Plan::sound_writes`), and
//! `compare` takes them one value a tick. The mechanism is leaf a640Bz's
//! (Pong's tones, crates/ldh-oracle/tests/it/pong_tones.rs); `ldh test
//! --on rom` leaves `sound` out (test_rom.rs ▸ `compared`). What this file
//! adds is the app itself, built as `ldh build` builds it, over a key
//! script that plays notes in on all four rows, and a ROM that writes a
//! different register value, caught at the tick it first does.

use std::path::{Path, PathBuf};
use std::process::Command;

use ldh_interp::{Interp, TraceShape};
use ldh_ir::{Button, Input, KeyChange, Layout, TraceRecord};
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};
use ldh_oracle::{Comparison, Scope, compare};

use crate::rv102_probes::gbcli;

const APP: &str = "../ldh-interp/tests/it/music_app";

/// A player's keys: each call holds a set for some ticks.
struct Script {
    at: u32,
    keys: Vec<KeyChange>,
}

impl Script {
    fn new() -> Self {
        Script {
            at: 0,
            keys: Vec::new(),
        }
    }

    fn hold(&mut self, held: &[Button], ticks: u32) -> &mut Self {
        self.keys.push(KeyChange {
            tick: self.at,
            held: held.to_vec(),
        });
        self.at += ticks;
        self
    }

    fn wait(&mut self, ticks: u32) -> &mut Self {
        self.hold(&[], ticks)
    }

    /// One tap: two ticks down, four up.
    fn press(&mut self, b: Button) -> &mut Self {
        self.hold(&[b], 2).wait(4)
    }

    /// A note held: A down for `ticks`, then let go.
    fn note(&mut self, ticks: u32) -> &mut Self {
        self.hold(&[Button::A], ticks).wait(4)
    }

    fn input(&self) -> Input {
        Input {
            ticks: self.at,
            keys: self.keys.clone(),
            pokes: Vec::new(),
        }
    }
}

/// The key script over the music app: the band view's rows played in
/// (A enters a row's creature view, Up and Down move the note, A held
/// writes it), paused and stepped, then a creature changed in Chooser and
/// heard again. Every wait is long enough for the scene change before it
/// to have settled on the ROM.
pub fn script() -> Input {
    use Button::{A, B, Down, Left, Right, Select, Start, Up};
    let mut s = Script::new();
    s.wait(150);
    // Row 0, pulse one: three notes, one of them held long.
    s.press(A)
        .note(12)
        .press(Up)
        .note(6)
        .press(Down)
        .press(Down)
        .note(20);
    s.press(Select);
    // Row 1, pulse two.
    s.press(Down).press(A).press(Up).note(8).press(Up).note(8);
    s.press(Select);
    // Row 2, the wave, and row 3, the noise.
    s.press(Down).press(A).note(10);
    s.press(Select);
    s.press(Down).press(A).note(4).press(Down).note(4);
    s.press(Select);
    // Paused: the playhead stepped, a note previewed, and playing again.
    s.press(Start).press(Right).press(Right).press(Left);
    s.press(Up).press(A).press(B);
    s.press(Start);
    s.wait(300);
    // Another creature for the pulse-one row, and its note heard.
    s.press(Select).wait(120).press(Right).press(A).wait(120);
    s.press(Up).press(A).note(8).press(Select);
    s.wait(400);
    s.input()
}

/// The folder a test's builds go in.
fn work(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("music_sound")
        .join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join(".gbcli")).unwrap();
    d
}

/// A ROM `ldh build` made of the game at `game`, with its symbols and
/// layout map.
struct Rom {
    rom: PathBuf,
    sym: String,
    layout: Layout,
}

fn build(bin: &Path, dir: &Path, game: &Path) -> Rom {
    let rom = dir.join("app.gb");
    let out = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["build", &game.display().to_string(), "--out"])
        .arg(&rom)
        .env("LDH_GBCLI", bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let layout = std::fs::read_to_string(rom.with_extension("layout.json")).unwrap();
    Rom {
        sym: std::fs::read_to_string(rom.with_extension("sym")).unwrap(),
        layout: Layout::from_json(&layout).unwrap(),
        rom,
    }
}

/// The ROM's records over `input`, and the scope its layout compares.
fn on_rom(
    bin: &Path,
    dir: &Path,
    rom: &Rom,
    session: &str,
    input: &Input,
) -> (Vec<TraceRecord>, Scope) {
    let plan = Plan::new(&rom.layout, &Symbols::parse(&rom.sym)).unwrap();
    let mut serve = Serve::start(bin, dir, Some((session, &rom.rom))).unwrap();
    let records = run_rom(&mut serve, &plan, input).unwrap_or_else(|e| panic!("{e}"));
    (records, plan.scope())
}

/// The interpreter's records of `game` over `input`, shaped as `layout`
/// reads the ROM, with the placement `ldh test` gives it.
fn on_interpreter(game: &Path, layout: &Layout, input: &Input) -> Vec<TraceRecord> {
    let path = game.display().to_string();
    let g = ldh::game::load(&path, None).unwrap();
    let checked = ldh::game::check(&path, &g).unwrap();
    let mut placement = ldh::shot::placement_for(&path, &checked, None).unwrap();
    placement.save_glyphs = checked.runnable().map(ldh_ir::sav::save_glyphs);
    let mut interp = Interp::new(&checked).unwrap();
    interp.set_shape(TraceShape::from_layout(layout));
    interp.set_placement(placement);
    let mut out = Vec::new();
    ldh_interp::drive(&mut interp, input, &mut |i| {
        out.push(i.record());
        ldh_interp::Control::Go
    })
    .unwrap_or_else(|e| panic!("{e:?}"));
    out
}

/// The comparison of `sound` alone: the state the rest of the app's tests
/// compare is `ldh test --on both`'s.
fn sound_only(scope: &Scope) -> Scope {
    assert!(
        scope.fields.contains("sound"),
        "the layout reads the sound step"
    );
    Scope {
        fields: ["sound".to_owned()].into(),
        ..Scope::default()
    }
}

/// How many records carry sound writes.
fn sounding(records: &[TraceRecord]) -> Vec<usize> {
    (0..records.len())
        .filter(|&k| records[k].sound.is_some())
        .collect()
}

fn verdict(ours: &[TraceRecord], rom: &[TraceRecord], scope: &Scope) -> Comparison {
    compare(ours, rom, &sound_only(scope), "rom")
}

fn app() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(APP)
}

#[test]
#[ignore = "pre-release: builds the music app and runs about 1,600 ticks of gbcli requests"]
fn prerelease_the_music_apps_sound_writes_agree_with_the_audio_log() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = work("agree");
    let rom = build(&bin, &dir, &app());
    let input = script();
    let (theirs, scope) = on_rom(&bin, &dir, &rom, "music-sound-agree", &input);
    let ours = on_interpreter(&app(), &rom.layout, &input);
    let v = verdict(&ours, &theirs, &scope);
    assert!(
        v.agrees() && v.interpreter_records == v.other_records,
        "{v}"
    );
    let heard = sounding(&ours);
    assert_eq!(
        heard,
        sounding(&theirs),
        "both sides sound at the same ticks"
    );
    assert!(heard.len() >= 20, "{} ticks sounded", heard.len());
    let registers: std::collections::BTreeSet<u16> = ours
        .iter()
        .flat_map(|r| r.sound.iter().flatten().map(|w| w.0))
        .collect();
    // All four voices' registers were written: pulse one's envelope and
    // frequency, pulse two's, the wave's, the noise's.
    for reg in [
        0xFF12, 0xFF14, 0xFF17, 0xFF19, 0xFF1C, 0xFF1E, 0xFF21, 0xFF23,
    ] {
        assert!(
            registers.contains(&reg),
            "no write to ${reg:04X}: {registers:?}"
        );
    }
}

/// The first tick `compare` names, and how many fields differed.
fn first_difference(v: &Comparison) -> (u32, usize) {
    let first = v
        .paths
        .iter()
        .map(|p| p.first.tick)
        .min()
        .unwrap_or_else(|| panic!("no divergence:\n{v}"));
    (first, v.divergences)
}

#[test]
#[ignore = "pre-release: builds the music app and runs about 1,600 ticks of gbcli requests"]
fn prerelease_a_wrong_write_in_the_audio_log_is_caught_at_its_tick() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = work("tamper");
    let rom = build(&bin, &dir, &app());
    let input = script();
    let (theirs, scope) = on_rom(&bin, &dir, &rom, "music-sound-tamper", &input);
    let ours = on_interpreter(&app(), &rom.layout, &input);
    assert!(
        verdict(&ours, &theirs, &scope).agrees(),
        "the control agrees"
    );
    let heard = sounding(&ours);
    // The first, a middle and the last tick that sounds.
    for k in [heard[0], heard[heard.len() / 2], heard[heard.len() - 1]] {
        let at = ours[k].tick;
        // A value off by one.
        let mut wrong = theirs.clone();
        wrong[k].sound.as_mut().unwrap()[0].1 ^= 1;
        assert_eq!(
            first_difference(&verdict(&ours, &wrong, &scope)),
            (at, 1),
            "value at {k}"
        );
        // A register written to instead of another.
        let mut wrong = theirs.clone();
        wrong[k].sound.as_mut().unwrap()[0].0 ^= 1;
        assert_eq!(
            first_difference(&verdict(&ours, &wrong, &scope)),
            (at, 1),
            "register at {k}"
        );
        // A write left out.
        let mut wrong = theirs.clone();
        wrong[k].sound.as_mut().unwrap().pop();
        assert_eq!(
            first_difference(&verdict(&ours, &wrong, &scope)),
            (at, 1),
            "dropped at {k}"
        );
        // A write added.
        let mut wrong = theirs.clone();
        wrong[k].sound.as_mut().unwrap().push((0xFF25, 0xFF));
        assert_eq!(
            first_difference(&verdict(&ours, &wrong, &scope)),
            (at, 1),
            "added at {k}"
        );
        // A tick's writes landing a tick late.
        let mut wrong = theirs.clone();
        let moved = wrong[k].sound.take();
        wrong[k + 1].sound = moved;
        let (first, _) = first_difference(&verdict(&ours, &wrong, &scope));
        assert_eq!(first, at, "a tick late at {k}");
    }
}

/// The app with Froggy, the pulse-one row's creature, a level quieter, so
/// the ROM built from it writes that row's envelope differently from the
/// original's.
fn mutant(dir: &Path) -> PathBuf {
    let source = std::fs::read_to_string(app().join("music.ldh")).unwrap();
    let wrong = source.replace(
        "sequencer.Inst(env: sound.Env(level: 15, way: .down, pace: 1), length: 24)",
        "sequencer.Inst(env: sound.Env(level: 14, way: .down, pace: 1), length: 24)",
    );
    assert_ne!(
        wrong, source,
        "Froggy's line is where this probe expects it"
    );
    // The app is a folder: its other files and its art come along.
    let to = dir.join("art");
    std::fs::create_dir_all(&to).unwrap();
    for f in std::fs::read_dir(app().join("art")).unwrap() {
        let f = f.unwrap().path();
        std::fs::copy(&f, to.join(f.file_name().unwrap())).unwrap();
    }
    for f in [
        "scenes.ldh",
        "draw.ldh",
        "ui.ldh",
        "screens.ldh",
        "pick.ldh",
        "flair.ldh",
        "opts.ldh",
    ] {
        std::fs::copy(app().join(f), dir.join(f)).unwrap();
    }
    std::fs::write(dir.join("music.ldh"), wrong).unwrap();
    dir.to_path_buf()
}

#[test]
#[ignore = "pre-release: builds the music app twice and runs about 1,600 ticks of gbcli requests"]
fn prerelease_a_rom_that_writes_another_envelope_diverges_at_the_first_such_write() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = work("mutant");
    let game = mutant(&dir);
    let rom = build(&bin, &dir, &game);
    let input = script();
    let (theirs, scope) = on_rom(&bin, &dir, &rom, "music-sound-mutant", &input);
    let ours = on_interpreter(&app(), &rom.layout, &input);
    let v = verdict(&ours, &theirs, &scope);
    // Froggy strikes pulse one's envelope (NR12) at initial volume 15; the
    // ROM writes 14 there, so it differs at the first record that has such
    // a write on the interpreter's side, and at no record without one.
    let loud = |r: &TraceRecord| {
        r.sound
            .iter()
            .flatten()
            .any(|w| w.0 == 0xFF12 && w.1 >> 4 == 15)
    };
    let first = ours.iter().find(|r| loud(r)).expect("Froggy sounds");
    assert_eq!(first_difference(&v).0, first.tick, "{v}");
    for (a, b) in ours.iter().zip(&theirs) {
        if !loud(a) {
            assert_eq!(
                a.sound, b.sound,
                "tick {} has no write to differ in",
                a.tick
            );
        }
    }
}
