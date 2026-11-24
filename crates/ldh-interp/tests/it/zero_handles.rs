//! A handle place no initializer reaches holds what the ROM's zero byte
//! names (04 Revision 1370, corrected by review rv245 F4, leaf `dLvb8C`):
//! a `picture`, `map` or `palette` is numbered from 0 on the ROM, so its
//! zero is the first of its kind; an `sfx` or a `song` is numbered from 1
//! (ldh-lower sfx_handles.rs and songs.rs ▸ number), so its zero names
//! none: it equals no sound or song, a `play` of it plays nothing and a
//! `music` of it does nothing.

use ldh_interp::{Control, STEPS_PER_TICK, TestOptions, TestOutcome, run_tests};

use crate::support::{check, parse_clean};

fn outcome(source: &str) -> TestOutcome {
    let files = parse_clean("t.ldh", source);
    let checked = check(&files);
    let errors: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    let options = TestOptions {
        only: None,
        step_budget: STEPS_PER_TICK,
    };
    let mut reports = run_tests(&checked, &options, &mut || Control::Go)
        .unwrap()
        .reports;
    assert_eq!(reports.len(), 1);
    reports.remove(0).outcome
}

fn passes(source: &str) {
    let o = outcome(source);
    assert!(matches!(o, TestOutcome::Passed), "{o:?}");
}

const SOUNDS: &str = "\
game Zero { target: dmg, edition: 1 }
sfx blip: tone E6 to A6 for 4
sfx bloop: tone G5 for 3
var ss: sfx[2]
var same: u8 = 9
scene S {
  wait 1
  let s = ss[1]
  same = if s == blip { 1 } else if s == bloop { 2 } else { 0 }
  play s
  loop { yield }
}
start S
";

#[test]
fn a_zero_sfx_is_no_sound_and_plays_nothing() {
    passes(&format!(
        "{SOUNDS}\ntest Z \"none\" {{\n  tick 2\n  expect same == 0\n  \
         expect !played(blip) && !played(bloop)\n}}\n"
    ));
}

/// A zero beside a set handle: the set one still plays.
#[test]
fn a_set_sfx_handle_still_plays() {
    let src = SOUNDS.replace("var ss: sfx[2]", "var ss: sfx[2] = [bloop, blip]");
    passes(&format!(
        "{src}\ntest Z \"blip\" {{\n  tick 2\n  expect same == 1\n  expect played(blip)\n}}\n"
    ));
}

const SONGS: &str = "\
game Zero { target: dmg, edition: 1 }
song tune
song theme
var t: song
var same: u8 = 9
scene S {
  same = if t == tune { 1 } else if t == theme { 2 } else { 0 }
  wait 1
  music t
  wait 1
  music theme
  wait 1
  music t
  loop { yield }
}
start S
";

fn music(source: &str, ticks: u32) -> Vec<(Option<String>, ldh_ir::MusicState)> {
    let files = parse_clean("t.ldh", source);
    let checked = check(&files);
    let input = ldh_ir::Input {
        ticks,
        keys: Vec::new(),
        pokes: Vec::new(),
    };
    ldh_interp::trace(&checked, &input)
        .expect("the interpreter runs it")
        .iter()
        .map(|r| {
            let m = r.music.as_ref().expect("a song program traces its music");
            (m.song.clone(), m.state)
        })
        .collect()
}

/// `music` of a zero song neither starts a song nor stops the one that
/// plays: the current song continues, as a `play` of a zero `sfx` leaves
/// the sounding effect. The ROM holds no song handle in a place it leaves
/// at zero yet (ldh-oracle zero_handles.rs pins that), so its `MusicPlay`
/// never meets song 0.
#[test]
fn a_zero_song_is_no_song_and_music_of_it_does_nothing() {
    use ldh_ir::MusicState::{Playing, Stopped};
    let theme = Some("theme".to_string());
    assert_eq!(
        music(SONGS, 4),
        [
            (None, Stopped),
            (None, Stopped),
            (theme.clone(), Playing),
            (theme, Playing),
        ]
    );
    passes(&format!(
        "{SONGS}\ntest Z \"none\" {{\n  tick 1\n  expect same == 0\n}}\n"
    ));
}

/// A picture's zero is the first picture in the typed AST's order, by
/// name, which the ROM's zero byte indexes (ldh-lower blits.rs ▸
/// picture_index), whichever is declared first.
#[test]
fn a_zero_picture_is_the_first_by_name() {
    let src = r#"game Zero { target: dmg, edition: 1 }
picture zeta 8x8 from "zeta.pixels"
picture alpha 8x8 from "alpha.pixels"
var ps: picture[2]
var same: u8 = 9
scene S {
  let p = ps[1]
  same = if p == alpha { 1 } else if p == zeta { 2 } else { 0 }
  wait 1
}
start S

test Z "alpha" {
  tick 1
  expect same == 1
}
"#;
    passes(src);
}
