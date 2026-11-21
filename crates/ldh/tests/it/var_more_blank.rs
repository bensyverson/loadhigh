//! The A that answers a say's last page clears ▼'s tile in a variable
//! font (04 §7, Revision 1250): `ldh test --on both` compares the screen
//! after each tick with the interpreter's, owned tiles' pixels included
//! (ldh-interp say_more_blank.rs is the interpreter's half).

use crate::rv211_probes::{agrees, font, game, screens};

/// A say at `max`, then a text, answered by A, the screen compared before
/// the press, in its tick and the tick after.
#[test]
fn a_variable_says_last_a_clears_its_more_on_both() {
    let body = "scene S {
  messages rows 2 at row 16 font talk
  await say \"HI HI\" speed max
  done = 1
  loop { yield }
}";
    let test = format!(
        "{}  press a\n{}  tick 1\n{}",
        screens("before", 3),
        screens("at", 1),
        screens("after", 2)
    );
    agrees("more_blank", &font(""), &game(body, &test));
}

/// A say's last page of two, the first page's ▼ answered (it stays until
/// the page turns), then the last page's.
#[test]
fn a_variable_says_pages_agree_around_each_a() {
    let line = vec!["HI"; 13].join(" ");
    let body = format!(
        "scene S {{
  messages rows 2 at row 16 font talk
  await say \"{line} {line} H\" speed max
  done = 1
  loop {{ yield }}
}}"
    );
    let mut test = screens("typed", 4);
    for k in 0..2 {
        test.push_str("  press a\n");
        test.push_str(&screens(&format!("a{k}"), 1));
        test.push_str("  tick 1\n");
        test.push_str(&screens(&format!("b{k}"), 3));
    }
    agrees("more_blank_pages", &font(""), &game(&body, &test));
}

/// The tile's write needs 16 + E of the share, which the scene's texts
/// (a 128-glyph and a 19-glyph one, 133 + 24 of the 157) leave too little
/// of for six ticks: the say waits, answered, then ends.
#[test]
fn a_variable_clear_that_waits_for_room_agrees() {
    let long = "A".repeat(128);
    let body = format!(
        "var t: u8 = 0
actor Talker 8x8 {{
  await say \"HI\" speed max
  done = 1
  loop {{ yield }}
}}
scene S {{
  messages rows 2 at row 16 font talk
  spawn Talker(pos: (0, 0))
  loop {{
    t += 1
    if t > 4 && t < 12 {{
      text \"{long}\" at (0, 0) on bg
      text \"BBBBBBBBBBBBBBBBBBB\" at (0, 6) on bg
    }}
    yield
  }}
}}"
    );
    let mut test = screens("w", 5);
    test.push_str("  press a\n");
    test.push_str(&screens("x", 12));
    agrees("more_blank_room", &font(""), &game(&body, &test));
}
