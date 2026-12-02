//! `music` on the ROM (leaves 3AYbrv, WBopkT and u2Q8ay; 04 §7a ▸ Music,
//! Revision 1369; ldh-gb music.rs): the statements' state agrees with the
//! interpreter's tick for tick, the driver's own state included, so a ROM
//! whose driver never starts diverges at the statement's tick; and the
//! audio log shows what the state cannot: the song's first note with the
//! tick that published `music NAME`, nothing from the driver while it is
//! paused, a scene's own voice never written by the driver, and pulse two
//! left to an inline tone while it sounds and picked up after (WBopkT).
//! A banked (MBC5) game plays its song from the song's bank.

use std::path::{Path, PathBuf};
use std::process::Command;

use ldh_ir::{Address, Input, Layout, LayoutItem, SoundWriter, TraceRecord};
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

use crate::rv102_probes::gbcli;

const TUNE: &str = include_str!("song/tune.song");
const DUET: &str = include_str!("song/duet.song");

/// A game folder of its own under `music_rom/NAME`, holding `files`.
pub(crate) fn game(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("music_rom")
        .join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join(".gbcli")).unwrap();
    for (path, text) in files {
        let p = d.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    d
}

/// A ROM built from `g.ldh` in `dir` as `ldh build` builds it, its
/// assembly first rewritten by `mutate`; its layout and `.sym`.
pub(crate) struct Rom {
    pub(crate) rom: PathBuf,
    pub(crate) layout: Layout,
    pub(crate) sym: String,
}

pub(crate) fn build(bin: &Path, dir: &Path, mutate: impl Fn(String) -> String) -> Rom {
    let path = dir.join("g.ldh").display().to_string();
    let g = ldh::game::load(&path, None).unwrap();
    let checked = ldh::game::check(&path, &g).unwrap();
    let lowered =
        ldh::build::lower_and_emit_from(bin, &path, &checked, &ldh_opt::Passes::all(), None)
            .unwrap_or_else(|e| panic!("{e:?}"));
    let asm = mutate(lowered.asm);
    let rom = dir.join("g.gb");
    ldh_gbcli::build_asm_with(bin, &dir.join("work"), &asm, &lowered.sources, &rom)
        .unwrap_or_else(|e| panic!("{e:?}"));
    Rom {
        layout: ldh_lower::layout_map(&lowered.lir),
        sym: std::fs::read_to_string(rom.with_extension("sym")).unwrap(),
        rom,
    }
}

pub(crate) fn input(ticks: u32) -> Input {
    Input {
        ticks,
        keys: Vec::new(),
        pokes: Vec::new(),
    }
}

/// The interpreter's records of `g.ldh` in `dir`, shaped as `layout`
/// reads the ROM.
fn interpreted(dir: &Path, layout: &Layout, ticks: u32) -> Vec<TraceRecord> {
    let path = dir.join("g.ldh").display().to_string();
    let g = ldh::game::load(&path, None).unwrap();
    let checked = ldh::game::check(&path, &g).unwrap();
    let mut shape = ldh_interp::TraceShape::from_layout(layout);
    shape.lines = shape.display;
    ldh_interp::trace_shaped(&checked, &input(ticks), shape).unwrap()
}

/// The ROM's records through `layout`, in session `session`.
pub(crate) fn ran(
    bin: &Path,
    rom: &Rom,
    layout: &Layout,
    session: &str,
    ticks: u32,
) -> Vec<TraceRecord> {
    ran_input(bin, rom, layout, session, &input(ticks))
}

/// [`ran`] under a key script.
pub(crate) fn ran_input(
    bin: &Path,
    rom: &Rom,
    layout: &Layout,
    session: &str,
    input: &Input,
) -> Vec<TraceRecord> {
    let plan = Plan::new(layout, &Symbols::parse(&rom.sym)).unwrap();
    let work = rom.rom.parent().unwrap();
    let mut serve = Serve::start(bin, work, Some((session, &rom.rom))).unwrap();
    run_rom(&mut serve, &plan, input).unwrap()
}

/// The layout with its `$sound` writer the code from symbol `from` to
/// `to`, so a record's `sound` is that code's register writes.
pub(crate) fn writer(layout: &Layout, from: Address, to: Address) -> Layout {
    let mut items: Vec<LayoutItem> = layout
        .items
        .iter()
        .filter(|i| !matches!(i, LayoutItem::Sound(_)))
        .cloned()
        .collect();
    items.push(LayoutItem::Sound(SoundWriter { from, to }));
    Layout { items }
}

/// The bounds of the ROM's section whose name ends `name`, from its `.map`.
pub(crate) fn section(rom: &Rom, name: &str) -> (u16, u16) {
    let map = std::fs::read_to_string(rom.rom.with_extension("map")).unwrap();
    let line = map
        .lines()
        .find(|l| l.contains("SECTION:") && l.contains(&format!("{name}\"]")))
        .unwrap_or_else(|| panic!("no {name} in the map"));
    let range = line.split("SECTION:").nth(1).unwrap().trim();
    let (from, rest) = range.split_once('-').unwrap();
    let to = rest.split_whitespace().next().unwrap();
    let hex = |s: &str| u16::from_str_radix(s.trim_start_matches('$'), 16).unwrap();
    (hex(from), hex(to) + 1)
}

/// Each record's register writes by the music: the driver's ("Sound
/// Driver") and the runtime's silence (music.rs ▸ MusicSilence).
pub(crate) fn driver_writes(
    bin: &Path,
    rom: &Rom,
    session: &str,
    ticks: u32,
) -> Vec<Vec<(u16, u8)>> {
    driver_writes_input(bin, rom, session, &input(ticks))
}

/// [`driver_writes`] under a key script.
pub(crate) fn driver_writes_input(
    bin: &Path,
    rom: &Rom,
    session: &str,
    input: &Input,
) -> Vec<Vec<(u16, u8)>> {
    let (from, to) = section(rom, "Sound Driver");
    let layout = writer(&rom.layout, Address::absolute(from), Address::absolute(to));
    ran_input(bin, rom, &layout, session, input)
        .into_iter()
        .map(|r| r.sound.unwrap_or_default())
        .collect()
}

/// The records whose writes touch a register in `regs`.
fn touching(writes: &[Vec<(u16, u8)>], regs: std::ops::RangeInclusive<u16>) -> Vec<usize> {
    (0..writes.len())
        .filter(|&k| writes[k].iter().any(|(a, _)| regs.contains(a)))
        .collect()
}

const PULSE1: std::ops::RangeInclusive<u16> = 0xFF10..=0xFF14;
const PULSE2: std::ops::RangeInclusive<u16> = 0xFF15..=0xFF19;

/// Every statement in turn; `records[k]` is the state after tick k, whose `n`
/// is k + 1.
const STEPS: &str = "game G { target: dmg, edition: 1 }
song tune
song duet
var n: u8 = 0
scene S {
  every frame {
    n +%= 1
    if n == 2 { music tune }
    if n == 30 { music pause }
    if n == 40 { music tune }
    if n == 65 { music rewind }
    if n == 70 { music duet }
    if n == 80 { music pause }
    if n == 81 { music rewind }
    if n == 90 { music duet }
    if n == 100 { music stop }
    if n == 101 { music rewind }
    if n == 102 { music pause }
    if n == 110 { music tune }
  }
  loop { yield }
}
start S

test M1 \"the music's state agrees every tick\" {
  tick 130
}
";

fn steps(name: &str) -> PathBuf {
    game(
        name,
        &[
            ("g.ldh", STEPS),
            ("assets/song/tune.song", TUNE),
            ("assets/song/duet.song", DUET),
        ],
    )
}

fn ldh(dir: &Path, bin: &Path, args: &[&str]) -> (Option<i32>, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(args)
        .current_dir(dir)
        .env("LDH_GBCLI", bin)
        .output()
        .unwrap();
    let out = format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    (o.status.code(), out)
}

/// 3AYbrv 4sX: `ldh test --on both` agrees on every tick of every
/// statement, `music.song` and `music.state` among the compared paths.
#[test]
fn every_music_statement_agrees_on_both_executors_every_tick() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let d = steps("both");
    let (code, out) = ldh(&d, &bin, &["test", "g.ldh", "--on", "both"]);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("interp: pass, rom: pass"), "{out}");
    let rom = build(&bin, &d, |a| a);
    let plan = Plan::new(&rom.layout, &Symbols::parse(&rom.sym)).unwrap();
    let scope = plan.scope();
    assert!(scope.fields.contains("music.song"), "{:?}", scope.fields);
    assert!(scope.fields.contains("music.state"));
}

/// u2Q8ay 0hx: the ROM's records state the interpreter's music every
/// tick; a ROM whose `MusicStart` (the call of `hUGE_init`) is skipped
/// diverges at the record of the tick `music tune` ran in, on the song the
/// driver holds.
#[test]
fn a_rom_that_never_starts_the_driver_diverges_at_the_music_statement() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let d = steps("mutant");
    let rom = build(&bin, &d, |a| a);
    let want = interpreted(&d, &rom.layout, 130);
    let got = ran(&bin, &rom, &rom.layout, "music-steps", 130);
    let plan = Plan::new(&rom.layout, &Symbols::parse(&rom.sym)).unwrap();
    let v = ldh_oracle::compare(&want, &got, &plan.scope(), "rom");
    assert!(v.agrees(), "{v}");
    let calls = |a: &str| a.matches("call MusicStart").count();
    let mutant = build(&bin, &d, |a| {
        assert_eq!(calls(&a), 1, "one start in the handoff");
        a.replace("call MusicStart", "nop")
    });
    let got = ran(&bin, &mutant, &mutant.layout, "music-mutant", 130);
    let v = ldh_oracle::compare(&want, &got, &plan.scope(), "rom");
    let first = v.first().expect("the mutant diverges");
    // Record 2 is the state after tick 1, whose `n` is 2.
    assert_eq!((first.tick, first.path.as_str()), (2, "music.song"), "{v}");
}

/// u2Q8ay FmD: the driver's first note is written with the tick that ran
/// `music tune` (record 1, whose writes the VBlank taking its frame
/// made), the driver writes nothing while the song is paused (records 29
/// to 38), and the song resumes where it paused: its second note, 48
/// driver ticks after the first, comes the ten paused ticks late; then
/// `music rewind` (record 64) starts it again at its first note.
#[test]
fn the_audio_log_shows_the_first_note_and_a_silent_pause() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let d = steps("audio");
    let rom = build(&bin, &d, |a| a);
    let w = driver_writes(&bin, &rom, "music-audio", 44);
    let notes = touching(&w, PULSE1);
    assert_eq!(notes.first(), Some(&1), "{w:x?}");
    assert!(w[0].is_empty(), "nothing before the song: {:x?}", w[0]);
    for (k, writes) in w.iter().enumerate().take(39).skip(29) {
        assert!(
            writes.is_empty(),
            "record {k} wrote {writes:x?} while paused"
        );
    }
    let w = driver_writes(&bin, &rom, "music-audio-2", 68);
    let after: Vec<usize> = touching(&w, PULSE1)
        .into_iter()
        .filter(|&k| k > 1)
        .collect();
    assert_eq!(after, [1 + 48 + 10, 64], "{w:x?}");
    assert_eq!(w[64], w[1], "the rewound song's first note");
}

/// u2Q8ay FmD and 3AYbrv Wn6: in a scene that owns pulse one the driver
/// never writes it, though its song plays there, while the program's own
/// strike on it is written by the sound step; the song's other voice is
/// the driver's.
#[test]
fn a_scenes_voice_is_written_by_the_program_alone() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let src = "game G { target: dmg, edition: 1 }
use std.sound
song duet
var n: u8 = 0
scene S {
  voices pulse1
  music duet
  every frame {
    n +%= 1
    if n == 5 { sound.pulse(.one, sound.Tone(), sound.pitch(36)) }
  }
  loop { yield }
}
start S
";
    let d = game("owned", &[("g.ldh", src), ("assets/song/duet.song", DUET)]);
    let rom = build(&bin, &d, |a| a);
    let w = driver_writes(&bin, &rom, "music-owned", 60);
    assert_eq!(touching(&w, PULSE1), Vec::<usize>::new(), "{w:x?}");
    assert!(!touching(&w, PULSE2).is_empty(), "duet plays pulse two");
    let program: Vec<Vec<(u16, u8)>> = ran(&bin, &rom, &rom.layout, "music-owned-2", 60)
        .into_iter()
        .map(|r| r.sound.unwrap_or_default())
        .collect();
    assert!(
        !touching(&program, PULSE1).is_empty(),
        "the program's strike"
    );
    let want = interpreted(&d, &rom.layout, 60);
    let got = ran(&bin, &rom, &rom.layout, "music-owned-3", 60);
    let plan = Plan::new(&rom.layout, &Symbols::parse(&rom.sym)).unwrap();
    let v = ldh_oracle::compare(&want, &got, &plan.scope(), "rom");
    assert!(v.agrees(), "{v}");
}

/// WBopkT (04 §7a ▸ Effects): while an inline tone sounds the driver
/// leaves pulse two alone, though its song has a note there, and picks
/// it up again at its next note after the tone ends; pulse one plays on.
#[test]
fn an_inline_tone_holds_pulse_two_from_the_driver_while_it_sounds() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let src = |tone: bool| {
        format!(
            "game G {{ target: dmg, edition: 1 }}
sfx blip: tone E6 to A6 for 6
song duet
var n: u8 = 0
scene S {{
  music duet
  every frame {{
    n +%= 1
    if n == 47 {{ {} }}
  }}
  loop {{ yield }}
}}
start S
",
            if tone { "play blip" } else { "n +%= 0" }
        )
    };
    let quiet = game(
        "tone-off",
        &[("g.ldh", &src(false)), ("assets/song/duet.song", DUET)],
    );
    let rom = build(&bin, &quiet, |a| a);
    let base = driver_writes(&bin, &rom, "music-tone-off", 110);
    let held = game(
        "tone-on",
        &[("g.ldh", &src(true)), ("assets/song/duet.song", DUET)],
    );
    let rom = build(&bin, &held, |a| a);
    let w = driver_writes(&bin, &rom, "music-tone-on", 110);
    let (b2, w2) = (touching(&base, PULSE2), touching(&w, PULSE2));
    // The tone sounds from tick 46 through its stop six ticks on; the
    // song's second note (record 48) falls inside it.
    let during: Vec<usize> = b2
        .iter()
        .copied()
        .filter(|k| (46..=52).contains(k))
        .collect();
    assert!(!during.is_empty(), "a song note inside the tone: {b2:?}");
    let left: Vec<usize> = b2.iter().copied().filter(|k| !during.contains(k)).collect();
    assert_eq!(w2, left, "pulse two: {w:x?}");
    assert!(w2.iter().any(|&k| k > 52), "picked up after: {w2:?}");
    assert_eq!(touching(&w, PULSE1), touching(&base, PULSE1));
    let want = interpreted(&held, &rom.layout, 110);
    let got = ran(&bin, &rom, &rom.layout, "music-tone-on-2", 110);
    let plan = Plan::new(&rom.layout, &Symbols::parse(&rom.sym)).unwrap();
    let v = ldh_oracle::compare(&want, &got, &plan.scope(), "rom");
    assert!(v.agrees(), "{v}");
}

/// A program with a write queue (text) starts its song in the start
/// scene's first tick, with the display off, and takes it as
/// FlushPublished lands that tick's frame; a scene change's cut keeps it
/// playing, the timer ticking the driver while the display is off; and
/// `music stop` silences the song's voices at once.
#[test]
fn a_song_plays_through_the_display_off_path_and_stops_at_once() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let src = "game G { target: dmg, edition: 1 }
song tune
var n: u8 = 0
scene A {
  music tune
  text \"A\" at (1, 1)
  every frame {
    n +%= 1
    if n == 20 { goto B }
  }
  loop { yield }
}
scene B {
  text \"B\" at (1, 1)
  every frame {
    n +%= 1
    if n == 60 { music stop }
  }
  loop { yield }
}
start A
";
    let d = game(
        "display-off",
        &[("g.ldh", src), ("assets/song/tune.song", TUNE)],
    );
    let rom = build(&bin, &d, |a| a);
    let want = interpreted(&d, &rom.layout, 120);
    let got = ran(&bin, &rom, &rom.layout, "music-off", 120);
    let plan = Plan::new(&rom.layout, &Symbols::parse(&rom.sym)).unwrap();
    let v = ldh_oracle::compare(&want, &got, &plan.scope(), "rom");
    assert!(v.agrees(), "{v}");
    let w = driver_writes(&bin, &rom, "music-off-2", 120);
    let notes = touching(&w, PULSE1);
    assert_eq!(notes.first(), Some(&0), "the first tick's note: {w:x?}");
    assert!(
        notes.iter().any(|&k| k > 20 && k < 59),
        "after the cut: {notes:?}"
    );
    // The silence is the runtime's (music.rs ▸ MusicSilence), with the
    // frame of the tick that stopped: pulse one restarted at level 0.
    let (from, to) = section(&rom, ":music");
    let silence = writer(&rom.layout, Address::absolute(from), Address::absolute(to));
    let s: Vec<Vec<(u16, u8)>> = ran(&bin, &rom, &silence, "music-off-3", 120)
        .into_iter()
        .map(|r| r.sound.unwrap_or_default())
        .collect();
    assert_eq!(touching(&s, PULSE1), [59], "{s:x?}");
    assert!(s[59].contains(&(0xFF12, 0x08)) && s[59].contains(&(0xFF14, 0x80)));
    assert!(touching(&w, PULSE1).iter().all(|&k| k < 59));
}

fn waits(n: usize) -> String {
    (0..n)
        .map(|i| format!("  x +%= {}\n  wait 1\n", i % 7 + 1))
        .collect()
}

/// A banked (MBC5) game, whose two long scenes each take a bank of their
/// own, plays its song from the song's own bank: the driver's writes are
/// those of the same song in a game that switches no bank, tick for tick,
/// through the scene changes, and the state agrees with the interpreter.
#[test]
#[ignore = "pre-release: about 4.5 s for two 1000-tick ROMs; driver_banks::a_banked_games_driver_shares_its_songs_bank_and_agrees stays warm and checks a banked driver against the interpreter"]
fn prerelease_a_banked_game_plays_its_song_from_the_songs_bank() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let banked = format!(
        "game G {{ target: dmg, edition: 1 }}\nsong tune\nvar x: u8 = 0\nscene S0 {{\n  music tune\n{}  goto S1\n}}\nscene S1 {{\n{}  goto S0\n}}\nstart S0\n",
        waits(400),
        waits(400)
    );
    let d = game(
        "banked",
        &[("g.ldh", &banked), ("assets/song/tune.song", TUNE)],
    );
    let (code, out) = ldh(&d, &bin, &["build", "g.ldh", "--out", "g.gb"]);
    assert_eq!(code, Some(0), "{out}");
    let sym = std::fs::read_to_string(d.join("g.sym")).unwrap();
    let bank = |label: &str| {
        sym.lines()
            .find(|l| l.ends_with(&format!(" {label}")))
            .and_then(|l| l.split(':').next())
            .unwrap_or_else(|| panic!("{label} in the .sym"))
            .to_owned()
    };
    assert_ne!(bank("S0_B0"), bank("S1_B0"), "the scenes are banked apart");
    let layout =
        Layout::from_json(&std::fs::read_to_string(d.join("g.layout.json")).unwrap()).unwrap();
    let rom = Rom {
        rom: d.join("g.gb"),
        layout,
        sym,
    };
    let w = driver_writes(&bin, &rom, "music-banked", 1000);
    let plain = "game G { target: dmg, edition: 1 }\nsong tune\nscene S0 {\n  music tune\n  loop { yield }\n}\nstart S0\n";
    let p = game(
        "unbanked",
        &[("g.ldh", plain), ("assets/song/tune.song", TUNE)],
    );
    let reference = build(&bin, &p, |a| a);
    let want = driver_writes(&bin, &reference, "music-unbanked", 1000);
    assert!(touching(&want, PULSE1).len() > 10, "{want:x?}");
    assert_eq!(w, want, "the banked game's driver writes");
    let got = ran(&bin, &rom, &rom.layout, "music-banked-2", 900);
    let plan = Plan::new(&rom.layout, &Symbols::parse(&rom.sym)).unwrap();
    let v = ldh_oracle::compare(
        &interpreted(&d, &rom.layout, 900),
        &got,
        &plan.scope(),
        "rom",
    );
    assert!(v.agrees(), "{v}");
}
