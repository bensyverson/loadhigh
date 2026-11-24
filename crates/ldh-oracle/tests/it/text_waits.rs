//! The built-in waits on the ROM (leaf Pv5aGz; patterns.md Errata 111 and
//! 112): `await fade`, `await say`, `await dialog` and `await menu`, each
//! built and compared with the interpreter through gbcli, tick by tick
//! (the trace's vars and the display's backlog and tears), and the
//! message box's cells, read from the window's map, against what the
//! interpreter's frame shows.

use gbcli_protocol::{FontAsset, FontGlyph, GlyphOrigin, Op, ReadArgs};
use ldh_ir::{Button, Input, lir};
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom, run_rom_observed};

use crate::built_roms::build;
use crate::cuts::{RBGP, lowered, register_trace};
use crate::rv114_probes::must_agree;
use crate::support::{coded_game, gbcli, workdir};

/// An input of `ticks` with A pressed for one tick at each of `a`, and
/// the other `held` sets as given (tick, buttons).
pub(crate) fn input(ticks: u32, presses: &[(u32, &[&str])]) -> String {
    let mut keys = Vec::new();
    for (t, held) in presses {
        let names: Vec<String> = held.iter().map(|b| format!("\"{b}\"")).collect();
        keys.push(format!("[{t}, [{}]]", names.join(", ")));
        keys.push(format!("[{}, []]", t + 1));
    }
    format!(
        r#"{{"ticks": {ticks}, "keys": [{}], "pokes": []}}"#,
        keys.join(", ")
    )
}

const FADES: &str = r#"game TwFades { target: dmg, edition: 1 }
var n: u8 = 0
var k: u8 = 0
scene S {
  text "HI" at (1, 1)
  wait 2
  await fade out 5
  n = 1
  await fade in 2
  n = 2
  await fade out 0
  n = 3
  wait 1
  await fade in 0
  n = 4
  await fade out 1
  n = 5
  await fade in 7
  n = 6
  loop {
    k += 1
    yield
  }
}
start S
"#;

#[test]
fn an_await_fade_steps_with_its_trail_as_the_interpreters_does() {
    must_agree("tw-fades", FADES, &input(30, &[]));
}

/// The shift each tick leaves on the interpreter's frame, read from the
/// "HI" text's full second row (shade 3 unshifted), with a coded font.
fn interp_shifts(source: &str, ticks: u32) -> Vec<u8> {
    let parses = vec![ldh_syntax::check("shifts.ldh", &coded_game(source))];
    let checked = ldh_check::check(&parses);
    let lir = ldh_lower::lower(&checked).expect("lowers");
    let mut art = ldh_interp::Art::default();
    art.fonts.insert("coded".into(), coded_font(&lir.font));
    let mut interp = ldh_interp::Interp::new(&checked).unwrap();
    let mut out = Vec::new();
    for _ in 0..ticks {
        interp.tick(&[]).unwrap();
        let frame = interp.frame(&art);
        let w = usize::from(frame.width);
        // Cell (1, 1)'s second pixel row.
        out.push(3 - frame.shades[(8 + 1) * w + 8]);
    }
    out
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_await_fade_shades_the_palette_the_interpreter_shades() {
    let ticks = 28;
    let want: Vec<i64> = interp_shifts(FADES, ticks)
        .iter()
        .map(|&s| i64::from([0xE4u8, 0x90, 0x40, 0x00][usize::from(s)]))
        .collect();
    let lir = lowered("tw-shades", FADES);
    let Some(bgp) = register_trace("tw-shades", &lir, RBGP, ticks + 1) else {
        eprintln!("skipped: no gbcli or RGBDS");
        return;
    };
    // Record k + 1 holds tick k's frame (cuts.rs ▸ register_trace).
    assert_eq!(bgp[1..].to_vec(), want, "ROM {bgp:x?}");
}

/// A long say paged in a four-row box at the bottom: typed at the default
/// speed, rushed by A, its ▼ answered, the next page started in the tick
/// of the press, and a press while ▼ waits behind nothing. Its text is 128
/// glyphs, a say's limit since question 920 (a); it was 138, refused since.
const SAY: &str = r#"game TwSay { target: dmg, edition: 1 }
var step: u8 = 0
var k: u8 = 0
scene S {
  messages rows 4 at row 14
  wait 1
  await say "THE QUICK BROWN FOX JUMPS OVER THE LAZY DOG, AND THEN IT RUNS ALL THE WAY HOME TO TELL ITS FRIENDS ABOUT THE DOG WHO NEVER WOKE."
  step = 1
  await say "FAST." speed max
  step = 2
  await say "SLOWER STILL." speed 3
  step = 3
  loop {
    k += 1
    yield
  }
}
start S
"#;

fn say_presses() -> Vec<(u32, &'static [&'static str])> {
    vec![
        (20, &["a"]),
        (60, &["a"]),
        (62, &["a"]),
        (70, &["a"]),
        (90, &["a"]),
        (130, &["a"]),
    ]
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_say_types_pages_and_answers_a_as_the_interpreters_does() {
    must_agree("tw-say", SAY, &input(140, &say_presses()));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_says_box_shows_the_glyphs_the_interpreter_shows() {
    for ticks in [10, 40, 63, 75, 100] {
        let Some(d) = box_differences("tw-saycells", SAY, &say_presses(), ticks, 14) else {
            return;
        };
        assert!(d.is_empty(), "after {ticks} ticks:\n{}", d.join("\n"));
    }
}

/// A say in a scene's first tick, which lands with the display off and
/// unbudgeted; then one in an actor, whose page's blanking and letters
/// share each tick with a text the scene writes first (04 §3: the scene
/// runs before its actors).
const SAY_FIRST: &str = r#"game TwSayFirst { target: dmg, edition: 1 }
var step: u8 = 0
var t: u8 = 0
actor Talker 8x8 {
  await say "AND NOW BEHIND A BIG TEXT EVERY TICK, SO EACH ROW WAITS FOR ROOM." speed max
  step = 2
  loop { yield }
}
scene S {
  messages rows 2 at row 16
  await say "AT ONCE, ALL OF IT, IN THE FIRST TICK OF THE SCENE." speed max
  step = 1
  spawn Talker(pos: (0, 0))
  loop {
    t += 1
    text "....................................................................................................{t}" at (0, 0) on bg
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_say_in_a_flushed_tick_and_behind_other_writes_agrees() {
    must_agree(
        "tw-sayfirst",
        SAY_FIRST,
        &input(40, &[(5, &["a"]), (9, &["a"]), (20, &["a"]), (30, &["a"])]),
    );
}

/// Menus: down a box with `wrap` and a disabled item, the cursor moved
/// past both ends; across with B; and one on the background of a scene
/// with no box, at a cell.
const MENUS: &str = r#"game TwMenus { target: dmg, edition: 1 }
var step: u8 = 0
scene S {
  messages rows 4 at row 14
  wait 1
  await menu ["NORTH", "SOUTH", "EAST", "WEST"] wrap disabled [2]
  step = 1
  await menu ["YES", "NO", "LATER"] axis horizontal start 1
  step = 2
  goto T
}
scene T {
  step = 3
  await menu ["ONE", "TWO"] at (3, 5)
  step = 4
  loop { yield }
}
start S
"#;

fn menu_presses() -> Vec<(u32, &'static [&'static str])> {
    vec![
        (5, &["down"]),
        (7, &["down"]),
        (9, &["up"]),
        (11, &["up"]),
        (13, &["up"]),
        (15, &["a"]),
        (20, &["right"]),
        (22, &["left"]),
        (24, &["left"]),
        (26, &["b"]),
        (40, &["down"]),
        (42, &["a"]),
    ]
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_menus_move_skip_wrap_and_answer_as_the_interpreters_do() {
    must_agree("tw-menus", MENUS, &input(50, &menu_presses()));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_menus_box_shows_the_glyphs_the_interpreter_shows() {
    for ticks in [3, 12, 16, 23] {
        let Some(d) = box_differences("tw-menucells", MENUS, &menu_presses(), ticks, 14) else {
            return;
        };
        assert!(d.is_empty(), "after {ticks} ticks:\n{}", d.join("\n"));
    }
}

/// A dialog whose choice waits on its last page, moved right and picked;
/// then one whose last page fills the box, so its options take a page of
/// their own, typed in an actor while the scene writes a big text first
/// in each tick, so its choice row waits for a tick with room (04
/// Revision 574: a row the share does not hold waits while the tick's
/// group holds other writes).
const DIALOGS: &str = r#"game TwDialogs { target: dmg, edition: 1 }
var step: u8 = 0
var t: u8 = 0
var busy: u8 = 0
actor Talker 8x8 {
  await dialog "STAY A WHILE?" choice ["YES", "NO", "MAYBE"]
  step = 1
  busy = 1
  await dialog "FIRST LINE HERE IS SECOND LINE HERE" choice ["FIRST CHOICE", "SECOND"]
  step = 2
  loop { yield }
}
scene S {
  messages rows 2 at row 16
  spawn Talker(pos: (0, 0))
  loop {
    if busy == 1 {
      t += 1
      text "...................................................................................................................{t}" at (0, 0) on bg
    }
    yield
  }
}
start S
"#;

fn dialog_presses() -> Vec<(u32, &'static [&'static str])> {
    vec![
        (34, &["right"]),
        (36, &["right"]),
        (38, &["a"]),
        (50, &["a"]),
        (60, &["a"]),
        (70, &["right"]),
        (75, &["b"]),
    ]
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_dialogs_offer_their_choice_as_the_interpreters_do() {
    must_agree("tw-dialogs", DIALOGS, &input(90, &dialog_presses()));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_dialogs_box_shows_the_glyphs_the_interpreter_shows() {
    for ticks in [33, 37, 55, 61, 62, 63, 72, 80] {
        let Some(d) = box_differences("tw-dialogcells", DIALOGS, &dialog_presses(), ticks, 16)
        else {
            return;
        };
        assert!(d.is_empty(), "after {ticks} ticks:\n{}", d.join("\n"));
    }
}

/// A font of `chars` whose glyph for `c` has `c`'s code in its top row
/// and a full second row (text_cells.rs's).
fn coded_font(chars: &[char]) -> FontAsset {
    FontAsset {
        source: "coded".into(),
        label: "Coded".into(),
        fixed: true,
        glyphs: chars
            .iter()
            .map(|&c| FontGlyph {
                key: c.to_string(),
                width: 8,
                rows: [(c as u32 & 0xFF) as u8, 0xFF, 0, 0, 0, 0, 0, 0],
                origin: GlyphOrigin::Drawn,
            })
            .collect(),
    }
}

/// Each cell of a bottom box from screen row `top` where the ROM's window
/// map, after `ticks` ticks of `presses`, holds another glyph than the
/// interpreter's frame shows there; None when the test skips.
pub(crate) fn box_differences(
    name: &str,
    source: &str,
    presses: &[(u32, &[&str])],
    ticks: u32,
    top: usize,
) -> Option<Vec<String>> {
    box_series(name, source, presses, &[ticks], top)
}

/// [`box_differences`] at each of `at` ticks, the ROM built once; each
/// difference names its tick. None when the test skips.
pub(crate) fn box_series(
    name: &str,
    source: &str,
    presses: &[(u32, &[&str])],
    at: &[u32],
    top: usize,
) -> Option<Vec<String>> {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return None;
    };
    let parses = vec![ldh_syntax::check(
        &format!("{name}.ldh"),
        &coded_game(source),
    )];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    let asm = ldh_gb::emit(&lir).expect("emits");
    let work = workdir("text-waits", name);
    let rom = build(&bin, &work, name, &asm)?;
    let layout = ldh_lower::layout_map(&lir);
    let sym = std::fs::read_to_string(rom.with_extension("sym")).unwrap();
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).unwrap();
    let (cols, rows) = (20usize, 18 - top);
    let reads: Vec<String> = (0..rows)
        .flat_map(|r| (0..cols).map(move |c| format!("u8[${:04X}]", 0x9C00 + 32 * r + c)))
        .collect();
    let read_cells = |serve: &mut Serve| -> Vec<u8> {
        serve
            .call(Op::Read(ReadArgs {
                reads: reads.clone(),
                since: None,
                allow_uninit: false,
            }))
            .unwrap()
            .reads
            .unwrap()
            .into_iter()
            .map(|r| r.value.expect("a map byte") as u8)
            .collect()
    };
    // One run of the longest prefix, read where each shorter prefix would
    // have stopped, in place of one run per prefix. A prefix with a key
    // change at its own last tick would see it early in the long run, so
    // those, and any prefix of no ticks, still run alone.
    let late = u32::from(plan.reads_after_drain());
    let apart = |ticks: u32| ticks == 0 || presses.iter().any(|(t, _)| *t == ticks);
    let longest = at.iter().copied().filter(|&t| !apart(t)).max();
    let mut shared: std::collections::BTreeMap<u32, Vec<u8>> = std::collections::BTreeMap::new();
    if let Some(longest) = longest {
        let mut serve = Serve::start(&bin, &work, Some((&format!("{name}-all"), &rom))).unwrap();
        let input = Input::from_json(&input(longest, presses)).unwrap();
        run_rom_observed(&mut serve, &plan, &input, &mut |tick, serve| {
            let ticks = tick + 1 - late.min(tick + 1);
            if tick + 1 >= late && at.contains(&ticks) && !apart(ticks) && ticks > 0 {
                shared.insert(ticks, read_cells(serve));
            }
            Ok(())
        })
        .unwrap();
    }
    let mut differ = Vec::new();
    let mut interp = ldh_interp::Interp::new(&checked).unwrap();
    let mut done = 0;
    for &ticks in at {
        let case = format!("{name}-{ticks}");
        let input = Input::from_json(&input(ticks, presses)).unwrap();
        let rom_cells = match shared.remove(&ticks) {
            Some(cells) => cells,
            None => {
                let mut serve = Serve::start(&bin, &work, Some((&case, &rom))).unwrap();
                run_rom(&mut serve, &plan, &input).unwrap();
                read_cells(&mut serve)
            }
        };
        if ticks < done {
            interp = ldh_interp::Interp::new(&checked).unwrap();
            done = 0;
        }
        for t in done..ticks {
            let held = held_at(&input, t);
            interp.tick(&held).unwrap();
        }
        done = ticks;
        let mut art = ldh_interp::Art::default();
        art.fonts.insert("coded".into(), coded_font(&lir.font));
        let frame = interp.frame(&art);
        let width = usize::from(frame.width);
        for r in 0..rows {
            for c in 0..cols {
                let px = |x: usize, y: usize| frame.shades[((top + r) * 8 + y) * width + c * 8 + x];
                let byte = (0..8).fold(0u8, |acc, x| (acc << 1) | u8::from(px(x, 0) == 3));
                let marked = (0..8).all(|x| px(x, 1) == 3);
                let want = if marked {
                    let i = lir
                        .font
                        .iter()
                        .position(|&f| (f as u32 & 0xFF) as u8 == byte)
                        .expect("a font glyph");
                    lir::FIRST_GLYPH + i as u8
                } else {
                    lir::BLANK_TILE
                };
                let got = rom_cells[r * cols + c];
                if got != want {
                    differ.push(format!(
                        "tick {ticks}: cell ({c}, {}): ROM glyph {got}, interpreter glyph {want}",
                        top + r
                    ));
                }
            }
        }
    }
    Some(differ)
}

/// The buttons `input` holds in tick `t`.
fn held_at(input: &Input, t: u32) -> Vec<Button> {
    input
        .keys
        .iter()
        .take_while(|k| k.tick <= t)
        .last()
        .map(|k| k.held.clone())
        .unwrap_or_default()
}
