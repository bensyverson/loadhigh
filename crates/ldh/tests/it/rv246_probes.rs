//! Review rv246's probes of the music path: two songs whose names differ
//! only in case, which a case-insensitive file system folds to one file.

use std::path::{Path, PathBuf};
use std::process::Command;

use ldh_ir::{Address, Layout, LayoutItem, SoundWriter, TraceRecord};
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

const TUNE: &str = include_str!("song/tune.song");
const DUET: &str = include_str!("song/duet.song");

fn gbcli() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("LDH_GBCLI") {
        return Some(PathBuf::from(p));
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .map(|a| a.join("gbcli/target/debug/gbcli"))
        .find(|p| p.is_file())
}

/// Two songs whose names differ only in case check clean, and each has
/// its own descriptor (`song_tune`, `song_Tune`), so the build must link.
/// The build's sources `src/song_tune.asm` and `src/song_Tune.asm` were
/// one file on a case-insensitive file system, and the link failed as a
/// compiler defect. The songs' own files differ by more than case here,
/// so the probe stands on any file system.
#[test]
fn rv246_songs_named_apart_only_by_case_check_and_build() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let src = "game G { target: dmg, edition: 1 }
song tune
song Tune from \"assets/song/other.song\"
scene A {
  music tune
  wait 4
  music Tune
  loop { yield }
}
start A
";
    let d = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv246")
        .join("case");
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join(".gbcli")).unwrap();
    std::fs::create_dir_all(d.join("assets/song")).unwrap();
    std::fs::write(d.join("g.ldh"), src).unwrap();
    std::fs::write(d.join("assets/song/tune.song"), TUNE).unwrap();
    std::fs::write(d.join("assets/song/other.song"), TUNE).unwrap();
    let run = |verb: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_ldh"))
            .args(verb)
            .current_dir(&d)
            .env("LDH_GBCLI", &bin)
            .output()
            .unwrap()
    };
    let text = |o: &std::process::Output| {
        format!(
            "{}{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        )
    };
    let checked = run(&["check", "g.ldh"]);
    assert!(checked.status.success(), "{}", text(&checked));
    let built = run(&["build", "g.ldh", "--out", "g.gb"]);
    assert!(
        built.status.success(),
        "checks clean but does not build: {}",
        text(&built)
    );
}

/// The precondition of the case probe, without gbcli: the build's source
/// paths for songs `tune` and `Tune` are distinct after case folding.
#[test]
fn rv246_song_source_paths_differ_by_more_than_case() {
    use ldh_ir::lir::SongArt;
    let src = "game G { target: dmg, edition: 1 }
song tune
song Tune
scene A {
  music tune
  loop { yield }
}
start A
";
    let parses = vec![ldh_syntax::check("g.ldh", src)];
    let checked = ldh_check::check(&parses);
    let lir = ldh_lower::lower(&checked).unwrap();
    let art: Vec<SongArt> = ["tune", "Tune"]
        .iter()
        .map(|n| SongArt {
            name: (*n).to_owned(),
            asm: String::new(),
            blob: Vec::new(),
        })
        .collect();
    let sources = ldh_gb::hugedriver::sources(&lir, &art).unwrap();
    let mut folded: Vec<String> = sources
        .iter()
        .map(|s| s.path.to_ascii_lowercase())
        .collect();
    let n = folded.len();
    folded.sort();
    folded.dedup();
    assert_eq!(
        folded.len(),
        n,
        "{:?}",
        sources.iter().map(|s| &s.path).collect::<Vec<_>>()
    );
}

/// `MusicPlay` with A = 0 (a zero song handle, which no lowering emits
/// yet) leaves the music state as the interpreter does (ldh-interp
/// music.rs: a `music` of no song changes nothing): no song, stopped. The
/// asm of `music tune` is patched to load 0, since the lowering holds no
/// song handle; the state is read from the ROM's trace.
#[test]
fn rv246_music_play_of_song_zero_changes_nothing_on_the_rom() {
    use ldh_ir::{Input, MusicState};
    use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let src = "game G { target: dmg, edition: 1 }
song tune
scene A {
  music tune
  loop { yield }
}
start A
";
    let d = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv246")
        .join("zero");
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join(".gbcli")).unwrap();
    std::fs::create_dir_all(d.join("assets/song")).unwrap();
    std::fs::write(d.join("g.ldh"), src).unwrap();
    std::fs::write(d.join("assets/song/tune.song"), TUNE).unwrap();
    let path = d.join("g.ldh").display().to_string();
    let g = ldh::game::load(&path, None).unwrap();
    let checked = ldh::game::check(&path, &g).unwrap();
    let lowered =
        ldh::build::lower_and_emit_from(&bin, &path, &checked, &ldh_opt::Passes::all(), None)
            .unwrap_or_else(|e| panic!("{e:?}"));
    let mut lines: Vec<String> = lowered.asm.lines().map(str::to_owned).collect();
    let call = lines
        .iter()
        .position(|l| l.trim() == "call MusicPlay")
        .expect("a call of MusicPlay");
    assert!(lines[call - 1].trim().starts_with("ld a, "), "{lines:?}");
    lines[call - 1] = "\txor a".to_owned();
    let asm = lines.join("\n");
    let rom = d.join("g.gb");
    ldh_gbcli::build_asm_with(&bin, &d.join("work"), &asm, &lowered.sources, &rom)
        .unwrap_or_else(|e| panic!("{e:?}"));
    let sym = std::fs::read_to_string(rom.with_extension("sym")).unwrap();
    let layout = ldh_lower::layout_map(&lowered.lir);
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).unwrap();
    let mut serve = Serve::start(&bin, &d, Some(("rv246-zero", &rom))).unwrap();
    let input = Input {
        ticks: 10,
        keys: Vec::new(),
        pokes: Vec::new(),
    };
    let trace = run_rom(&mut serve, &plan, &input).unwrap();
    for (k, r) in trace.iter().enumerate() {
        let m = r.music.as_ref().expect("a music record");
        assert_eq!(m.song, None, "tick {k}");
        assert_eq!(m.state, MusicState::Stopped, "tick {k}");
    }
}

fn game(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv246")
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

struct Rom {
    rom: PathBuf,
    layout: Layout,
    sym: String,
}

fn build(bin: &Path, dir: &Path) -> Rom {
    let path = dir.join("g.ldh").display().to_string();
    let g = ldh::game::load(&path, None).unwrap();
    let checked = ldh::game::check(&path, &g).unwrap();
    let lowered =
        ldh::build::lower_and_emit_from(bin, &path, &checked, &ldh_opt::Passes::all(), None)
            .unwrap_or_else(|e| panic!("{e:?}"));
    let rom = dir.join("g.gb");
    ldh_gbcli::build_asm_with(bin, &dir.join("work"), &lowered.asm, &lowered.sources, &rom)
        .unwrap_or_else(|e| panic!("{e:?}"));
    Rom {
        layout: ldh_lower::layout_map(&lowered.lir),
        sym: std::fs::read_to_string(rom.with_extension("sym")).unwrap(),
        rom,
    }
}

fn ran(bin: &Path, rom: &Rom, layout: &Layout, session: &str, ticks: u32) -> Vec<TraceRecord> {
    let plan = Plan::new(layout, &Symbols::parse(&rom.sym)).unwrap();
    let work = rom.rom.parent().unwrap();
    let mut serve = Serve::start(bin, work, Some((session, &rom.rom))).unwrap();
    let input = ldh_ir::Input {
        ticks,
        keys: Vec::new(),
        pokes: Vec::new(),
    };
    run_rom(&mut serve, &plan, &input).unwrap()
}

fn section(rom: &Rom, name: &str) -> (u16, u16) {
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

/// Each record's register writes made by the code of section `name`.
fn writes_of(bin: &Path, rom: &Rom, name: &str, session: &str, ticks: u32) -> Vec<Vec<(u16, u8)>> {
    let (from, to) = section(rom, name);
    let mut items: Vec<LayoutItem> = rom
        .layout
        .items
        .iter()
        .filter(|i| !matches!(i, LayoutItem::Sound(_)))
        .cloned()
        .collect();
    items.push(LayoutItem::Sound(SoundWriter {
        from: Address::absolute(from),
        to: Address::absolute(to),
    }));
    ran(bin, rom, &Layout { items }, session, ticks)
        .into_iter()
        .map(|r| r.sound.unwrap_or_default())
        .collect()
}

fn touching(writes: &[Vec<(u16, u8)>], regs: std::ops::RangeInclusive<u16>) -> Vec<usize> {
    (0..writes.len())
        .filter(|&k| writes[k].iter().any(|(a, _)| regs.contains(a)))
        .collect()
}

const PULSE1: std::ops::RangeInclusive<u16> = 0xFF10..=0xFF14;
const PULSE2: std::ops::RangeInclusive<u16> = 0xFF15..=0xFF19;

/// 04 Revision 1390: a song replaced (`music tune` over `duet`) or
/// rewound while it sounds is silenced first, with the frame of the tick
/// that replaced it, on the voices the mask leaves it; a `music` of the
/// current song (tick 30) continues it and silences nothing.
#[test]
fn rv246_a_replaced_or_rewound_song_is_silenced_with_its_ticks_frame() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let src = "game G { target: dmg, edition: 1 }
song tune
song duet
var n: u8 = 0
scene S {
  music duet
  every frame {
    n +%= 1
    if n == 20 { music tune }
    if n == 30 { music tune }
    if n == 40 { music rewind }
  }
  loop { yield }
}
start S
";
    let d = game(
        "replace",
        &[
            ("g.ldh", src),
            ("assets/song/tune.song", TUNE),
            ("assets/song/duet.song", DUET),
        ],
    );
    let rom = build(&bin, &d);
    let s = writes_of(&bin, &rom, ":music", "rv246-replace", 50);
    // Record k is the state after tick k, whose n is k + 1.
    assert_eq!(touching(&s, PULSE1), [19, 39], "{s:x?}");
    assert_eq!(touching(&s, PULSE2), [19, 39], "{s:x?}");
}

/// 04 7a, Music: `music stop` silences the voices the scene does not
/// own and no running effect holds. In a scene that owns pulse one, with
/// an inline tone sounding on pulse two, the stop's silence writes
/// neither.
#[test]
fn rv246_a_stop_leaves_the_scenes_voice_and_a_sounding_tone_alone() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let src = "game G { target: dmg, edition: 1 }
use std.sound
sfx blip: tone E6 to A6 for 20
song duet
var n: u8 = 0
scene S {
  voices pulse1
  music duet
  every frame {
    n +%= 1
    if n == 10 { play blip }
    if n == 15 { music stop }
  }
  loop { yield }
}
start S
";
    let d = game(
        "stop-owned",
        &[("g.ldh", src), ("assets/song/duet.song", DUET)],
    );
    let rom = build(&bin, &d);
    let s = writes_of(&bin, &rom, ":music", "rv246-stop-owned", 30);
    assert_eq!(touching(&s, PULSE1), Vec::<usize>::new(), "{s:x?}");
    assert_eq!(touching(&s, PULSE2), Vec::<usize>::new(), "{s:x?}");
    assert!(
        s[14].iter().any(|(a, _)| (0xFF1A..=0xFF23).contains(a)),
        "the stop silences the other voices: {s:x?}"
    );
}
