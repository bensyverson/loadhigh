//! The player steps an interpreter by ticks and draws once per step.

use ldh_interp::{Art, Interp};
use ldh_ir::Button;
use ldh_player::Player;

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

fn checked_source() -> Vec<ldh_syntax::Parse> {
    let parse = ldh_syntax::check("g.ldh", SOURCE);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    vec![parse]
}

#[test]
fn a_step_runs_its_ticks_and_draws_what_the_interpreter_draws() {
    let files = checked_source();
    let checked = ldh_check::check(&files);
    let mut player = Player::new(Interp::new(&checked).unwrap(), Art::default());
    assert_eq!(player.ticks(), 0);

    // The same ticks on a bare interpreter are the reference.
    let mut bare = Interp::new(&checked).unwrap();
    bare.tick(&[Button::A]).unwrap();
    bare.tick(&[Button::A]).unwrap();
    bare.tick(&[Button::A]).unwrap();
    let want = bare.frame(&Art::default());

    let got = player.step(3, &[Button::A]).unwrap();
    assert_eq!(player.ticks(), 3);
    assert_eq!(got.shades, want.shades);
}

#[test]
fn held_buttons_reach_the_game() {
    let files = checked_source();
    let checked = ldh_check::check(&files);
    let mut held = Player::new(Interp::new(&checked).unwrap(), Art::default());
    let mut idle = Player::new(Interp::new(&checked).unwrap(), Art::default());
    let a = held.step(5, &[Button::A]).unwrap();
    let b = idle.step(5, &[]).unwrap();
    assert_ne!(a.shades, b.shades, "n counts only while A is held");
}

#[test]
fn zero_ticks_draws_the_frame_as_it_stands() {
    let files = checked_source();
    let checked = ldh_check::check(&files);
    let mut player = Player::new(Interp::new(&checked).unwrap(), Art::default());
    player.step(2, &[]).unwrap();
    let again = player.step(0, &[]).unwrap();
    assert_eq!(player.ticks(), 2);
    assert_eq!(again.shades.len(), 160 * 144);
}
