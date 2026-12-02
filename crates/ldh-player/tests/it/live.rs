//! The frame loop: keys and elapsed time in, a frame out only when a tick
//! completed.

use std::time::Duration;

use ldh_interp::{Art, Interp, RunError};
use ldh_ir::Button;
use ldh_player::{Key, Live, MAX_CATCH_UP, Player};

const PERIOD: Duration = Duration::from_nanos(16_742_707);

/// Counts up while A is held; the u8 overflows at 256, a debug check.
const SOURCE: &str = "\
game G { target: dmg, edition: 1 }
var n: u8 = 0
scene S {
  loop {
    text \"{n}\" at (1, 1)
    if held.a { n += 1 }
    wait 1
  }
}
start S
";

fn files() -> Vec<ldh_syntax::Parse> {
    let parse = ldh_syntax::check("g.ldh", SOURCE);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    vec![parse]
}

fn live<'a>(checked: &'a ldh_check::Checked<'a>) -> Live<'a> {
    Live::new(Player::new(Interp::new(checked).unwrap(), Art::default()))
}

#[test]
fn a_frame_comes_out_only_when_a_tick_completed() {
    let files = files();
    let checked = ldh_check::check(&files);
    let mut live = live(&checked);
    assert!(live.update(Duration::from_millis(1)).unwrap().is_none());
    assert_eq!(live.ticks(), 0);
    assert!(live.update(PERIOD).unwrap().is_some());
    assert_eq!(live.ticks(), 1);
    // The same instant again is no new frame.
    assert!(live.update(Duration::ZERO).unwrap().is_none());
    assert_eq!(live.ticks(), 1);
}

#[test]
fn a_late_host_gets_one_frame_for_its_catch_up_and_a_stall_is_bounded() {
    let files = files();
    let checked = ldh_check::check(&files);
    let mut live = live(&checked);
    assert!(live.update(PERIOD * 3).unwrap().is_some());
    assert_eq!(live.ticks(), 3);
    assert!(live.update(Duration::from_secs(30)).unwrap().is_some());
    assert_eq!(live.ticks(), 3 + MAX_CATCH_UP);
    assert!(live.update(Duration::ZERO).unwrap().is_none());
}

#[test]
fn keys_reach_the_game_through_the_map() {
    let files = files();
    let checked = ldh_check::check(&files);
    let mut pressed = live(&checked);
    let mut idle = live(&checked);
    pressed.key(Key::X, true);
    assert_eq!(pressed.held(), vec![Button::A]);
    let mut a = None;
    let mut b = None;
    for _ in 0..5 {
        a = pressed.update(PERIOD).unwrap();
        b = idle.update(PERIOD).unwrap();
    }
    assert_ne!(a.unwrap().shades, b.unwrap().shades);
    pressed.key(Key::X, false);
    assert!(pressed.held().is_empty());
}

#[test]
fn opposing_keys_hold_the_newer_one() {
    let files = files();
    let checked = ldh_check::check(&files);
    let mut live = live(&checked);
    live.key(Key::Left, true);
    live.key(Key::Right, true);
    assert_eq!(live.held(), vec![Button::Right]);
    live.key(Key::Right, false);
    assert_eq!(live.held(), vec![Button::Left]);
}

#[test]
fn a_run_error_ends_the_loop_with_its_error() {
    let files = files();
    let checked = ldh_check::check(&files);
    let mut live = live(&checked);
    live.key(Key::X, true);
    let mut ended = None;
    for _ in 0..300 {
        match live.update(PERIOD) {
            Ok(_) => {}
            Err(e) => {
                ended = Some(e);
                break;
            }
        }
    }
    assert!(matches!(ended, Some(RunError::Debug { .. })), "{ended:?}");
}

#[test]
fn wait_is_the_time_to_the_next_tick() {
    let files = files();
    let checked = ldh_check::check(&files);
    let mut live = live(&checked);
    let full = live.wait();
    assert!(full > Duration::from_millis(16) && full < Duration::from_millis(17));
    live.update(PERIOD / 2).unwrap();
    assert!(live.wait() < full);
}
