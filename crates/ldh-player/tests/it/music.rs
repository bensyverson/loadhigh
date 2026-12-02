//! Songs through the loop: each tick runs the song driver beside the
//! effects, merges its writes after the effects' (the ROM's sound step, 5a,
//! precedes the driver, 6), and feeds one APU. Expected values come from a
//! second interpreter run in lockstep, a `Runtime` driven by hand from that
//! interpreter's own events and mask, and an `Apu` fed by hand, not from the
//! loop under test. The songs are the frozen blobs of `fixtures/music/`, so
//! these need no gbcli.

use std::path::PathBuf;
use std::time::Duration;

use ldh_apu::{Apu, Config, ROM_INIT_WRITES};
use ldh_interp::{Art, Interp, MusicEvent};
use ldh_ir::lir::SongArt;
use ldh_music::{Runtime, Song};
use ldh_player::{Live, Player};

const PERIOD: Duration = Duration::from_nanos(16_742_707);
const RATE: u32 = 44_100;
const NR51: u16 = 0xFF25;

/// Two songs, a tone on pulse two (which the scene owns, so the song may
/// not touch it), a pan change, and every `music` statement.
const WITH_SOUND: &str = "\
game G { target: dmg, edition: 1 }
use std.sound
song tune
song duet
var n: u8 = 0
scene S {
  voices pulse2
  every frame {
    n +%= 1
    if n == 2 { music tune }
    if n == 6 { sound.pulse(.two, sound.Tone(duty: .quarter, env: sound.Env(level: 12, way: .down, pace: 3)), sound.pitch(48)) }
    if n == 2 { sound.pan(.pulse2, .left) }
    if n == 30 { music pause }
    if n == 40 { music tune }
    if n == 50 { music rewind }
    if n == 60 { music duet }
    if n == 90 { music stop }
    if n == 91 { music tune }
  }
  loop { yield }
}
start S
";

/// The same statements in a program that never uses std.sound.
const WITHOUT_SOUND: &str = "\
game G { target: dmg, edition: 1 }
song tune
song duet
var n: u8 = 0
scene S {
  every frame {
    n +%= 1
    if n == 2 { music duet }
    if n == 30 { music pause }
    if n == 40 { music duet }
    if n == 90 { music stop }
  }
  loop { yield }
}
start S
";

fn blob(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/music")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn art(name: &str, blob: Vec<u8>) -> SongArt {
    SongArt {
        name: name.to_owned(),
        asm: String::new(),
        blob,
    }
}

fn songs() -> Vec<SongArt> {
    vec![
        art("tune", blob("statements-tune.blob")),
        art("duet", blob("statements-duet.blob")),
    ]
}

/// The rpg's two songs, the example that has no std.sound.
fn rpg_songs() -> Vec<SongArt> {
    vec![
        art("tune", blob("rpg-overworld-s.blob")),
        art("duet", blob("rpg-battle-s.blob")),
    ]
}

fn files(source: &str) -> Vec<ldh_syntax::Parse> {
    let parse = ldh_syntax::check("g.ldh", source);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    vec![parse]
}

fn live<'a>(checked: &'a ldh_check::Checked<'a>, songs: &[SongArt]) -> Live<'a> {
    Live::new(Player::new(Interp::new(checked).unwrap(), Art::default()))
        .with_audio(RATE)
        .with_songs(songs)
}

/// One tick as the by-hand reference makes it.
struct Hand {
    merged: Vec<(u16, u8)>,
    song: Vec<(u16, u8)>,
    pcm: Vec<i16>,
}

/// The reference: the interpreter's events and mask to a `Runtime`, its
/// effect writes to `observe` and then ahead of the song's, all to an APU.
/// `sound_init` is whether the ROM's start-up writes the mix.
fn by_hand(checked: &ldh_check::Checked<'_>, songs: &[SongArt], ticks: usize) -> Vec<Hand> {
    let mut interp = Interp::new(checked).unwrap();
    let sound_init = interp.has_sound();
    let mut runtime = Runtime::new(
        songs
            .iter()
            .map(|s| Song::from_blob(&s.blob).unwrap())
            .collect(),
    );
    if !sound_init {
        runtime.observe(NR51, 0xF3);
    }
    let mut apu = Apu::new(Config {
        sample_rate: RATE,
        sequencer_phase: 5_632,
        write_offset: 65_864,
    });
    (0..ticks)
        .map(|tick| {
            interp.tick(&[]).unwrap();
            for event in interp.music_events() {
                match *event {
                    MusicEvent::Play(s) => runtime.play(s),
                    MusicEvent::Pause => runtime.pause(),
                    MusicEvent::Rewind => runtime.rewind(),
                    MusicEvent::Stop => runtime.stop(),
                }
            }
            runtime.end_tick(interp.voice_mask());
            for &(a, v) in interp.sound_writes() {
                runtime.observe(a, v);
            }
            let song = runtime.frame().unwrap();
            let mut merged = if tick == 0 && sound_init {
                ROM_INIT_WRITES.to_vec()
            } else {
                Vec::new()
            };
            merged.extend_from_slice(interp.sound_writes());
            merged.extend_from_slice(&song);
            let mut pcm = Vec::new();
            apu.frame(&merged, &mut pcm);
            let skip = if tick == 0 && sound_init {
                ROM_INIT_WRITES.len()
            } else {
                0
            };
            Hand {
                merged: merged[skip..].to_vec(),
                song,
                pcm,
            }
        })
        .collect()
}

#[test]
fn a_songs_writes_follow_the_effects_and_its_pcm_is_the_apu_fed_by_hand() {
    let files = files(WITH_SOUND);
    let checked = ldh_check::check(&files);
    let mut live = live(&checked, &songs());
    let expected = by_hand(&checked, &songs(), 130);
    let (mut both, mut loud, mut song_ticks) = (0, false, 0);
    for (tick, want) in expected.iter().enumerate() {
        live.update(PERIOD).unwrap();
        assert_eq!(
            live.song_writes(),
            want.song.as_slice(),
            "song, tick {tick}"
        );
        assert_eq!(
            live.tick_writes(),
            want.merged.as_slice(),
            "all, tick {tick}"
        );
        assert_eq!(live.pcm(), want.pcm.as_slice(), "pcm, tick {tick}");
        both += usize::from(want.merged.len() > want.song.len() && !want.song.is_empty());
        song_ticks += usize::from(!want.song.is_empty());
        loud |= want.pcm.iter().any(|s| *s != 0);
    }
    assert!(song_ticks >= 4, "the songs write on several ticks");
    assert!(both >= 1, "a tick has effect writes ahead of the song's");
    assert!(loud, "a song is audible");
    assert!(live.music_error().is_none());
}

#[test]
fn the_effects_writes_come_first_in_a_tick_and_the_songs_after() {
    let files = files(WITH_SOUND);
    let checked = ldh_check::check(&files);
    let mut live = live(&checked, &songs());
    for _ in 0..2 {
        live.update(PERIOD).unwrap();
    }
    // Tick 1 (n == 2) starts the song and pans pulse two, which the effects
    // write as the tick's own NR51; the song's first frame follows it.
    let all = live.tick_writes();
    let song = live.song_writes();
    assert!(!song.is_empty(), "the song ticks");
    let effects = &all[..all.len() - song.len()];
    assert_eq!(&all[all.len() - song.len()..], song);
    assert!(
        effects.iter().any(|(a, _)| *a == NR51),
        "the pan, ahead of the song: {all:x?}"
    );
}

#[test]
fn an_effects_pan_reaches_the_drivers_shadow_of_nr51() {
    // The overworld song restarts the wave channel on its first frame, which
    // the driver does by reading NR51 back, clearing the wave's bits and
    // writing it, then writing it again. The tick's effect pans pulse two to
    // the left (bit 1 clear), so the driver's own NR51 writes keep that.
    let files = files(WITH_SOUND);
    let checked = ldh_check::check(&files);
    let mut live = live(&checked, &rpg_songs());
    let expected = by_hand(&checked, &rpg_songs(), 8);
    let mut seen = Vec::new();
    for (tick, want) in expected.iter().enumerate() {
        live.update(PERIOD).unwrap();
        assert_eq!(live.song_writes(), want.song.as_slice(), "tick {tick}");
        seen.extend(live.song_writes().iter().filter(|(a, _)| *a == NR51));
    }
    assert!(!seen.is_empty(), "the song writes NR51");
    assert!(
        seen.iter().all(|(_, v)| v & 0x02 == 0),
        "the song kept the effect's pan: {seen:x?}"
    );
}

#[test]
fn a_program_without_std_sound_starts_the_drivers_pan_at_the_boot_roms() {
    let files = files(WITHOUT_SOUND);
    let checked = ldh_check::check(&files);
    let mut live = live(&checked, &rpg_songs());
    let expected = by_hand(&checked, &rpg_songs(), 100);
    for (tick, want) in expected.iter().enumerate() {
        live.update(PERIOD).unwrap();
        assert_eq!(live.tick_writes(), want.merged.as_slice(), "tick {tick}");
        assert_eq!(live.pcm(), want.pcm.as_slice(), "pcm, tick {tick}");
    }
    // Not vacuous: the same program given the sound program's 0xFF start
    // would write differently somewhere.
    let mut interp = Interp::new(&checked).unwrap();
    let mut rt = Runtime::new(
        rpg_songs()
            .iter()
            .map(|s| Song::from_blob(&s.blob).unwrap())
            .collect(),
    );
    let mut ff = Vec::new();
    for _ in 0..100 {
        interp.tick(&[]).unwrap();
        for event in interp.music_events() {
            match *event {
                MusicEvent::Play(s) => rt.play(s),
                MusicEvent::Pause => rt.pause(),
                MusicEvent::Rewind => rt.rewind(),
                MusicEvent::Stop => rt.stop(),
            }
        }
        rt.end_tick(interp.voice_mask());
        ff.push(rt.frame().unwrap());
    }
    let f3: Vec<_> = expected.iter().map(|h| h.song.clone()).collect();
    assert_ne!(f3, ff, "the pan's start changes what the driver writes");
}

#[test]
fn a_song_a_player_cannot_read_is_said_and_the_game_plays_on() {
    let files = files(WITH_SOUND);
    let checked = ldh_check::check(&files);
    let mut live = live(
        &checked,
        &[
            art("tune", vec![1, 2, 3]),
            art("duet", blob("statements-duet.blob")),
        ],
    );
    for _ in 0..10 {
        live.update(PERIOD).unwrap();
    }
    let said = live.music_error().expect("a bad blob is named");
    assert!(said.contains("tune"), "{said}");
    assert!(live.song_writes().is_empty());
}

/// `tune`'s first pattern cell holds a note past the driver's table, which
/// the ROM answers with bytes that depend on its build.
fn faulting_tune() -> Vec<u8> {
    let mut blob = blob("statements-tune.blob");
    let word = |b: &[u8], at: usize| usize::from(u16::from_le_bytes([b[at], b[at + 1]]));
    let order = word(&blob, 3);
    let pattern = word(&blob, order);
    // Note 70 with a `00F` arpeggio, whose top step is note 85: a cell's own
    // note past 71 is no note, but an arpeggio step reads the table at it.
    blob[pattern] = 70;
    blob[pattern + 2] = 0x0F;
    blob
}

#[test]
fn a_fault_stops_the_song_and_says_so_without_a_panic() {
    let files = files(WITH_SOUND);
    let checked = ldh_check::check(&files);
    let bad = vec![
        art("tune", faulting_tune()),
        art("duet", blob("statements-duet.blob")),
    ];
    let mut live = live(&checked, &bad);
    let mut faulted_at = None;
    for tick in 0..120 {
        live.update(PERIOD).unwrap();
        if faulted_at.is_none() && live.music_error().is_some() {
            faulted_at = Some(tick);
        }
    }
    let at = faulted_at.expect("the note past the table stops the song");
    let said = live.music_error().unwrap();
    assert!(said.contains("note"), "{said}");
    assert!(said.contains("tune") || said.contains("song"), "{said}");
    // From the fault on, the song writes nothing more (after one frame that
    // silences its voices), and the game and its effects play on.
    assert!(live.song_writes().is_empty(), "later ticks");
    assert!(at < 10, "the first note is on tick 2's frame: {at}");
    assert_eq!(live.ticks(), 120);
}

#[test]
fn a_fault_silences_what_the_song_was_playing() {
    let files = files(WITH_SOUND);
    let checked = ldh_check::check(&files);
    // The first `music tune` faults at its first frame.
    let bad = vec![
        art("tune", faulting_tune()),
        art("duet", blob("statements-duet.blob")),
    ];
    let mut live = live(&checked, &bad);
    let mut last_song_frame = Vec::new();
    for _ in 0..8 {
        live.update(PERIOD).unwrap();
        if !live.song_writes().is_empty() {
            last_song_frame = live.song_writes().to_vec();
        }
    }
    assert!(live.music_error().is_some());
    assert!(
        !last_song_frame.is_empty(),
        "the stopping frame writes the silence that ends the song's voices"
    );
}
