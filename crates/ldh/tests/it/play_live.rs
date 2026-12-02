//! `ldh play` (leaf UtnZJv): the player library driven as the window
//! drives it, held to `ldh run --shot`; and the verb's refusals, which come
//! before any window opens. The window itself is not tested: it cannot
//! open headless (crates/ldh/src/window.rs is a thin adapter).
//!
//! The cases that convert art need gbcli: `LDH_GBCLI`, else a sibling
//! checkout's debug build; without one they say so and pass.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Duration;

use ldh::live::{self, LiveArgs};
use ldh_help::help;
use ldh_player::{KEY_MAP, Key};

use crate::unit_png::decode;

/// One frame's period, a nanosecond over, so each update owes one tick.
const PERIOD: Duration = Duration::from_nanos(16_742_707);

fn gbcli() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("LDH_GBCLI") {
        return Some(PathBuf::from(p));
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .map(|a| a.join("gbcli/target/debug/gbcli"))
        .find(|p| p.is_file())
}

fn pong() -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/pong")
        .to_str()
        .unwrap()
        .to_owned()
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("play-live")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn ldh_bin(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("the ldh binary runs")
}

fn text(b: &[u8]) -> String {
    String::from_utf8(b.to_vec()).unwrap()
}

/// Pong played live for 150 ticks: Start at tick 5, Down from tick 100.
/// The same script as `--keys 'START@5 -START@6 DOWN@100'`.
#[test]
fn pong_played_live_is_pong_run_with_a_shot() {
    let Some(gbcli) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("parity");
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args([
            "run",
            &pong(),
            "--logic-ticks",
            "150",
            "--keys",
            "START@5 -START@6 DOWN@100",
            "--shot",
            "out.png",
        ])
        .current_dir(&dir)
        .env("LDH_GBCLI", &gbcli)
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let (w, h, want) = decode(&fs::read(dir.join("out.png")).unwrap());
    assert_eq!((w, h), (160, 144));

    let args = LiveArgs {
        path: Some(pong()),
        ..LiveArgs::default()
    };
    let got = live::open(&gbcli, &args, |live| {
        let mut last = None;
        for tick in 0..150u32 {
            match tick {
                5 => live.key(Key::Enter, true),
                6 => live.key(Key::Enter, false),
                100 => live.key(Key::Down, true),
                _ => {}
            }
            let frame = live.update(PERIOD).expect("pong runs");
            assert!(frame.is_some(), "tick {tick} drew a frame");
            last = frame;
        }
        assert_eq!(live.ticks(), 150);
        Ok(last.unwrap())
    })
    .unwrap();

    assert_eq!(got.shades, want, "the live frame is the shot's");
    // Not a blank screen: Pong's field is on it, so the match means something.
    assert!(got.shades.iter().any(|s| *s != 0), "a blank frame");
    // The paddle moved: held Down changed the picture from the idle run.
    let idle = live::open(&gbcli, &args, |live| {
        let mut last = None;
        for tick in 0..150u32 {
            match tick {
                5 => live.key(Key::Enter, true),
                6 => live.key(Key::Enter, false),
                _ => {}
            }
            last = live.update(PERIOD).expect("pong runs");
        }
        Ok(last.unwrap())
    })
    .unwrap();
    assert_ne!(got.shades, idle.shades, "Down moves a paddle");
}

fn shmup() -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/shmup")
        .to_str()
        .unwrap()
        .to_owned()
}

/// The shmup's title plays its theme with no key pressed: a native `Live`
/// carries it in `pcm()`, the songs converted by gbcli, so a later native
/// audio output has only to play it.
#[test]
fn a_game_with_a_song_played_live_carries_its_music_in_the_pcm() {
    let Some(gbcli) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let args = LiveArgs {
        path: Some(shmup()),
        ..LiveArgs::default()
    };
    let (loud, song_ticks, error) = live::open(&gbcli, &args, |live| {
        let (mut loud, mut song_ticks) = (0, 0);
        for _ in 0..120 {
            live.update(PERIOD).expect("the shmup runs");
            loud += usize::from(live.pcm().iter().any(|s| *s != 0));
            song_ticks += usize::from(!live.song_writes().is_empty());
        }
        Ok((loud, song_ticks, live.music_error().map(str::to_owned)))
    })
    .unwrap();
    assert!(song_ticks > 0, "the driver wrote registers");
    assert!(loud > 20, "the theme is audible: {loud} loud ticks");
    assert_eq!(error, None);
}

#[test]
fn a_game_that_does_not_check_does_not_open_a_window() {
    let dir = scratch("bad");
    fs::write(
        dir.join("g.ldh"),
        "var hp: u8 = 30\nproc heal(t: u16) {\n  hp = t\n}\n",
    )
    .unwrap();
    let o = ldh_bin(&dir, &["play", "g.ldh"]);
    assert_eq!(o.status.code(), Some(4), "{}", text(&o.stderr));
    assert!(
        text(&o.stderr).contains("does not check"),
        "{}",
        text(&o.stderr)
    );
}

#[test]
fn a_missing_path_is_unreadable_and_opens_nothing() {
    let dir = scratch("missing");
    let o = ldh_bin(&dir, &["play", "nowhere"]);
    assert_eq!(o.status.code(), Some(4), "{}", text(&o.stderr));
}

#[test]
fn bad_flags_are_usage_errors_before_anything_opens() {
    let dir = scratch("usage");
    for args in [
        &["play", "--scale", "0"][..],
        &["play", "--scale", "9"][..],
        &["play", "--scale", "big"][..],
        &["play", "--scale"][..],
        &["play", "--nonsense"][..],
        &["play", "a", "b"][..],
        &["play", "--rand-seed", "0"][..],
        &["play", "--keys", "A@1"][..],
    ] {
        let o = ldh_bin(&dir, args);
        assert_eq!(o.status.code(), Some(2), "{args:?}: {}", text(&o.stderr));
    }
}

/// The page names every key of the map, as the library's table has it.
#[test]
fn the_help_page_documents_every_key_of_the_map() {
    let Ok(page) = help(&["play"]) else {
        panic!("ldh help play is a verb page");
    };
    let page = page.text();
    for (key, button) in KEY_MAP {
        let line = match button.word() {
            "up" | "down" | "left" | "right" => continue,
            word => format!("{} is {}", key.label(), word),
        };
        assert!(
            page.to_lowercase().contains(&line.to_lowercase()),
            "{line}: {page}"
        );
    }
    for dpad in ["Up", "Down", "Left", "Right"] {
        assert!(page.contains(dpad), "{dpad}");
    }
    // `ldh play --help` is that page.
    let dir = scratch("help");
    let o = ldh_bin(&dir, &["play", "--help"]);
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(text(&o.stdout), page);
}
