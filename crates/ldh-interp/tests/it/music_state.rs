//! The interpreter's music (04 §7a ▸ Music, Revision 1369; leaves 3AYbrv
//! and u2Q8ay): it models the state, not the driver. `music NAME` makes
//! NAME the current song and plays it, continuing it when it already is
//! the current song (playing or paused); `pause` keeps the song and its
//! place; `rewind` restarts the current song in the state it is in, which
//! the state does not show; `stop` ends the song. The trace carries
//! `music: {song, state}` only in a program that declares a `song`, so a
//! program with none traces as before.

use ldh_ir::{Input, MusicState, TraceRecord};

fn records(source: &str, ticks: u32) -> Vec<TraceRecord> {
    let parse = ldh_syntax::check("music.ldh", source);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let files = [parse];
    let checked = ldh_check::check(&files);
    let errors: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| d.message.clone())
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    let input = Input {
        ticks,
        keys: Vec::new(),
        pokes: Vec::new(),
    };
    ldh_interp::trace(&checked, &input).expect("the interpreter runs it")
}

/// Each record's music as (song, state).
fn states(rs: &[TraceRecord]) -> Vec<(Option<String>, MusicState)> {
    rs.iter()
        .map(|r| {
            let m = r.music.as_ref().expect("a song program traces its music");
            (m.song.clone(), m.state)
        })
        .collect()
}

/// Every statement in turn, one a tick; `t` holds a song by handle.
const STEPS: &str = "game G { target: dmg, edition: 1 }
song tune
song theme
var n: u8 = 0
var t: song = theme
scene S {
  every frame {
    n +%= 1
    if n == 2 { music tune }
    if n == 3 { music pause }
    if n == 4 { music tune }
    if n == 5 { music t }
    if n == 6 { music pause }
    if n == 7 { music rewind }
    if n == 8 { music theme }
    if n == 9 { music stop }
    if n == 10 { music rewind }
    if n == 11 { music pause }
    if n == 12 { music theme }
    if n == 13 {
      music stop
      music tune
    }
  }
  loop { yield }
}
start S
";

#[test]
fn each_music_statement_moves_the_state_as_04_says() {
    use MusicState::{Paused, Playing, Stopped};
    let rs = records(STEPS, 14);
    let s = |song: Option<&str>, state| (song.map(str::to_owned), state);
    // `rs[k]` is the state after tick k, whose `n` is k + 1.
    let want = [
        s(None, Stopped),          // n 1
        s(Some("tune"), Playing),  // music tune
        s(Some("tune"), Paused),   // music pause keeps the song
        s(Some("tune"), Playing),  // music tune resumes it
        s(Some("theme"), Playing), // music t: another song, by handle
        s(Some("theme"), Paused),
        s(Some("theme"), Paused),  // rewind: a paused song stays paused
        s(Some("theme"), Playing), // music theme resumes it
        s(None, Stopped),          // stop ends it
        s(None, Stopped),          // rewind with no song: nothing
        s(None, Stopped),          // pause with no song: nothing
        s(Some("theme"), Playing),
        s(Some("tune"), Playing), // stop, then another song, in one tick
        s(Some("tune"), Playing),
    ];
    assert_eq!(states(&rs), want);
}

/// The music is the run's, not a scene's: a scene that starts while a
/// song plays keeps it playing.
#[test]
fn a_scene_start_keeps_the_song() {
    let src = "game G { target: dmg, edition: 1 }
song tune
var n: u8 = 0
scene A {
  music tune
  every frame {
    n +%= 1
    if n == 3 { goto B }
  }
  loop { yield }
}
scene B {
  loop { yield }
}
start A
";
    let rs = records(src, 6);
    let last = rs.last().unwrap();
    assert_eq!(last.scene, "B");
    let m = last.music.as_ref().unwrap();
    assert_eq!(
        (m.song.as_deref(), m.state),
        (Some("tune"), MusicState::Playing)
    );
}

/// A program that declares no `song` has no `music` in its records, and
/// its `music stop` and `pause` change nothing a record shows.
#[test]
fn a_program_with_no_song_traces_no_music() {
    let src = "game G { target: dmg, edition: 1 }
var n: u8 = 0
scene S {
  every frame {
    n +%= 1
    if n == 2 { music pause }
    if n == 3 { music rewind }
    if n == 4 { music stop }
  }
  loop { yield }
}
start S
";
    let rs = records(src, 6);
    assert!(rs.iter().all(|r| r.music.is_none()));
    assert!(!rs[3].to_json_line().contains("\"music\":"));
}

/// The record's `music` reads and writes back as written: the song by
/// name, or null, and the state by name.
#[test]
fn the_music_record_round_trips() {
    let rs = records(STEPS, 4);
    let line = rs[2].to_json_line();
    assert!(
        line.contains(r#""music": {"song": "tune", "state": "paused"}"#),
        "{line}"
    );
    assert_eq!(TraceRecord::from_json_line(&line).unwrap(), rs[2]);
    let first = rs[0].to_json_line();
    assert!(
        first.contains(r#""music": {"song": null, "state": "stopped"}"#),
        "{first}"
    );
}
