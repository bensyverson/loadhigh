//! Leaf bYBZJg (rulings ▸ Hundred-eleventh round 3, question 863 (a)): a
//! `say` or `dialog` whose text has holes, or is a stored text in a
//! program that stores a template with holes, wraps on the ROM at the
//! `await` with ldh-tables' line breaker ported to SM83 (ldh-gb
//! textwait.asm ▸ TwNextLine). The ROM's pages are compared with the
//! interpreter's through the trace (the `step` a say's end sets moves when
//! a page count differs) and through the message box's cells at each
//! page. Names carry the `sw66-` prefix: must_agree's work folder is
//! shared by name across modules.

use crate::rv114_probes::must_agree;
use crate::text_waits::{box_series, input};

/// A tick every page takes: an A press every `GAP` ticks, from `GAP`.
const GAP: u32 = 8;

fn presses(n: u32) -> Vec<(u32, &'static [&'static str])> {
    (1..=n).map(|k| (k * GAP, &["a"][..])).collect()
}

/// The program and its box agree for `pages` presses: the trace on every
/// tick, the box's cells `GAP - 3` ticks after each of the presses in
/// `sample`.
fn agree(name: &str, src: &str, top: usize, pages: u32, sample: &[u32]) {
    let ticks = (pages + 2) * GAP;
    must_agree(name, src, &input(ticks, &presses(pages)));
    let at: Vec<u32> = sample.iter().map(|k| k * GAP + GAP - 3).collect();
    if let Some(d) = box_series(&format!("{name}-cells"), src, &presses(pages), &at, top) {
        assert!(d.is_empty(), "{name}:\n{}", d.join("\n"));
    }
}

/// Holes of every kind in a template, so the formatted text is known only
/// at the `await`: a hole that is one digit and then three (`n` 5, then
/// 250) moves a break, a word wider than the box, closing, opening and
/// dash classes, runs of spaces and a leading run.
fn holes(rows: u8, at_row: u8) -> String {
    format!(
        r#"game Sw66Holes {{ target: dmg, edition: 1 }}
enum Mood {{ calm, angry }}
var n: u8 = 5
var big: u16 = 40000
var f: fx = -2.5
var mood: Mood = Mood.angry
var ok: bool = true
var step: u8 = 0
scene S {{
  messages rows {rows} at row {at_row}
  wait 1
  await say "AAAAAAAAAAAAAAAA {{n}} BBB" speed max
  step = 1
  n = 250
  await say "AAAAAAAAAAAAAAAA {{n}} BBB" speed max
  step = 2
  await say "{{big:6}}{{big:8}}{{big}} WORDS {{f}} {{f:.1}} {{f:+}} {{mood}} {{ok}}" speed max
  step = 3
  await say "THE QUICK {{n}}-BROWN-{{big}}, (FOX) JUMPS... OVER: THE! LAZY? DOG; [AND] HOME" speed max
  step = 4
  await say "{{n}}XXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXX" speed max
  step = 5
  await say "   LEADING    AND    TRAILING   {{n}}      " speed max
  step = 6
  await say "AAAAAAAAAAAAAAAAA BBBBBBBBBBBBBBBBB CCCCCCCCCCCCCCCCC DDDDDDDDDDDDDDDDD{{n}}" speed max
  step = 7
  n = 5
  await say "AAAAAAAAAAAAAAAAA BBBBBBBBBBBBBBBBB CCCCCCCCCCCCCCCCC DDDDDDDDDDDDDDDDD{{n}}" speed max
  step = 8
  await say "( {{n}} ) -{{n}}- {{n}}( ){{n}}.{{n}},{{n}}" speed 2
  step = 9
  loop {{ yield }}
}}
start S
"#
    )
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_say_with_holes_pages_as_the_interpreter_does_in_a_four_row_box() {
    agree(
        "sw66-holes4",
        &holes(4, 14),
        14,
        24,
        &[1, 2, 3, 4, 5, 6, 7, 9, 11, 13, 15, 17, 19, 21, 22],
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_say_with_holes_pages_as_the_interpreter_does_in_a_two_row_box() {
    agree(
        "sw66-holes2",
        &holes(2, 16),
        16,
        40,
        &[1, 2, 5, 9, 14, 20, 27, 33],
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_say_with_holes_pages_as_the_interpreter_does_in_a_one_row_box() {
    agree(
        "sw66-holes1",
        &holes(1, 17),
        17,
        70,
        &[1, 3, 8, 15, 30, 44, 55],
    );
}

/// A `dialog` whose message has holes: its choice row after the last page,
/// or on a page of its own when the message fills the box.
fn dialogs() -> String {
    r#"game Sw66Dialogs { target: dmg, edition: 1 }
var n: u8 = 5
var q: text = "KEEP IT, THE {n} COINS AND THE SWORD, OR SELL BOTH?"
var step: u8 = 0
scene S {
  messages rows 2 at row 16
  wait 1
  await dialog "{n} COINS FOR A SWORD?" choice ["YES", "NO", "LATER"]
  step = 1
  await dialog "AAAAAAAAAAAAAAAAA BBBBBBBBBBBBBBBB{n}" choice ["FIRST", "SECOND"]
  step = 2
  n = 250
  await dialog "AAAAAAAAAAAAAAAAA BBBBBBBBBBBBBBBB{n}" choice ["FIRST", "SECOND"]
  step = 3
  await dialog "{n}" choice ["ONLY"]
  step = 4
  await dialog q choice ["KEEP", "SELL"]
  step = 5
  loop { yield }
}
start S
"#
    .to_owned()
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_dialog_with_holes_offers_its_choice_where_the_interpreter_does() {
    let src = dialogs();
    let presses: Vec<(u32, &[&str])> = (1..=24).map(|k| (k * GAP, &["a"][..])).collect();
    must_agree("sw66-dialogs", &src, &input(26 * GAP, &presses));
    let at: Vec<u32> = [1, 2, 3, 4, 5, 7, 9, 11, 14]
        .iter()
        .map(|k| k * GAP + 5)
        .collect();
    if let Some(d) = box_series("sw66-dialogs-cells", &src, &presses, &at, 16) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}

/// Stored texts in a program that stores a template with holes: a `say`
/// of a template read when shown, one copied when stored, a literal one,
/// the empty one and a text of exactly 128 glyphs (question 862 (b)).
fn stored() -> String {
    let long = "X".repeat(64);
    format!(
        r#"game Sw66Stored {{ target: dmg, edition: 1 }}
var n: u8 = 5
var said: text = "S{{n}} THE QUICK BROWN FOX JUMPS OVER THE LAZY DOG {{n}}."
var lit: text = "A LITERAL STORED TEXT THAT IS LONG ENOUGH TO PAGE ONCE OR TWICE IN A BOX."
var other: text
var kept: text
var s: text = "{long}"
var t: text = "{{s}}{{s}}"
var step: u8 = 0
proc note(v: u8) {{
  kept = "V{{v}} VALUE COPIED WHEN STORED THEN SAID WRAPPED AT THE AWAIT {{v}}"
}}
scene S {{
  messages rows 2 at row 16
  wait 1
  await say said speed max
  step = 1
  n = 250
  await say said speed max
  step = 2
  await say lit speed max
  step = 3
  await say other
  step = 4
  note(7)
  await say kept speed max
  step = 5
  note(200)
  await say kept speed max
  step = 6
  await say t speed max
  step = 7
  loop {{ yield }}
}}
start S
"#
    )
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_say_of_a_stored_text_wraps_at_the_await_as_the_interpreter_does() {
    agree(
        "sw66-stored",
        &stored(),
        16,
        34,
        &[1, 2, 3, 4, 5, 6, 8, 10, 12, 14, 16, 18, 20, 22, 25, 28, 31],
    );
}

/// Two says awaited at once, each from its own trail, share no page
/// table: a scene's and an actor's.
#[test]
fn two_says_at_once_keep_their_own_pages() {
    let src = r#"game Sw66Two { target: dmg, edition: 1 }
var n: u8 = 5
var a: u8 = 0
var b: u8 = 0
actor Talker 8x8 {
  await say "ACTOR SAYS {n} THINGS IN A TEXT THAT PAGES" speed max
  b = 1
  loop { yield }
}
scene S {
  messages rows 2 at row 16
  spawn Talker(pos: (0, 0))
  await say "SCENE SAYS {n} OTHER THINGS IN A LONGER TEXT THAT PAGES TWICE OVER" speed max
  a = 1
  loop { yield }
}
start S
"#;
    must_agree("sw66-two", src, &input(60, &presses(7)));
}

/// A template with holes whose widest form passes 128 glyphs is refused
/// by name (the buffer a say's text is formatted into is 128 glyphs).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_template_too_wide_for_its_buffer_is_refused_by_name() {
    let x = "X".repeat(125);
    let src = format!(
        "game Sw66Wide {{ target: dmg, edition: 1 }}\nvar n: u16 = 1\nscene S {{\n  messages rows 2 at row 16\n  await say \"{x}{{n}}\"\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let parses = vec![ldh_syntax::check("wide.ldh", &src)];
    let checked = ldh_check::check(&parses);
    let e = ldh_lower::lower(&checked).expect_err("refused");
    assert!(e.to_string().contains("more than 128 glyphs"), "{e}");
}

/// The next value of a xorshift generator (a fixed seed keeps the corpus).
fn next(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

/// A random text of 1 to `max` glyphs over every break class the game
/// font holds (closing `. , : ; ! ? )`, opening `(`, space, dash, other),
/// words of random lengths (some wider than the box) and runs of spaces,
/// with `{n}` holes spliced in.
fn random_text(state: &mut u64, max: usize) -> String {
    const PUNCT: [&str; 11] = [".", ",", ":", ";", "!", "?", ")", "(", "-", "-", "--"];
    let mut s = String::new();
    let mut glyphs = 0;
    let target = 1 + (next(state) as usize) % max;
    while glyphs < target {
        let (piece, width): (String, usize) = match next(state) % 10 {
            0..=3 => {
                let len = 1 + (next(state) % 9) as usize;
                let word = "ABCDEFGHIJ"
                    .chars()
                    .cycle()
                    .skip((next(state) % 10) as usize)
                    .take(len)
                    .collect();
                (word, len)
            }
            4 => {
                let len = 14 + (next(state) % 12) as usize;
                ("W".repeat(len), len)
            }
            5 | 6 => {
                let len = 1 + (next(state) % 3) as usize;
                (" ".repeat(len), len)
            }
            7 | 8 => {
                let p = PUNCT[(next(state) % PUNCT.len() as u64) as usize];
                (p.to_owned(), p.len())
            }
            _ => ("{n}".to_owned(), 3),
        };
        if glyphs + width > 120 {
            break;
        }
        s.push_str(&piece);
        glyphs += width;
    }
    s
}

/// Stored templates, each said in a sixteen-row box so its whole wrap
/// shows on one page; `n` is the hole's value.
fn fuzz_source(texts: &[String], n: u16) -> String {
    let mut s = format!(
        "game Sw66Fuzz {{ target: dmg, edition: 1 }}\nvar n: u16 = {n}\nvar step: u8 = 0\n"
    );
    for (i, t) in texts.iter().enumerate() {
        s.push_str(&format!("var t{i}: text = \"{t}\"\n"));
    }
    s.push_str("scene S {\n  messages rows 16 at row 2\n  wait 1\n");
    for i in 0..texts.len() {
        s.push_str(&format!("  await say t{i} speed max\n  step = {}\n", i + 1));
    }
    s.push_str("  loop { yield }\n}\nstart S\n");
    s
}

const FUZZ_GAP: u32 = 18;

/// Each text wrapped on the ROM as on the interpreter, trace and cells.
fn wraps(name: &str, texts: &[String], n: u16) {
    let src = fuzz_source(texts, n);
    let count = texts.len() as u32;
    let presses: Vec<(u32, &[&str])> = (1..=count).map(|k| (k * FUZZ_GAP, &["a"][..])).collect();
    must_agree(name, &src, &input((count + 2) * FUZZ_GAP, &presses));
    let at: Vec<u32> = (0..count).map(|k| (k + 1) * FUZZ_GAP - 4).collect();
    if let Some(d) = box_series(&format!("{name}-cells"), &src, &presses, &at, 2) {
        let shown: Vec<String> = d.iter().take(40).cloned().collect();
        assert!(
            d.is_empty(),
            "{name}: {} cells differ\n{}\ntexts: {texts:?}",
            d.len(),
            shown.join("\n")
        );
    }
}

fn random_texts(seed: u64, count: usize) -> Vec<String> {
    let mut state = seed;
    (0..count).map(|_| random_text(&mut state, 100)).collect()
}

/// Each rule of the breaker at the box's edge, where a break taken or
/// refused moves the line: a run of spaces after an opening glyph, before
/// a closing glyph and before a dash are no break; a dash and a closing
/// glyph break after, not before; a word wider than the box; a run of
/// spaces that starts a line; a text that is only spaces; the 18th and
/// 19th glyph of a line.
fn rules() -> Vec<String> {
    let w = |n: usize| "W".repeat(n);
    vec![
        format!("AAAA {}( CCCCC{{n}}", w(10)),
        format!("AAAA {} )CCC{{n}}", w(12)),
        format!("AAAA {} -CCC{{n}}", w(12)),
        format!("AAAA {} .CCC{{n}}", w(12)),
        format!("AAAA {}-CCCCCC{{n}}", w(12)),
        format!("AAAA {}.CCCCCC{{n}}", w(12)),
        format!("AAAA {}(CCCCCC{{n}}", w(12)),
        format!("{}{{n}}{}", w(15), w(30)),
        format!("A{}B{{n}}", " ".repeat(40)),
        format!("   {} {{n}} {}", w(10), w(10)),
        format!("{}{{n}}", " ".repeat(30)),
        format!("{}{{n}}", w(15)),
        format!("{}{{n}}", w(16)),
        format!("{}{{n}} {}", w(15), w(2)),
        format!("{} {}{{n}}", w(17), w(1)),
        format!("{} {}{{n}}", w(17), w(2)),
        format!("{}-{}-{}{{n}}", w(8), w(8), w(8)),
        format!("(({}))  ((  {{n}}  ))", w(9)),
    ]
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_each_rule_of_the_breaker_at_the_boxs_edge_agrees() {
    wraps("sw66-rules", &rules(), 5);
}

/// Random texts over every break class, wrapped on the ROM at the
/// `await` cell for cell as the interpreter wraps them.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_random_texts_wrap_on_the_rom_as_on_the_interpreter() {
    wraps("sw66-fuzz1", &random_texts(0x9E37_79B9_7F4A_7C15, 12), 5);
}

#[test]
#[ignore = "pre-release: about 40 s; random_texts_wrap_on_the_rom_as_on_the_interpreter stays warm with 12 texts"]
fn prerelease_many_random_texts_wrap_as_on_the_interpreter() {
    wraps("sw66-fuzz2", &random_texts(0xD1B5_4A32_D192_ED03, 36), 250);
    wraps("sw66-fuzz3", &random_texts(0x2545_F491_4F6C_DD1D, 36), 5);
}

/// Every pair of break classes, touching and across spaces, in the middle
/// of a line of `other` glyphs with nothing else to break at: the pair
/// table's 36 cells and the space rule's, read from ldh-tables'.
#[test]
#[ignore = "pre-release: about 40 s for 72 texts in two ROMs (one holds about 40 stored texts: ROM0); each_rule_of_the_breaker_at_the_boxs_edge_agrees stays warm"]
fn prerelease_every_pair_of_break_classes_breaks_as_ldh_tables_says() {
    // closing, opening, no-break space, dash, CJK, other
    let class = ['.', '(', '\u{a0}', '-', '\u{3042}', 'W'];
    for (name, gap) in [("sw66-pairs", ""), ("sw66-pairs-spaced", " ")] {
        let mut texts = Vec::new();
        for a in class {
            for b in class {
                let (head, tail) = ("W".repeat(9), "W".repeat(14));
                texts.push(format!("{head}{a}{gap}{b}{tail}{{n}}"));
            }
        }
        wraps(name, &texts, 5);
    }
}

/// What the lifted refusal makes newly reachable: a say with holes in an
/// awaited task, behind a hole that shows a stored text and one that
/// computes a local, in `allow tear`, at another speed, and in a second
/// scene whose box is another size.
const REACH: &str = r#"game Sw66Reach { target: dmg, edition: 1 }
enum Mood { calm, angry }
var n: u8 = 7
var who: text = "OLD BOB THE BUILDER"
var step: u8 = 0
task ask(v: u8, m: Mood) {
  await say "TASK {v} SAYS {m} AND ASKS {who} ABOUT {n} THINGS" speed max
}
scene S {
  messages rows 2 at row 16
  wait 1
  await ask(42, Mood.angry)
  step = 1
  let k: u8 = n + 200
  await say "LOCAL {k} AND {who}, WHO IS {who}." speed 3
  step = 2
  allow tear {
    await say "TEAR {n} WORDS WORDS WORDS WORDS WORDS" speed max
  }
  step = 3
  goto T
}
scene T {
  messages rows 3 at row 15
  step = 4
  await say "SCENE T {n} {who} WORDS WORDS WORDS WORDS WORDS WORDS WORDS" speed max
  step = 5
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_say_with_holes_in_a_task_a_stored_text_hole_and_allow_tear_agrees() {
    let press: Vec<(u32, &[&str])> = (1..=30).map(|k| (k * 8, &["a"][..])).collect();
    must_agree("sw66-reach", REACH, &input(280, &press));
    // The box in scene S's two rows early on, and scene T's three at the end.
    for (at, top) in [(vec![11, 19, 27, 35, 43], 16), (vec![270], 15)] {
        if let Some(d) = box_series("sw66-reach-cells", REACH, &press, &at, top) {
            assert!(d.is_empty(), "{}", d.join("\n"));
        }
    }
}
