//! The suggestions of the diagnostics audit ▸ Part 1 §2, Numbers and
//! types: each is left by plain `ldh fix`, applied by `--all`, and the
//! game then checks without its code.

use ldh_diag::Code;

use crate::support::{suggested, suggestions_of};

#[test]
fn an_rng_seeded_0_is_seeded_1() {
    let src = "rng dice seeded 0\nscene Main { }\n";
    assert_eq!(
        suggested(Code::RngSeedZero, src),
        "rng dice seeded 1\nscene Main { }\n"
    );
}

#[test]
fn a_tests_seed_0_is_seed_1() {
    let src = "scene T { }\ntest T \"t\" {\n  seed 0\n  tick 1\n}\n";
    assert_eq!(
        suggested(Code::RngSeedZero, src),
        "scene T { }\ntest T \"t\" {\n  seed 1\n  tick 1\n}\n"
    );
}

#[test]
fn an_unread_let_of_a_call_with_no_result_is_the_call() {
    let src = "var n: u8 = 0\nproc bump() { n += 1 }\nscene Main {\n  let x = bump()\n  n = 2\n}\n";
    assert_eq!(
        suggested(Code::NoResult, src),
        "var n: u8 = 0\nproc bump() { n += 1 }\nscene Main {\n  bump()\n  n = 2\n}\n"
    );
}

#[test]
fn a_read_let_of_a_call_with_no_result_takes_no_edit() {
    let src = "var n: u8 = 0\nproc bump() { n += 1 }\nscene Main {\n  let x = bump()\n  n = x\n}\n";
    assert_eq!(suggestions_of(Code::NoResult, src), 0);
}

#[test]
fn a_seamless_fade_of_0_is_clamped_to_1() {
    let src = "scene A {\n  goto B seamless fade 0\n}\nscene B { }\n";
    assert_eq!(
        suggested(Code::CountRange, src),
        "scene A {\n  goto B seamless fade 1\n}\nscene B { }\n"
    );
}

#[test]
fn a_seamless_fade_past_255_is_clamped_to_255() {
    let src = "scene A {\n  goto B seamless fade 99999999999999999999999\n}\nscene B { }\n";
    assert_eq!(
        suggested(Code::CountRange, src),
        "scene A {\n  goto B seamless fade 255\n}\nscene B { }\n"
    );
}

#[test]
fn an_sfx_length_of_0_is_clamped_to_1() {
    let src = "sfx blip: tone E6 for 0\nscene Main { play blip }\n";
    assert_eq!(
        suggested(Code::CountRange, src),
        "sfx blip: tone E6 for 1\nscene Main { play blip }\n"
    );
}

fn shot_boss(handler: &str) -> String {
    format!(
        "game G {{ target: dmg, edition: 1 }}\nactor Shot 8x8 {{\n}}\nactor Boss 8x8 {{\n  hp: u8 = 3\n{handler}  when hp == 0 {{\n    kill\n  }}\n}}\nscene S {{\n  spawn Boss()\n  spawn Shot()\n  loop {{\n    wait 1\n  }}\n}}\nstart S\n"
    )
}

#[test]
fn an_unguarded_decrement_saturates() {
    let src = shot_boss("  on hit Shot as s {\n    kill s\n    hp -= 1\n  }\n");
    assert_eq!(
        suggested(Code::CounterWrap, &src),
        shot_boss("  on hit Shot as s {\n    kill s\n    hp -|= 1\n  }\n")
    );
}
