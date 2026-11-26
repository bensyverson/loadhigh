//! The built-in game font on both executors (ldh-std's `font`; 04 ▸ Which
//! font): a program whose `game` names no `font:` draws its `text`,
//! `center`, `menu` and `say` in ldh-std's glyphs, and the ROM's screen
//! equals the interpreter's pixel for pixel with no poked tile and no art
//! handed to either, so the ROM holds the glyphs it draws and loads them
//! at the numbers its map cells name.

use ldh_ir::Input;
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

use crate::built_roms::build;
use crate::support::{gbcli, workdir};
use crate::window_screens::gray_shades;

/// `source` after `ticks` ticks: the screen pixels that differ, each as
/// "(x, y): ROM s, interpreter t", at most a few, and how many pixels the
/// interpreter inks (so two blank screens do not agree); None when the
/// test skips.
fn differences(name: &str, source: &str, ticks: u32) -> Option<(Vec<String>, usize)> {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return None;
    };
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), source)];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    let asm = ldh_gb::emit(&lir).expect("emits");
    let work = workdir("builtin-font", name);
    let rom = build(&bin, &work, name, &asm)?;
    let layout = ldh_lower::layout_map(&lir);
    let sym = std::fs::read_to_string(rom.with_extension("sym")).unwrap();
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).unwrap();
    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).unwrap();
    let input = Input {
        ticks,
        keys: Vec::new(),
        pokes: Vec::new(),
    };
    run_rom(&mut serve, &plan, &input).unwrap();
    let tag = format!("after-{ticks}");
    crate::rv168_probes::shot(&mut serve, &work, &tag);
    let got =
        gray_shades(&std::fs::read_to_string(work.join(format!("rom-{tag}.pixels"))).unwrap());
    let mut interp = ldh_interp::Interp::new(&checked).unwrap();
    for _ in 0..ticks {
        interp.tick(&[]).unwrap();
    }
    let want = interp.frame(&ldh_interp::Art::default());
    assert_eq!(got.len(), want.shades.len(), "{name}: the screens' sizes");
    let width = usize::from(want.width);
    let differ: Vec<String> = got
        .iter()
        .zip(&want.shades)
        .enumerate()
        .filter(|(_, (g, w))| g != w)
        .map(|(i, (g, w))| format!("({}, {}): ROM {g}, interpreter {w}", i % width, i / width))
        .collect();
    let n = differ.len();
    let mut out: Vec<String> = differ.into_iter().take(8).collect();
    if n > out.len() {
        out.push(format!("… {n} pixels in all"));
    }
    let ink = want.shades.iter().filter(|&&s| s == 3).count();
    Some((out, ink))
}

fn agree(name: &str, source: &str, ticks: u32, at_least_ink: usize) {
    let Some((d, ink)) = differences(name, source, ticks) else {
        return;
    };
    assert!(
        d.is_empty(),
        "{name} after {ticks} ticks:\n{}",
        d.join("\n")
    );
    assert!(ink >= at_least_ink, "{name}: only {ink} inked pixels");
}

const GAME: &str = "game G { target: dmg, edition: 1 }\n";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_text_and_center_in_the_built_in_font_agree() {
    let src = format!(
        "{GAME}scene S {{\n  text \"Hello, World! 0123456789\" at (0, 1)\n  text \"jumpy~Quiz \\{{\\}} [a]\" at (1, 3) on bg\n  center(\"PAUSED\", 8)\n  wait 30\n}}\nstart S\n"
    );
    agree("text-center", &src, 3, 200);
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_u8_hole_in_the_built_in_font_agrees() {
    let src = format!(
        "{GAME}var n: u8 = 207\nscene S {{\n  text \"HP {{n:3}}\" at (2, 2)\n  wait 30\n}}\nstart S\n"
    );
    agree("hole", &src, 3, 60);
}

#[test]
fn a_menu_with_its_cursor_in_the_built_in_font_agrees() {
    let src = format!(
        "{GAME}scene S {{\n  let c = await menu [\"FIGHT\", \"RUN\"] at (2, 4)\n  wait 30\n}}\nstart S\n"
    );
    agree("menu", &src, 4, 100);
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_say_and_its_more_mark_in_the_built_in_font_agree() {
    let src = format!(
        "{GAME}scene S {{\n  messages rows 4 at row 14\n  await say \"Welcome to town!\" speed max\n  wait 30\n}}\nstart S\n"
    );
    for t in [3, 12] {
        agree(&format!("say-{t}"), &src, t, 100);
    }
}
