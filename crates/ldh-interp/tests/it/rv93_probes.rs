//! Review rv93's probes of commit 7e36dc48 (05 Revision 47) through the
//! interpreter's trace.

use crate::support::{input, parse_clean, run};

const GAME: &str = "game G { target: dmg, edition: 1 }\nuse std.sound\n";

fn writes(body: &str, ticks: u32) -> Vec<Option<Vec<(u16, u8)>>> {
    let src = format!("{GAME}{body}");
    let files = parse_clean("t.ldh", &src);
    run(&files, &input(ticks, &[]))
        .unwrap()
        .into_iter()
        .map(|r| r.sound)
        .collect()
}

/// A hat changed after a rest: the stop idles the voice, so the next
/// strike's load has no NR30 write (question 488); and a `sound.volume`
/// after a stop writes no start bit, so it cannot bring the note back.
#[test]
fn rv93_a_hat_changed_after_a_rest_loads_without_the_dac_switch() {
    let body = "let A: u8[32] = [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1]
let B: u8[32] = [2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2]
scene Room {
  voices wave
  sound.shape(A)
  sound.wave(.full, sound.pitch(24))
  wait 1
  sound.stop(.wave)
  wait 1
  sound.volume(.full)
  wait 1
  sound.shape(B)
  sound.wave(.full, sound.pitch(24))
  wait 5
}
start Room
";
    let w = writes(body, 4);
    let vol = w[2].clone().unwrap();
    assert!(
        vol.iter().all(|&(a, v)| a != 0xFF1E || v & 0x80 == 0),
        "{vol:x?}"
    );
    let load = w[3].clone().unwrap();
    assert_eq!(load[0], (0xFF30, 0x22), "{load:x?}");
    assert!(!load.contains(&(0xFF1A, 0x00)), "{load:x?}");
    assert_eq!(load.len(), 16 + 5);
}
