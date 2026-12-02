//! A parted sprite on the ROM against the interpreter (04 §7 ▸ Sprite
//! parts; question 783 (a); leaf 1gx7cK): its sheets composed by
//! ldh-assets, its slots placed as the sprite's sheet under the power-on
//! look, and the screen compared pixel for pixel with the interpreter's
//! frame, which draws the same slots from the composed art: the power-on
//! look. Wearing and changing parts is sprite_parts_stream.rs.

use gbcli_protocol::{Op, PixelsArgs, RunArgs, ShotArgs, ShotReadArgs};
use ldh_oracle::gbcli::Serve;

use crate::built_roms::build;
use crate::rv121_probes::shades_of;
use crate::support::{gbcli, workdir};

/// `lead`: 8x32 frames, `rest` and `sing` across, `who` a and b down.
/// Its top unit is a box under a and a bar under b, its bottom unit
/// differs by frame (the mouth): so the top is one slot both frames
/// share, the bottom one slot a frame.
pub(crate) fn lead() -> String {
    let mut rows = String::new();
    for who in 0..2 {
        for y in 0..32 {
            for frame in 0..2 {
                let mouth = if frame == 0 { 19..22 } else { 21..24 };
                let cells = match (who, y) {
                    (0, 0 | 15) => "33333333",
                    (0, 0..=15) => "3......3",
                    (0, 16 | 31) => "11111111",
                    (0, _) if mouth.start == y || mouth.end - 1 == y => "1.2222.1",
                    (0, _) if mouth.contains(&y) => "1.2..2.1",
                    (0, _) => "1......1",
                    (_, 0..=15) => "22222222",
                    (_, _) if frame == 1 => "11112222",
                    (_, _) if y % 2 == 0 => "12121212",
                    _ => "21212121",
                };
                rows.push_str(cells);
            }
            rows.push('\n');
        }
    }
    format!(
        "format gbcli-pixels 1\nsize 16 64\ncolor . clear\ncolor 1 #aaaaaa\ncolor 2 #555555\ncolor 3 #000000\nrows 0 0\n{rows}"
    )
}

/// `hat`: `cap` and `bare` across, `who` a and b down; the cap paints
/// the top unit's first rows, its middle clear so the box shows through.
pub(crate) fn hat() -> String {
    let mut rows = String::new();
    for who in 0..2 {
        for y in 0..32 {
            let cap = match (who, y) {
                (_, 0..=1) => "22222222",
                (0, 2) => "3.1111.3",
                (1, 2) => "1.3333.1",
                _ => "........",
            };
            rows.push_str(cap);
            rows.push_str("........\n");
        }
    }
    format!(
        "format gbcli-pixels 1\nsize 16 64\ncolor . clear\ncolor 1 #aaaaaa\ncolor 2 #555555\ncolor 3 #000000\nrows 0 0\n{rows}"
    )
}

pub(crate) const SOURCE: &str = "game P { target: dmg, edition: 1 }
sprite lead 8x32 from \"lead.pixels\" (rest, sing)
  part who (a, b)
  part hat from \"hat.pixels\" (cap, bare)
actor Singer 8x32 sprite lead { }
pool band: Singer[3]
scene S {
  spawn Singer(pos: (16, 24)) in band
  spawn Singer(pos: (40, 24), frame: lead.sing) in band
  spawn Singer(pos: (61, 30), frame: lead.sing, flip: true) in band
  loop { yield }
}
start S
";

/// The pixels where the ROM after `frames` frames differs from the
/// interpreter after `ticks` ticks, as `(x, y, interpreter, rom)`, and
/// how many of the interpreter's pixels are not shade 0.
/// A pixel that differs: `(x, y, interpreter, rom)`.
pub(crate) type Diff = (u32, u32, u8, u8);

fn differences(ticks: u32, frames: u64) -> Option<(Vec<Diff>, usize)> {
    let (diff, drawn, _) = compared(SOURCE, "power_on", ticks, frames)?;
    Some((diff, drawn))
}

/// [`differences`] for program `source` (over `lead()` and `hat()`) in work
/// folder `case`, and the interpreter's frame it compared.
pub(crate) fn compared(
    source: &str,
    case: &str,
    ticks: u32,
    frames: u64,
) -> Option<(Vec<Diff>, usize, ldh_interp::Framebuffer)> {
    let bin = gbcli()?;
    let work = workdir("parts", case);
    std::fs::write(work.join("lead.pixels"), lead()).unwrap();
    std::fs::write(work.join("hat.pixels"), hat()).unwrap();
    let parses = Box::leak(Box::new(vec![ldh_syntax::check("p.ldh", source)]));
    let checked = ldh_check::check(parses);
    let typed = checked.runnable().expect("checks");
    let plan = ldh_assets::plan(typed, &work);
    let art = ldh_assets::convert(&bin, &plan, &work.join("art")).expect("art converts");
    let parts = ldh_assets::parts::parts(typed, &art).expect("composes");
    assert_eq!(parts.len(), 1);
    let sheets = ldh_assets::sheets(typed, &art, &parts);
    let lir =
        crate::built_roms::optimized(ldh_lower::lower_with_art(&checked, &sheets).expect("lowers"));
    let asm = ldh_gb::emit(&lir).expect("emits");
    let rom = build(&bin, &work, "parts", &asm)?;
    let mut interp = ldh_interp::Interp::new(&checked).unwrap();
    let mut placement = ldh_interp::Placement::default();
    placement.parts.insert("lead".into(), parts[0].clone());
    interp.set_placement(placement);
    for _ in 0..ticks {
        interp.tick(&[]).unwrap();
    }
    let want = interp.frame(&art);
    let mut serve = Serve::start(&bin, &work, Some(("parts-power-on", &rom))).unwrap();
    serve
        .call(Op::Run(RunArgs {
            frames: Some(frames),
            ..RunArgs::default()
        }))
        .ok();
    let png = work.join("rom.png");
    let text = work.join("rom.pixels");
    serve
        .call(Op::Shot(ShotReadArgs {
            shot: ShotArgs {
                path: png.display().to_string(),
                scale: Some(1),
                crop: None,
                live: false,
                any_frame: false,
                screen: false,
            },
            since: None,
        }))
        .unwrap();
    serve
        .call(Op::Pixels(PixelsArgs {
            file: png.display().to_string(),
            text: Some(text.display().to_string()),
            ..PixelsArgs::default()
        }))
        .unwrap();
    let (w, h, got) = shades_of(&std::fs::read_to_string(&text).unwrap());
    assert_eq!((w, h), (u32::from(want.width), u32::from(want.height)));
    let drawn = want.shades.iter().filter(|&&s| s != 0).count();
    let diff = got
        .iter()
        .zip(&want.shades)
        .enumerate()
        .filter(|(_, (g, i))| g != i)
        .map(|(n, (g, i))| (n as u32 % w, n as u32 / w, *i, *g))
        .collect();
    Some((diff, drawn, want))
}

/// Three Singers, two frames and a flip, under the power-on look (a,
/// cap): the cap drawn over the box, the mouths by frame, on both
/// executors alike.
#[test]
fn a_parted_sprites_power_on_look_agrees_with_the_interpreter() {
    let Some((d, drawn)) = differences(10, 30) else {
        eprintln!("skipped: no gbcli or no RGBDS");
        return;
    };
    // Three frames of 8x32, less the clear inside the box and the mouth.
    assert!(drawn > 150, "the interpreter draws the Singers: {drawn}");
    assert!(
        d.is_empty(),
        "{} pixels differ, the first (x, y, interpreter, ROM): {:?}",
        d.len(),
        &d[..d.len().min(8)]
    );
}
