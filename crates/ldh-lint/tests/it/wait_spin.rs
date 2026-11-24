//! L-WAIT-UNTIL-SPIN (08 Revision 1881; paint DX): `loop { wait until
//! pressed.a || pressed.b … }` with no other wait. A button reads the same
//! all tick, so once the condition holds the loop comes round to it again
//! in the same tick, and never leaves it.

use crate::support::{GAME, one, silent};

const CODE: &str = "L-WAIT-UNTIL-SPIN";

fn scene(body: &str) -> String {
    format!("{GAME}var n: u8 = 0\nscene S {{\n  loop {{\n{body}  }}\n}}\nstart S\n")
}

#[test]
fn a_loop_whose_only_wait_is_on_buttons_spins_once_it_holds() {
    let d = one(
        &scene("    wait until pressed.a || pressed.b\n    n += 1\n"),
        CODE,
    );
    assert_eq!(
        d.message,
        "wait until pressed.a || pressed.b at :5 reads only buttons, which hold all tick, so once it holds the loop around it never leaves the tick"
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some("end the loop's body with yield, so it comes round once a tick")
    );
}

#[test]
fn held_released_and_negated_buttons_spin_alike() {
    one(&scene("    wait until held.left\n    n += 1\n"), CODE);
    one(&scene("    wait until released.a\n    n += 1\n"), CODE);
    one(
        &scene("    wait until !held.a && !held.b\n    n += 1\n"),
        CODE,
    );
}

#[test]
fn a_loop_that_waits_again_or_reads_more_than_buttons_is_not_flagged() {
    // The remedy's form, and any other wait on a path of the body.
    silent(
        &scene("    wait until pressed.a\n    n += 1\n    yield\n"),
        CODE,
    );
    silent(
        &scene("    wait until pressed.a\n    n += 1\n    wait 1\n"),
        CODE,
    );
    silent(
        &scene("    wait until pressed.a\n    if n > 3 {\n      wait 2\n    }\n"),
        CODE,
    );
    // A condition the body can change, or that is not a button.
    silent(&scene("    wait until n > 0\n    n -= 1\n"), CODE);
    silent(
        &scene("    wait until pressed.a && n < 9\n    n += 1\n"),
        CODE,
    );
    // The loop can end.
    silent(&scene("    wait until pressed.a\n    goto S\n"), CODE);
    // A `wait press` waits for the next press, a tick at least.
    silent(&scene("    wait press a\n    n += 1\n"), CODE);
}

/// An actor's loop that ends with `kill` leaves (rv279 F1): the loop is not
/// a spin.
#[test]
fn a_loop_that_kills_its_actor_leaves() {
    silent(
        &format!(
            "{GAME}var n: u8 = 0\nactor Mine 8x8 {{\n  loop {{\n    wait until pressed.a\n    n += 1\n    if n > 3 {{\n      kill\n    }}\n  }}\n}}\nscene S {{\n  spawn Mine()\n  wait 1\n}}\nstart S\n"
        ),
        CODE,
    );
}
