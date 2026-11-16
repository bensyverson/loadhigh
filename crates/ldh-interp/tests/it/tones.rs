//! An inline tone played on the interpreter (rulings ▸ Ninety-fourth round
//! 5, question 608; 04 §7a ▸ An inline tone, Revision 472; leaf
//! `a640Bz`): as the tick that ran `play` publishes, the effect player
//! strikes pulse two at the start note through std.sound; as each of the
//! next N − 1 ticks publishes it tunes the note where its pitch moved; as
//! the N-th publishes it stops it. Expected writes are worked by hand from
//! std/sound.ldh's arithmetic and the sound step's write list (sound.rs's
//! tests), the periods from its `PERIODS` table, not from a run.

use ldh_ir::{Input, TraceRecord};

use crate::support::{fixtures, input, parse_clean, run};

const GAME: &str = "game G { target: dmg, edition: 1 }\n";

fn records(body: &str, ticks: u32) -> Vec<TraceRecord> {
    let files = parse_clean("t.ldh", &format!("{GAME}{body}"));
    run(&files, &input(ticks, &[])).unwrap_or_else(|e| panic!("{e:?}"))
}

/// Each tick's `sound` writes.
fn writes(body: &str, ticks: u32) -> Vec<Option<Vec<(u16, u8)>>> {
    records(body, ticks).into_iter().map(|r| r.sound).collect()
}

/// Pulse two struck at period `p`: duty half, length off, envelope
/// level 15 held, the period with the start bit.
fn strike(p: u16) -> Option<Vec<(u16, u8)>> {
    Some(vec![
        (0xFF16, 0x80),
        (0xFF17, 0xF0),
        (0xFF18, (p & 0xFF) as u8),
        (0xFF19, 0x80 | (p >> 8) as u8),
    ])
}

/// Pulse two's sounding note moved to period `p`.
fn tune(p: u16) -> Option<Vec<(u16, u8)>> {
    Some(vec![(0xFF18, (p & 0xFF) as u8), (0xFF19, (p >> 8) as u8)])
}

/// Pulse two stopped: restarted silent.
fn stop() -> Option<Vec<(u16, u8)>> {
    Some(vec![(0xFF17, 0x08), (0xFF19, 0x80)])
}

fn playing(decl: &str) -> String {
    format!("{decl}\nscene S {{\n  play blip\n  loop {{ yield }}\n}}\nstart S\n")
}

#[test]
fn a_slide_strikes_then_tunes_each_tick_then_stops() {
    // E6 to A6 over 4 ticks: pitch E6 + 5 × k ÷ 3 semitones. E6 is
    // PERIODS[52] = 1949; k = 1 is 53 and 170/256 (1954 + 5 × 170 >> 8 =
    // 1957); k = 2 is 55 and 85/256 (1964 + 1 = 1965); A6 is PERIODS[57]
    // = 1974.
    let w = writes(&playing("sfx blip: tone E6 to A6 for 4"), 6);
    assert_eq!(
        w,
        [
            strike(1949),
            tune(1957),
            tune(1965),
            tune(1974),
            stop(),
            None
        ]
    );
}

#[test]
fn a_held_tone_is_struck_and_stopped_with_no_tune_between() {
    // G5 is PERIODS[43] = 1881.
    let w = writes(&playing("sfx blip: tone G5 for 3"), 5);
    assert_eq!(w, [strike(1881), None, None, stop(), None]);
}

#[test]
fn a_slide_may_go_down() {
    // A6 to E6 over 2 ticks: the second tick is E6.
    let w = writes(&playing("sfx blip: tone A6 to E6 for 2"), 4);
    assert_eq!(w, [strike(1974), tune(1949), stop(), None]);
}

#[test]
fn a_tone_of_one_tick_is_struck_and_stopped_the_next() {
    let w = writes(&playing("sfx blip: tone C4 to C5 for 1"), 3);
    // C4 is PERIODS[24] = 1547.
    assert_eq!(w, [strike(1547), stop(), None]);
}

#[test]
fn the_tone_starts_with_the_tick_that_plays_it() {
    let body =
        "sfx blip: tone C4 for 2\nscene S {\n  wait 3\n  play blip\n  loop { yield }\n}\nstart S\n";
    let w = writes(body, 7);
    assert_eq!(w, [None, None, None, strike(1547), None, stop(), None]);
}

#[test]
fn a_second_tone_takes_the_voice_from_the_first() {
    // blip's E6 slide is cut at its second tick by bloop's G5, which
    // then runs its own two ticks.
    let body = "sfx blip: tone E6 to A6 for 4\nsfx bloop: tone G5 for 2\nscene S {\n  play blip\n  wait 1\n  play bloop\n  loop { yield }\n}\nstart S\n";
    let w = writes(body, 5);
    assert_eq!(w, [strike(1949), strike(1881), None, stop(), None]);
}

#[test]
fn a_replay_in_one_tick_restarts_it_once() {
    let body = "sfx blip: tone G5 for 2\nscene S {\n  play blip\n  play blip\n  loop { yield }\n}\nstart S\n";
    let w = writes(body, 4);
    assert_eq!(w, [strike(1881), None, stop(), None]);
}

#[test]
fn in_a_scene_that_owns_pulse_two_the_tone_is_dropped() {
    // The scene's start stops the voice it owns; the tone adds nothing.
    let body = "sfx blip: tone E6 to A6 for 4\nscene S {\n  voices pulse2\n  play blip\n  loop { yield }\n}\nstart S\n";
    let w = writes(body, 6);
    assert_eq!(w, [stop(), None, None, None, None, None]);
}

#[test]
fn a_file_less_effect_stays_silent() {
    let w = writes(&playing("sfx blip"), 3);
    assert_eq!(w, [None, None, None]);
}

#[test]
fn played_still_reads_the_request() {
    let body = "sfx blip: tone C4 for 2\nscene S {\n  play blip\n  loop { yield }\n}\nstart S\ntest T \"plays\" in S {\n  tick 1\n  expect played(blip)\n}\n";
    records(body, 2);
}

#[test]
fn std_sounds_image_is_the_programs_state() {
    let r = records(&playing("sfx blip: tone G5 for 3"), 2);
    assert_eq!(r[0].vars.get("sound.fresh"), Some(&0));
    assert_eq!(r[0].vars.get("sound.mix_master"), Some(&0x77));
}

// ---- Pong ------------------------------------------------------------------

/// The period of each strike on pulse two in `w`, in order, by tick.
fn strikes(records: &[TraceRecord]) -> Vec<(u32, u16)> {
    records
        .iter()
        .filter_map(|r| {
            let w = r.sound.as_ref()?;
            let env = w.iter().find(|(a, _)| *a == 0xFF17)?.1;
            let lo = w.iter().find(|(a, _)| *a == 0xFF18)?.1;
            let hi = w.iter().find(|(a, _)| *a == 0xFF19)?.1;
            (env != 0x08 && hi & 0x80 != 0)
                .then(|| (r.tick, u16::from(lo) | (u16::from(hi & 7) << 8)))
        })
        .collect()
}

/// Pong as 01 ▸ game 1 writes it (the S4 corpus's copy), run on the
/// pong-rally case's buttons: the player returns the ball, so every
/// effect plays.
fn pong_rally() -> Vec<TraceRecord> {
    let path = fixtures().join("parse/s4/pong.ldh");
    let source = std::fs::read_to_string(path).unwrap();
    let files = parse_clean("pong.ldh", &source);
    let keys = fixtures().join("traces/pong-rally/input.json");
    let input = Input::from_json(&std::fs::read_to_string(keys).unwrap()).unwrap();
    run(&files, &input).unwrap_or_else(|e| panic!("{e:?}"))
}

#[test]
fn pongs_play_makes_its_four_tones() {
    // blip E6 = PERIODS[52] = 1949, blip_cpu A5 = PERIODS[45] = 1899,
    // bloop G5 = PERIODS[43] = 1881, point C5 = PERIODS[36] = 1798.
    let s = strikes(&pong_rally());
    let periods: std::collections::BTreeSet<u16> = s.iter().map(|(_, p)| *p).collect();
    assert_eq!(
        periods,
        [1798, 1881, 1899, 1949].into_iter().collect(),
        "{s:?}"
    );
}

#[test]
fn pongs_point_tone_starts_in_the_tick_that_scores() {
    // `play point` runs in the tick a score rises, so its C5 strike
    // (PERIODS[36] = 1798) is that tick's sound.
    let r = pong_rally();
    let score = |rec: &TraceRecord| rec.vars["p1"] + rec.vars["p2"];
    let scored: Vec<u32> = r
        .windows(2)
        .filter(|w| score(&w[1]) > score(&w[0]))
        .map(|w| w[1].tick)
        .collect();
    let pointed: Vec<u32> = strikes(&r)
        .into_iter()
        .filter(|(_, p)| *p == 1798)
        .map(|(t, _)| t)
        .collect();
    assert!(!scored.is_empty());
    assert_eq!(scored, pointed);
}
