//! Leaf APjnE0: a variable-font say at `max` types at most 12 letters a
//! step (ldh-ir lir ▸ VAR_STEP_LETTERS; 04 §7 ▸ Speed, Revision 1300), so a
//! font of 1 px letters, whose letters mostly reach no new tile and cost no
//! share, fits the frame however its words fall across the ticks; and the
//! ROM types the same letters in the same ticks as the interpreter.

use crate::rv209_probes::{agrees, fits_the_frame, game, ragged, screens};

/// `n`-letter words of rv209's 1 px `a`, as many as a say shows (128
/// glyphs), at most 6.
fn words(n: usize) -> String {
    vec!["a".repeat(n); 6.min(129 / (n + 1))].join(" ")
}

fn fits(n: usize, every: u32) -> Option<u64> {
    fits_the_frame(&format!("cap{n}p{every}"), &words(n), every)
}

// tri73's worst cases on a4956a8b (1040 per mille), and the ends of the
// sweep; the whole sweep is prerelease_every_word_length_fits_the_frame.
#[test]
fn twenty_letter_words_fit_the_frame() {
    fits(20, 10);
}

#[test]
fn twenty_three_letter_words_fit_the_frame() {
    fits(23, 13);
}

#[test]
fn ten_and_thirty_letter_words_fit_the_frame() {
    fits(10, 7);
    fits(30, 7);
}

/// Every word length 10 to 30, paged by A every 7, 10 and 13 ticks: no
/// tick over the frame.
#[test]
#[ignore = "pre-release: 63 ROM measures, about a minute"]
fn prerelease_every_word_length_fits_the_frame() {
    let cases: Vec<(usize, u32)> = (10..=30)
        .flat_map(|n| [7, 10, 13].map(|p| (n, p)))
        .collect();
    let worst = std::thread::scope(|s| {
        let jobs: Vec<_> = cases
            .chunks(8)
            .map(|chunk| s.spawn(move || chunk.iter().filter_map(|&(n, p)| fits(n, p)).max()))
            .collect();
        jobs.into_iter().filter_map(|j| j.join().unwrap()).max()
    });
    eprintln!("worst of the sweep: {worst:?} per mille");
}

/// A scene typing `say` after a yield, a screen after each of `ticks`
/// ticks, compared on both sides.
fn capped(name: &str, say: &str, ticks: u32, presses: &str) {
    let body = format!(
        "scene S {{
  messages rows 2 at row 16 font talk
  yield
  {say}
  done = 1
  loop {{ yield }}
}}"
    );
    let test = format!("{}{presses}", screens("c", ticks));
    agrees(name, &ragged(), &game(&body, &test));
}

/// 100 `a`s, 12 a tick.
#[test]
fn the_cap_agrees_on_a_line_of_one_pixel_letters() {
    capped(
        "line",
        &format!("await say \"{}\" speed max", "a".repeat(100)),
        11,
        "",
    );
}

/// The cap ending a step at a line's end (72 `a`s are 6 steps exactly)
/// and running across it (71), the next line in 6 px `H`s.
#[test]
fn the_cap_agrees_at_and_across_a_line_end() {
    for n in [71, 72] {
        let say = format!(
            "await say \"{} {}\" speed max",
            "a".repeat(n),
            "H".repeat(12)
        );
        capped(&format!("end{n}"), &say, 9, "");
    }
}

/// 8 px `h`s between `a`s make the step leave VtRun for a new tile and
/// come back, its letters left clamped by the cap each time. (A letter the
/// font lacks, which the cap counts too, reaches no ROM yet: the checker
/// refuses one in a literal, and a variable-font say with holes is not
/// lowered; ldh-interp's max_letters.rs tests it.)
#[test]
fn the_cap_agrees_with_wide_letters_between() {
    let mixed = format!("await say \"{}\" speed max", "haaaaaaaaa".repeat(12));
    capped("mixed", &mixed, 13, "");
}

/// A paced say rushed by A at its third tick, then the next page turned.
#[test]
fn the_cap_agrees_on_a_rushed_say() {
    let say = format!("await say \"{}\" speed 1", words(20));
    let presses = format!(
        "  press a\n{}  press a\n{}",
        screens("r", 8),
        screens("s", 10)
    );
    capped("rushed", &say, 3, &presses);
}

/// Two says typing at once, the actor's and the scene's: each step has
/// its own cap.
#[test]
fn the_cap_agrees_on_two_says_at_once() {
    let body = format!(
        "actor Talker 8x8 {{
  await say \"{}\" speed max
  loop {{ yield }}
}}
scene S {{
  messages rows 2 at row 16 font talk
  yield
  spawn Talker(pos: (0, 0))
  await say \"{}\" speed max
  done = 1
  loop {{ yield }}
}}",
        words(12),
        words(15)
    );
    let test = screens("t", 12) + "  press a\n  tick 1\n" + &screens("u", 12);
    agrees("two", &ragged(), &game(&body, &test));
}
