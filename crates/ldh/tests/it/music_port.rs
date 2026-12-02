//! Leaf T1IPp5: the Rust song driver (ldh-music) held to the ROM's hUGEDriver.
//! Each test builds a game that plays a song, reads the register writes the
//! ROM's driver and runtime made in each tick's frame (the oracle's `$sound`
//! writer, as music_rom.rs reads them), and requires `ldh_music` to make
//! exactly those writes in the same order, tick by tick, over the whole song.
//! The songs: the 15 hUGETracker files of gbcli's corpus, the CC0 every-effect
//! test song, and the example games'; the `music` statements (stop, replace,
//! rewind, pause) on two small songs. `fixtures/music/` freezes some of them
//! so ldh-music's own tests (tests/it/) need no gbcli. These need gbcli, and
//! the corpus where they name it; without either they say so and pass.

use std::path::{Path, PathBuf};

use gbcli_protocol::SongArgs;
use ldh_gbcli::Serve;
use ldh_ir::{Address, Input};
use ldh_music::{Fault, Runtime, Song, Write};

use crate::music_rom::{Rom, build, driver_writes_input, game, input, ran_input, writer};
use crate::rv102_probes::gbcli;

const PULSE1: u8 = 1;
const PULSE2: u8 = 2;
const WAVE: u8 = 4;
const NOISE: u8 = 8;

/// Frames past a song's computed end that a whole-song comparison still
/// runs, into its repeat (gbcli's `music_equiv.rs` ▸ `TAIL`).
const TAIL: u32 = 150;

/// What the `music` statements of a scripted game do, at a program tick.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Stmt {
    Play(usize),
    Pause,
    Rewind,
    Stop,
}

impl Stmt {
    pub(crate) fn source(self, names: &[&str]) -> String {
        match self {
            Stmt::Play(i) => format!("music {}", names[i - 1]),
            Stmt::Pause => "music pause".into(),
            Stmt::Rewind => "music rewind".into(),
            Stmt::Stop => "music stop".into(),
        }
    }

    /// The fixture's word for it.
    fn word(self) -> String {
        match self {
            Stmt::Play(i) => format!("play {i}"),
            Stmt::Pause => "pause".into(),
            Stmt::Rewind => "rewind".into(),
            Stmt::Stop => "stop".into(),
        }
    }
}

/// The `voices` line of a scene that owns `mask`'s voices.
fn voices_line(mask: u8) -> String {
    let names: Vec<&str> = [
        (PULSE1, "pulse1"),
        (PULSE2, "pulse2"),
        (WAVE, "wave"),
        (NOISE, "noise"),
    ]
    .iter()
    .filter(|(bit, _)| mask & bit != 0)
    .map(|&(_, n)| n)
    .collect();
    if names.is_empty() {
        String::new()
    } else {
        format!("  voices {}\n", names.join(", "))
    }
}

/// A game that plays `names` (songs `assets/song/NAME.EXT`) as `script` says,
/// each statement on the program tick `n` it names (the first tick is 1),
/// with a scene that owns `mask`'s voices.
pub(crate) fn source(names: &[&str], script: &[(u32, Stmt)], mask: u8) -> String {
    // `use std.sound` makes the ROM write the init NR50/NR51 (ROM_INIT_WRITES)
    // that the driver's register shadow starts from; a game with none leaves
    // the boot ROM's NR51, 0xF3, and a host observes that instead.
    let mut s = String::from("game G { target: dmg, edition: 1 }\nuse std.sound\n");
    for n in names {
        s.push_str(&format!("song {n}\n"));
    }
    s.push_str("var n: u16 = 0\nscene S {\n");
    s.push_str(&voices_line(mask));
    s.push_str("  every frame {\n    n +%= 1\n");
    for (at, stmt) in script {
        s.push_str(&format!("    if n == {at} {{ {} }}\n", stmt.source(names)));
    }
    s.push_str("  }\n  loop { yield }\n}\nstart S\n");
    s
}

/// The address of `name` in the ROM's `.sym`.
pub(crate) fn symbol(rom: &Rom, name: &str) -> u16 {
    rom.sym
        .lines()
        .find_map(|l| {
            let (at, n) = l.split_once(' ')?;
            (n.trim() == name).then(|| u16::from_str_radix(at.split(':').nth(1)?, 16).ok())?
        })
        .unwrap_or_else(|| panic!("no {name} in the .sym"))
}

/// Each tick's music writes on the ROM: the runtime's silence (MusicSilence),
/// then the driver's, as the frame makes them.
fn rom_writes(bin: &Path, rom: &Rom, ticks: u32) -> Vec<Vec<Write>> {
    rom_writes_input(bin, rom, &input(ticks))
}

/// [`rom_writes`] under a key script.
pub(crate) fn rom_writes_input(bin: &Path, rom: &Rom, input: &Input) -> Vec<Vec<Write>> {
    let driver = driver_writes_input(bin, rom, "mp-driver", input);
    let (from, to) = (symbol(rom, "MusicSilence"), symbol(rom, "MusicSongs"));
    let layout = writer(&rom.layout, Address::absolute(from), Address::absolute(to));
    let silence = ran_input(bin, rom, &layout, "mp-silence", input);
    silence
        .into_iter()
        .zip(driver)
        .map(|(s, d)| s.sound.unwrap_or_default().into_iter().chain(d).collect())
        .collect()
}

/// The bytes after the note table in the ROM, `Driver::set_table_tail`'s.
pub(crate) fn table_tail(rom: &Rom) -> Vec<u8> {
    let bytes = std::fs::read(&rom.rom).unwrap();
    let line = rom
        .sym
        .lines()
        .find(|l| l.ends_with(" note_table"))
        .expect("the driver's note table in the .sym");
    let (bank, addr) = line.split_once(' ').unwrap().0.split_once(':').unwrap();
    let bank = usize::from_str_radix(bank, 16).unwrap();
    let addr = usize::from_str_radix(addr, 16).unwrap();
    let at = if bank == 0 {
        addr
    } else {
        bank * 0x4000 + addr - 0x4000
    };
    bytes[at + 144..at + 256].to_vec()
}

/// The writes ldh-music makes for the same script, tick by tick: the
/// statements of program tick `n` run in tick `n - 1`.
fn port_writes(
    blobs: &[Vec<u8>],
    script: &[(u32, Stmt)],
    mask: u8,
    ticks: u32,
    tail: &[u8],
) -> Result<Vec<Vec<Write>>, (u32, Fault)> {
    let songs = blobs
        .iter()
        .map(|b| Song::from_blob(b).expect("the blob is a song"))
        .collect();
    let mut rt = Runtime::new(songs);
    if !tail.is_empty() {
        rt.set_table_tail(tail);
    }
    (0..ticks)
        .map(|tick| {
            for (_, stmt) in script.iter().filter(|(at, _)| at - 1 == tick) {
                match *stmt {
                    Stmt::Play(i) => rt.play(i),
                    Stmt::Pause => rt.pause(),
                    Stmt::Rewind => rt.rewind(),
                    Stmt::Stop => rt.stop(),
                }
            }
            rt.end_tick(mask);
            rt.frame().map_err(|f| (tick, f))
        })
        .collect()
}

/// Every tick's writes equal, or the first tick that differs, with both.
pub(crate) fn assert_same(what: &str, port: &[Vec<Write>], rom: &[Vec<Write>]) {
    assert_eq!(port.len(), rom.len(), "{what}: ticks run");
    for (tick, (p, r)) in port.iter().zip(rom).enumerate() {
        assert_eq!(
            p,
            r,
            "{what}: tick {tick} differs (left the port, right the ROM)\n\
             port so far {} writes, ROM so far {}",
            port[..=tick].iter().map(Vec::len).sum::<usize>(),
            rom[..=tick].iter().map(Vec::len).sum::<usize>()
        );
    }
    let total: usize = rom.iter().map(Vec::len).sum();
    assert!(
        total > 0,
        "{what}: the ROM wrote nothing, so nothing was compared"
    );
    eprintln!("{what}: {total} writes the same over {} ticks", rom.len());
}

/// The ticks a whole-song comparison runs: every order's 64 rows once at the
/// song's first speed, plus [`TAIL`].
fn whole(blob: &[u8]) -> u32 {
    let song = Song::from_blob(blob).expect("a song");
    let orders = u32::from(song.order_count()) / 2;
    let speed = match song.ticks_per_row() {
        0 => 256,
        n => u32::from(n),
    };
    // The song starts on tick 1, where the first statement runs.
    1 + orders * 64 * speed + TAIL
}

/// One scripted game, built and run on the ROM.
pub(crate) struct Played {
    pub(crate) blobs: Vec<Vec<u8>>,
    pub(crate) rom: Vec<Vec<Write>>,
    pub(crate) tail: Vec<u8>,
    pub(crate) ticks: u32,
}

/// Plays `songs` (name, file) as `script` says with scene voices `mask`:
/// for `ticks`, or the first song's whole length. None when a song asks for
/// the timer, which ldh refuses.
pub(crate) fn play(
    bin: &Path,
    test: &str,
    songs: &[(&str, &Path)],
    script: &[(u32, Stmt)],
    mask: u8,
    ticks: Option<u32>,
) -> Option<Played> {
    let names: Vec<&str> = songs.iter().map(|(n, _)| *n).collect();
    play_game(bin, test, songs, &source(&names, script, mask), ticks)
}

/// [`play`] of a game whose source the caller wrote, declaring `songs` in
/// order.
pub(crate) fn play_game(
    bin: &Path,
    test: &str,
    songs: &[(&str, &Path)],
    game_source: &str,
    ticks: Option<u32>,
) -> Option<Played> {
    let dir = game(test, &[("g.ldh", game_source)]);
    std::fs::create_dir_all(dir.join("assets/song")).unwrap();
    let mut blobs = Vec::new();
    for (name, file) in songs {
        let ext = file.extension().unwrap().to_str().unwrap();
        let mut bytes = std::fs::read(file).unwrap();
        if ext == "song" {
            // A timer tempo changes how often the driver is called, not what
            // it does, and ldh ticks it once a frame (ldh-assets refuses it).
            let text = String::from_utf8(bytes).unwrap();
            let kept: Vec<&str> = text
                .lines()
                .filter(|l| !l.starts_with("timer on"))
                .collect();
            bytes = (kept.join("\n") + "\n").into_bytes();
        }
        let copy = dir.join(format!("assets/song/{name}.{ext}"));
        std::fs::write(&copy, bytes).unwrap();
        let mut serve = Serve::start(bin, &dir, None).expect("gbcli serves");
        let made = serve
            .song(SongArgs {
                path: copy.display().to_string(),
                descriptor: ldh_ir::lir::Song::descriptor_of(name),
                packed: true,
            })
            .expect("gbcli converts the song");
        if made.timer.is_some() {
            eprintln!(
                "{}: asks for the timer, which ldh refuses: skipped",
                file.display()
            );
            return None;
        }
        blobs.push(made.blob.expect("a packed blob"));
    }
    let ticks = ticks.unwrap_or_else(|| whole(&blobs[0]));
    let rom = build(bin, &dir, |a| a);
    Some(Played {
        rom: rom_writes(bin, &rom, ticks),
        tail: table_tail(&rom),
        blobs,
        ticks,
    })
}

/// The port equals the ROM. A note past the table reads the ROM's own bytes
/// there, which differ by build: the port refuses it (a [`Fault`]), and only
/// then is given the ROM's.
fn check(what: &str, played: &Played, script: &[(u32, Stmt)], mask: u8) {
    let run = |tail: &[u8]| port_writes(&played.blobs, script, mask, played.ticks, tail);
    let on_port = run(&[]).or_else(|(tick, fault)| {
        eprintln!("{what}: tick {tick}: {fault}; given the ROM's bytes past the table");
        run(&played.tail)
    });
    let on_port = on_port.unwrap_or_else(|(tick, fault)| panic!("{what}: tick {tick}: {fault}"));
    assert_same(what, &on_port, &played.rom);
}

/// The song `file` played to its end with scene voices `mask`.
fn song_matches(bin: &Path, test: &str, file: &Path, mask: u8) {
    let script = [(2, Stmt::Play(1))];
    let Some(played) = play(bin, test, &[("s", file)], &script, mask, None) else {
        return;
    };
    check(
        &format!("{} mask {mask:#06b}", file.display()),
        &played,
        &script,
        mask,
    );
}

fn corpus() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("GBCLI_TEST_ROMS") {
        return Some(PathBuf::from(dir));
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .map(|a| a.join("gbcli/tests/corpus/fetched"))
        .find(|p| p.is_dir())
}

pub(crate) fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// One whole-song test per hUGETracker sample, so they run in parallel.
macro_rules! corpus_songs {
    ($($test:ident: $stem:literal;)*) => {$(
        #[test]
        #[ignore = "pre-release: a whole song through gbcli, thousands of ticks"]
        fn $test() {
            let Some(bin) = gbcli() else {
                eprintln!("skipped: no gbcli (set LDH_GBCLI)");
                return;
            };
            let Some(corpus) = corpus() else {
                eprintln!("skipped: no gbcli corpus (set GBCLI_TEST_ROMS)");
                return;
            };
            let file = corpus.join(format!("hugetracker-samples/{}.uge", $stem));
            song_matches(&bin, stringify!($test), &file, 0);
        }
    )*};
}

corpus_songs! {
    prerelease_port_jester_fishnchips: "Jester - FishNChips";
    prerelease_port_reed_funkabeers_revenge: "Reed - Funkabeer's Revenge";
    prerelease_port_svl_uwu: "SVL - UwU";
    prerelease_port_arachno_a_sad_touch: "Arachno - A Sad Touch";
    prerelease_port_maktone_softworld: "Maktone - Softworld";
    prerelease_port_melonadem_boatship_for_rent: "MelonadeM - Boatship for Rent";
    prerelease_port_svl_yyna: "SVL - Yyna";
    prerelease_port_raphaelgoulart_murderous_funk_machine:
        "raphaelgoulart - The Murderous Funk Machine (intro)";
    prerelease_port_coffee_bat_blue_ocean: "Coffee Bat - Blue Ocean";
    prerelease_port_coffee_bat_pilgrims_peril_menu: "Coffee Bat - Pilgrim's Peril Menu";
    prerelease_port_coffee_bat_wyrmhole: "Coffee Bat - Wyrmhole";
    prerelease_port_chavez_monkeys_on_mars: "Chavez - Monkeys on Mars";
    prerelease_port_fade_microplastics_in_the_air: "FADE - Microplastics in the Air";
    prerelease_port_fade_strap_in_and_suit_up: "FADE - Strap in and Suit Up";
    prerelease_port_tempest_kekri: "Tempest - Kekri";
}

#[test]
#[ignore = "pre-release: a whole song through gbcli, thousands of ticks"]
fn prerelease_port_every_effect_but_6xx() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let file = repo().join("fixtures/music/every_effect_but_6xx.song");
    for mask in [0, PULSE2 | NOISE] {
        song_matches(&bin, &format!("port_every_effect_{mask}"), &file, mask);
    }
}

#[test]
#[ignore = "pre-release: whole songs through gbcli, thousands of ticks"]
fn prerelease_port_the_example_games_songs_with_their_scenes_voices() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let examples = repo().join("examples");
    // shmup's title plays its theme with no voices of its own, its play
    // scene owns the squares and the noise; rpg's scenes own none, and an
    // inline tone holds pulse two.
    let songs: [(&str, [u8; 2]); 3] = [
        ("shmup/assets/song/theme.song", [0, PULSE1 | PULSE2 | NOISE]),
        ("rpg/assets/song/overworld_song.uge", [0, PULSE2]),
        ("rpg/assets/song/battle_song.uge", [0, PULSE2]),
    ];
    for (file, masks) in songs {
        for mask in masks {
            let stem = file.replace(['/', '.'], "_");
            song_matches(
                &bin,
                &format!("port_{stem}_{mask}"),
                &examples.join(file),
                mask,
            );
        }
    }
}

#[test]
#[ignore = "pre-release: builds and runs the shmup example through gbcli"]
fn prerelease_port_the_shmup_games_own_title_music_is_what_its_rom_writes() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    // The real game, not a probe: its Title scene plays `theme` with no
    // voices of its own and no key pressed, so the driver's writes are the
    // theme's, mask 0, from whatever tick the ROM's scene starts it on.
    let dir = game("port_shmup_title", &[]);
    // A banked game, so through `ldh build` itself, which places it.
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_ldh"))
        .arg("build")
        .arg(repo().join("examples/shmup"))
        .arg("--out")
        .arg(dir.join("g.gb"))
        .env("LDH_GBCLI", &bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let rom = Rom {
        rom: dir.join("g.gb"),
        layout: ldh_ir::Layout::from_json(
            &std::fs::read_to_string(dir.join("g.layout.json")).unwrap(),
        )
        .unwrap(),
        sym: std::fs::read_to_string(dir.join("g.sym")).unwrap(),
    };
    let ticks = 950;
    let on_rom = rom_writes(&bin, &rom, ticks);
    let first = on_rom
        .iter()
        .position(|w| !w.is_empty())
        .expect("the title plays its theme");
    let theme = repo().join("examples/shmup/assets/song/theme.song");
    let played = play(
        &bin,
        "port_shmup_blob",
        &[("s", &theme)],
        &[(first as u32 + 1, Stmt::Play(1))],
        0,
        Some(ticks),
    )
    .unwrap();
    let script = [(first as u32 + 1, Stmt::Play(1))];
    let on_port = port_writes(&played.blobs, &script, 0, ticks, &[]).expect("no fault");
    assert_same("the shmup game's title, mask 0", &on_port, &on_rom);
}

/// Every statement in turn on two songs, as music_rom.rs's STEPS has them,
/// and then the combinations a trace cannot show: a stop and a play in one
/// tick (a restart), a rewind while paused, a replace while paused.
pub(crate) fn statements() -> Vec<(u32, Stmt)> {
    vec![
        (2, Stmt::Play(1)),
        (30, Stmt::Pause),
        (40, Stmt::Play(1)),
        (65, Stmt::Rewind),
        (70, Stmt::Play(2)),
        (80, Stmt::Pause),
        (81, Stmt::Rewind),
        (90, Stmt::Play(2)),
        (100, Stmt::Stop),
        (101, Stmt::Rewind),
        (102, Stmt::Pause),
        (110, Stmt::Play(1)),
        (130, Stmt::Stop),
        (130, Stmt::Play(1)),
        (150, Stmt::Pause),
        (152, Stmt::Play(2)),
        (170, Stmt::Stop),
        (175, Stmt::Play(2)),
        (190, Stmt::Rewind),
    ]
}

pub(crate) fn tests_songs() -> [(&'static str, PathBuf); 2] {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/it/song");
    [
        ("tune", dir.join("tune.song")),
        ("duet", dir.join("duet.song")),
    ]
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_port_music_stop_replace_and_rewind_write_what_the_rom_writes() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let tests = tests_songs();
    let songs: Vec<(&str, &Path)> = tests.iter().map(|(n, p)| (*n, p.as_path())).collect();
    let script = statements();
    // A scene that owns no voice, one that owns pulse two (which the silence
    // leaves alone), and one that owns the wave and noise.
    for (i, mask) in [0, PULSE2, WAVE | NOISE].into_iter().enumerate() {
        let played = play(
            &bin,
            &format!("port_statements_{i}"),
            &songs,
            &script,
            mask,
            Some(210),
        )
        .expect("tune and duet ask for no timer");
        check(
            &format!("statements, mask {mask:#06b}"),
            &played,
            &script,
            mask,
        );
    }
}

// --- fixtures/music/: the ROM's writes, frozen, for ldh-music's own tests ----

/// A scenario frozen in `fixtures/music/NAME.scenario`, with each song's
/// blob beside it as `NAME-SONG.blob`.
struct Frozen {
    name: &'static str,
    songs: Vec<(String, PathBuf)>,
    script: Vec<(u32, Stmt)>,
    mask: u8,
    ticks: Option<u32>,
}

fn frozen() -> Vec<Frozen> {
    let repo = repo();
    let one = |name: &'static str, song: &str, mask: u8| Frozen {
        name,
        songs: vec![("s".into(), repo.join(song))],
        script: vec![(2, Stmt::Play(1))],
        mask,
        ticks: None,
    };
    let tests = tests_songs();
    vec![
        one(
            "every-effect",
            "fixtures/music/every_effect_but_6xx.song",
            0,
        ),
        one(
            "every-effect-masked",
            "fixtures/music/every_effect_but_6xx.song",
            PULSE2 | NOISE,
        ),
        Frozen {
            ticks: Some(1600),
            ..one("stress", "fixtures/music/stress.song", 0)
        },
        Frozen {
            ticks: Some(1600),
            ..one(
                "stress-masked",
                "fixtures/music/stress.song",
                PULSE1 | NOISE,
            )
        },
        one("shmup-theme", "examples/shmup/assets/song/theme.song", 0),
        one(
            "shmup-theme-voices",
            "examples/shmup/assets/song/theme.song",
            PULSE1 | PULSE2 | NOISE,
        ),
        one(
            "rpg-overworld",
            "examples/rpg/assets/song/overworld_song.uge",
            0,
        ),
        one(
            "rpg-battle",
            "examples/rpg/assets/song/battle_song.uge",
            PULSE2,
        ),
        Frozen {
            name: "statements",
            songs: tests
                .iter()
                .map(|(n, p)| ((*n).to_string(), p.clone()))
                .collect(),
            script: statements(),
            mask: PULSE2,
            ticks: Some(210),
        },
    ]
}

/// The scenario file: what ldh-music's tests/it/frozen.rs reads.
fn scenario_text(f: &Frozen, played: &Played) -> String {
    let mut s = format!(
        "# The register writes the ROM's driver and runtime made, tick by tick, for this\n\
         # script; regenerate with LDH_MUSIC_BLESS=1 (crates/ldh/tests/it/music_port.rs).\n\
         mask {}\nticks {}\n",
        f.mask, played.ticks
    );
    for (name, _) in &f.songs {
        s.push_str(&format!("song {}-{name}.blob\n", f.name));
    }
    for (at, stmt) in &f.script {
        s.push_str(&format!("script {at} {}\n", stmt.word()));
    }
    for (tick, writes) in played.rom.iter().enumerate() {
        for (address, value) in writes {
            s.push_str(&format!("w {tick} {address:04x} {value:02x}\n"));
        }
    }
    s
}

#[test]
#[ignore = "pre-release: records nine scenarios through gbcli (about 30 s)"]
fn prerelease_port_fixtures_are_what_the_rom_makes() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let bless = std::env::var_os("LDH_MUSIC_BLESS").is_some();
    let dir = repo().join("fixtures/music");
    for f in frozen() {
        let songs: Vec<(&str, &Path)> = f
            .songs
            .iter()
            .map(|(n, p)| (n.as_str(), p.as_path()))
            .collect();
        let test = format!("port_frozen_{}", f.name.replace('-', "_"));
        let played = play(&bin, &test, &songs, &f.script, f.mask, f.ticks).expect("no timer");
        let mut files = vec![(
            format!("{}.scenario", f.name),
            scenario_text(&f, &played).into_bytes(),
        )];
        for ((name, _), blob) in f.songs.iter().zip(&played.blobs) {
            files.push((format!("{}-{name}.blob", f.name), blob.clone()));
        }
        for (file, bytes) in files {
            if bless {
                std::fs::write(dir.join(&file), &bytes).unwrap();
            } else {
                assert_eq!(
                    std::fs::read(dir.join(&file)).unwrap_or_default(),
                    bytes,
                    "{file} differs: rerun with LDH_MUSIC_BLESS=1 and review the diff"
                );
            }
        }
    }
}
