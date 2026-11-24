//! Leaf FbcPRD: the text waits of one trail share their work RAM (06 ▸
//! Memory layout ▸ The text waits). A trail's record holds one resume, so
//! it waits at one text site at a time: each site's state and each
//! `menu targets` site's descriptor block take one slot per (owner,
//! trail), sized to that trail's largest, as its wrapped says' buffers
//! already did (dyn_says.rs). Waits in two trails that run at once (a
//! `race`'s or `par`'s later branch, another owner) keep slots apart.

use ldh_ir::lir::{Program, TEXT_WAIT_STATE, Targets, TextWaitRun};
use ldh_lower::LowerError;

use crate::support::lower_text;

fn game(body: &str) -> String {
    format!("game Sw {{ target: dmg, edition: 1 }}\n{body}")
}

/// Each say is told by its one line's length. A `race`'s or `par`'s later
/// branch may not await (races.rs ▸ record_waits), so the scene's other
/// trails here are its handlers.
const SAYS: &str = "actor Talker 8x8 {\n  await say \"A\"\n  loop { yield }\n}\n\
scene S {\n  messages rows 2 at row 16\n  \
on press a {\n    await say \"EEEEE\"\n  }\n  \
on press b {\n    await say \"GGGGGGG\"\n    await say \"HHHHHHHH\"\n  }\n  \
spawn Talker(pos: (0, 0))\n  \
await say \"BB\"\n  await say \"CCC\"\n  \
race {\n    await say \"DDDD\"\n  } with {\n    wait 90\n  }\n  \
par {\n    await say \"FFFFFF\"\n  } with {\n    wait 2\n  }\n  \
loop { yield }\n}\nstart S\n";

/// The state of the say whose one line is `len` glyphs long.
fn state_of(p: &Program, len: usize) -> u16 {
    let site = p
        .text_waits
        .iter()
        .position(|w| match &w.run {
            TextWaitRun::Say(s) => s
                .pages
                .first()
                .and_then(|pg| pg.first())
                .is_some_and(|&(_, lit)| p.texts[lit].len() == len),
            _ => false,
        })
        .unwrap_or_else(|| panic!("no say of {len} glyphs"));
    p.text_waits[site].state
}

#[test]
fn sequential_says_in_one_trail_share_a_state_and_concurrent_ones_do_not() {
    let p = lower_text("sw", &game(SAYS)).unwrap_or_else(|e| panic!("{e}"));
    let at = |len| state_of(&p, len);
    let all: Vec<u16> = p.text_waits.iter().map(|w| w.state).collect();
    // BB, CCC, a race's first branch and a par's first branch all run on
    // the scene's main trail, one after another.
    let main = at(2);
    assert_eq!(at(3), main, "{all:?}");
    assert_eq!(at(4), main, "a race's first branch: {all:?}");
    assert_eq!(at(6), main, "a par's first branch: {all:?}");
    // A handler's trail runs beside the main one, as the actor's does;
    // a handler's own says follow each other.
    assert_eq!(at(8), at(7), "{all:?}");
    let apart = [main, at(1), at(5), at(7)];
    for (i, a) in apart.iter().enumerate() {
        for b in &apart[i + 1..] {
            assert_ne!(a, b, "{all:?}");
        }
    }
    // Four slots, TEXT_WAIT_STATE apart from the first, as TextMarks walks
    // them (ldh-gb text_waits.rs ▸ marks).
    let mut slots = all.clone();
    slots.sort_unstable();
    slots.dedup();
    assert_eq!(slots.len(), 4, "{all:?}");
    for (k, &a) in slots.iter().enumerate() {
        assert_eq!(a, slots[0] + TEXT_WAIT_STATE * k as u16);
    }
}

#[test]
fn the_block_holds_one_state_a_trail() {
    let p = lower_text(
        "sw",
        &game(
            "scene S {\n  messages rows 2 at row 16\n  await say \"ONE\"\n  await say \"TWO\"\n  await menu [\"A\", \"B\"]\n  loop { yield }\n}\nstart S\n",
        ),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let sym = p.memory.symbol("wTextWaits").expect("the symbol");
    // The step's 40 bytes of scratch, then the trail's one state.
    assert_eq!(sym.bytes, 40 + TEXT_WAIT_STATE);
    assert!(p.text_waits.iter().all(|w| w.state == sym.address + 40));
}

const TARGETS: &str = "game Sw { target: dmg, edition: 1 }\n\
record M { name: text, hp: u8 }\n\
var party: M[3]\nvar foes: M[2]\nvar n: u8 = 0\n\
actor Picker 8x8 {\n  loop {\n    let c = await menu targets foes axis horizontal\n    match c {\n      .Pick(i) => { n = i }\n      .Back => {}\n    }\n  }\n}\n\
scene S {\n  messages rows 4 at row 14\n  \
on press select {\n    let e = await menu targets party\n    match e {\n      .Pick(i) => { n = i }\n      .Back => {}\n    }\n  }\n  \
spawn Picker(pos: (0, 0))\n  \
loop {\n    let a = await menu targets foes axis horizontal\n    \
match a {\n      .Pick(i) => { n = i }\n      .Back => {}\n    }\n    \
let b = await menu targets party\n    \
match b {\n      .Pick(i) => { n = i }\n      .Back => {}\n    }\n    \
par {\n      let d = await menu targets party\n      match d {\n        .Pick(i) => { n = i }\n        .Back => {}\n      }\n    } with {\n      wait 2\n    }\n  }\n}\nstart S\n";

/// Each `menu targets` site's block, its bytes and its state.
fn blocks(p: &Program) -> Vec<(u16, u16, u16, u8)> {
    p.text_waits
        .iter()
        .filter_map(|w| match &w.run {
            TextWaitRun::Menu(m) => m
                .targets
                .as_ref()
                .map(|t: &Targets| (t.block, t.bytes(m.across), w.state, t.count)),
            _ => None,
        })
        .collect()
}

#[test]
fn sequential_targets_menus_in_one_trail_share_a_block_sized_to_the_largest() {
    let p = lower_text("sw", TARGETS).unwrap_or_else(|e| panic!("{e}"));
    let b = blocks(&p);
    assert_eq!(b.len(), 5, "{b:?}");
    // The scene's main trail: `a` (foes, across), `b` and `d` (party).
    let main_state = b
        .iter()
        .map(|x| x.2)
        .find(|&s| b.iter().filter(|x| x.2 == s).count() == 3)
        .unwrap_or_else(|| panic!("three sites share the main trail's state: {b:?}"));
    let main: Vec<_> = b.iter().filter(|x| x.2 == main_state).collect();
    assert!(main.iter().all(|x| x.0 == main[0].0), "{b:?}");
    let rest: Vec<_> = b.iter().filter(|x| x.2 != main_state).collect();
    assert_eq!(rest.len(), 2, "{b:?}");
    // The par's later branch and the actor each have their own block.
    assert_ne!(rest[0].0, rest[1].0, "{b:?}");
    assert!(rest.iter().all(|x| x.0 != main[0].0), "{b:?}");
    // No two blocks overlap: each slot holds its trail's largest.
    let largest = main.iter().map(|x| x.1).max().unwrap();
    let mut spans = vec![(main[0].0, largest)];
    spans.extend(rest.iter().map(|x| (x.0, x.1)));
    spans.sort_unstable();
    for w in spans.windows(2) {
        assert!(w[0].0 + w[0].1 <= w[1].0, "{spans:?}");
    }
    let sym = p.memory.symbol("wTextWaits").expect("the symbol");
    let used: u16 = spans.iter().map(|s| s.1).sum();
    assert_eq!(
        sym.bytes,
        40 + 3 * TEXT_WAIT_STATE + used,
        "scratch, three states and three blocks"
    );
}

/// A program whose text waits pass WRAM's end: a scene per party menu,
/// fourteen owners whose blocks no trail shares.
fn overrun() -> (String, Vec<usize>) {
    let mut src = String::from(
        "game Sw { target: dmg, edition: 1 }\nrecord M { name: text, hp: u8 }\nvar party: M[3]\nvar n: u8 = 0\n",
    );
    let mut lines = Vec::new();
    for k in 0..14 {
        src.push_str(&format!("scene S{k} {{\n  messages rows 4 at row 14\n"));
        lines.push(src.lines().count() + 1);
        let next = (k + 1) % 14;
        src.push_str(&format!(
            "  let c = await menu targets party\n  match c {{\n    .Pick(i) => {{ n = i }}\n    .Back => {{}}\n  }}\n  goto S{next}\n}}\n"
        ));
    }
    src.push_str("start S0\n");
    (src, lines)
}

#[test]
fn text_waits_past_wram_are_refused_at_a_site_whose_bytes_pass_its_end() {
    let (src, lines) = overrun();
    match lower_text("sw", &src) {
        Err(LowerError::Overrun(o)) => {
            let (what, at) = (&o.what, &o.at);
            assert!(what.contains("text waits overrun WRAM"), "{what}");
            let line: usize = at
                .rsplit(':')
                .next()
                .and_then(|l| l.parse().ok())
                .unwrap_or_else(|| panic!("no origin: {at:?}"));
            assert!(at.starts_with("sw.ldh:"), "{at}");
            assert!(
                lines.contains(&line),
                "{at} is not a menu's line ({lines:?})"
            );
        }
        other => panic!("not refused: {:?}", other.map(|_| ())),
    }
}

/// `examples/rpg` met the refusal with 36 sites of state and three
/// targets blocks (183, 306 and 306 bytes) in task `choose`, one after
/// another: 1,693 bytes from `$DA80`, 541 past WRAM less the stack.
#[test]
fn the_rpgs_text_waits_fit_in_wram() {
    let path = crate::support::repo().join("examples/rpg/rpg.ldh");
    let src = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
    let p = lower_text("rpg", &src).unwrap_or_else(|e| panic!("{e}"));
    let sym = p.memory.symbol("wTextWaits").expect("the symbol");
    assert!(u32::from(sym.address) + u32::from(sym.bytes) + 256 <= 0xE000);
    let b = blocks(&p);
    assert_eq!(b.len(), 3, "{b:?}");
    assert!(b.iter().all(|x| x.0 == b[0].0), "one block: {b:?}");
}
