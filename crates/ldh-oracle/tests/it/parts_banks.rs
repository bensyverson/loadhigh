//! Leaf PGh239 (2) (patterns.md Errata 204): in a banked game each parted
//! sprite's store is a movable unit (`Unit::PartsStore`) the bank plan
//! first-fits into the switchable banks. The music app's three stores,
//! about 31 KB, overflowed ROM0 at plan time; now they build banked, each
//! in a bank the ROM0 index names (Revision 1962), its descriptor and
//! tables beside it.

use std::path::Path;

use ldh_gb::{Place, Unit};

use crate::banks_rom::build_banked;
use crate::support::{gbcli, workdir};

const ART: &str = "../../fixtures/band/art";

fn art(file: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(ART)
        .join(file)
        .display()
        .to_string()
}

fn family(sprite: &str, sheet: &str, who: &str, hats: &str) -> String {
    format!(
        "sprite {sprite} 32x32 from \"{}\" (rest, sing, change)\n  part who ({who})\n  part hat from \"{}\" ({hats})\n  part trick from \"{}\" (plain, shades, phones, bowtie, feather, patch)\n",
        art(&format!("{sheet}.png")),
        art(&format!("{sheet}-hats.png")),
        art(&format!("{sheet}-tricks.png")),
    )
}

pub(crate) fn source() -> String {
    format!(
        "game G {{ target: dmg, edition: 1 }}\n{}{}{}\
         actor Lead 32x32 sprite lead {{ }}\nactor Bass 32x32 sprite bass {{ }}\nactor Drums 32x32 sprite drums {{ }}\n\
         scene S {{\n  spawn Lead(pos: (8, 16))\n  spawn Bass(pos: (48, 16))\n  spawn Drums(pos: (88, 16))\n  wait 2\n  lead.hat = .half\n  loop {{ yield }}\n}}\nstart S\n",
        family(
            "lead",
            "pulse",
            "froggy, amelia, sophia, huggy, zoey",
            "eighth, quarter, half"
        ),
        family(
            "bass",
            "wave",
            "floppy, cinnamon, snowy, sunny, beijo",
            "triangle, saw, round, square"
        ),
        family(
            "drums",
            "noise",
            "stripey, chocolate, jizo, squirrel, breadcat",
            "hiss, buzz"
        ),
    )
}

/// The music app's stores build banked, each placed in a switchable bank
/// by the plan, the bank the ROM's `.sym` puts its label in.
#[test]
fn a_banked_games_parts_stores_build_past_rom0() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let src = source();
    let parses = Box::leak(Box::new(vec![ldh_syntax::check("m.ldh", &src)]));
    let checked = ldh_check::check(parses);
    let typed = checked.runnable().expect("checks");
    let work = workdir("parts-banks", "music");
    let plan = ldh_assets::plan(typed, Path::new("."));
    let converted = ldh_assets::convert(&bin, &plan, &work.join("art")).expect("art converts");
    let parts = ldh_assets::parts::parts(typed, &converted).expect("composes");
    let sheets = ldh_assets::sheets(typed, &converted, &parts);
    let lir = crate::built_roms::optimized(
        ldh_lower::lower_with_parts(&checked, &sheets, &parts).expect("lowers"),
    );
    let banked = ldh_gb::emit_measuring(&lir).expect("measuring assembly");
    let stores: Vec<usize> = banked
        .units
        .iter()
        .filter_map(|(_, u)| match u {
            Unit::PartsStore(i) => Some(*i),
            _ => None,
        })
        .collect();
    assert_eq!(stores, [0, 1, 2], "{:?}", banked.units);
    let Some((rom, bank_plan)) = build_banked(&bin, &work, "music", &lir) else {
        return;
    };
    let sym = std::fs::read_to_string(rom.with_extension("sym")).unwrap();
    let bank_of = |label: &str| -> u16 {
        let at = sym
            .lines()
            .find(|l| l.split_whitespace().nth(1) == Some(label))
            .unwrap_or_else(|| panic!("no {label} in the .sym"));
        u16::from_str_radix(at.split(':').next().unwrap(), 16).unwrap()
    };
    for &i in &stores {
        let Place::Bank(bank) = bank_plan.place(Unit::PartsStore(i)) else {
            panic!("store {i} in ROM0: {bank_plan:?}");
        };
        assert!(bank >= 1, "{bank_plan:?}");
        assert_eq!(bank_of(&format!("PartsStore_{i}")), bank, "store {i}");
        // Its descriptor and tables lie beside the store, so one mapping
        // reaches all of them; only the index stays in ROM0.
        for table in ["PartsDesc", "PartsVariants", "PartsTiles", "PartsHeld"] {
            let label = format!("{table}_{i}");
            assert_eq!(bank_of(&label), bank, "{label} is not in the store's bank");
        }
    }
    assert_eq!(bank_of("PartsDescs"), 0, "the index is in ROM0");
    // Three bytes a sprite: its descriptor's address and the store's bank.
    let map = std::fs::read_to_string(rom.with_extension("map")).unwrap();
    let sizes = ldh_gb::section_sizes(&map);
    let (name, bytes) = sizes
        .iter()
        .find(|(name, _)| name.ends_with(":parts descriptors"))
        .unwrap_or_else(|| panic!("no parts descriptors section: {sizes:?}"));
    assert_eq!(
        *bytes,
        3 * stores.len() as u32,
        "{name} holds only the ROM0 index"
    );
}

/// Review rv168 F2: a part's tile count is a byte on the ROM, and a part
/// drawing in 128 slots draws in 256 tiles, where it wrapped to 0. The
/// lowering refuses such a sprite first today (its slots start at tile 2,
/// past the 256-tile block), so the emitter's refusal by name, as it
/// refuses a 256th slot, is tested on a lowered program whose art is
/// swapped for the 128-slot one.
#[test]
fn a_part_past_255_tiles_is_refused_by_name() {
    use ldh_assets::parts::{Sheets, compose};
    // 16x32 frames, each of its four units a picture of its own: four
    // slots a frame, all the first part's.
    let src = |frames: usize| {
        let names: Vec<String> = (0..frames).map(|f| format!("f{f}")).collect();
        format!(
            "game G {{ target: dmg, edition: 1 }}\nsprite lead 16x32 from \"lead.png\" ({})\n  part who (a)\n  part hat from \"hat.png\" (bare)\n\
             actor Lead 16x32 sprite lead {{ }}\nscene S {{\n  spawn Lead(pos: (8, 16))\n  loop {{ yield }}\n}}\nstart S\n",
            names.join(", ")
        )
    };
    let art = |frames: usize| {
        let unit = |n: usize| {
            let mut u = [0u8; 128];
            for (bit, px) in u.iter_mut().enumerate().take(16) {
                *px = if ((n + 1) >> bit) & 1 == 1 { 3 } else { 0 };
            }
            u[127] = 1;
            Some(u)
        };
        compose(&Sheets {
            name: "lead".into(),
            width: 16,
            height: 32,
            variants: vec![1, 1],
            base: vec![
                (0..frames)
                    .map(|f| (0..4).map(|p| unit(f * 4 + p)).collect())
                    .collect(),
            ],
            later: vec![vec![vec![vec![None; 4]]]],
            shifts: vec![],
        })
        .expect("composes")
    };
    let lowered = |frames: usize| {
        let parses = Box::leak(Box::new(vec![ldh_syntax::check("t.ldh", &src(frames))]));
        let checked = Box::leak(Box::new(ldh_check::check(parses)));
        let typed = checked.runnable().expect("checks");
        let parts = vec![art(frames)];
        let sheets = ldh_assets::sheets(typed, &ldh_interp::Art::default(), &parts);
        ldh_lower::lower_with_parts(checked, &sheets, &parts)
    };
    assert!(lowered(32).is_err(), "the lowering refuses 128 slots");
    let mut lir = lowered(16).expect("64 slots lower");
    assert!(ldh_gb::emit(&lir).is_ok(), "128 tiles emit");
    let big = art(32);
    assert_eq!((big.slots.len(), big.part_tiles(0)), (128, 256));
    lir.sprites.as_mut().expect("parted").parts[0].art = big;
    let e = ldh_gb::emit(&lir).expect_err("past 255 tiles").to_string();
    assert!(e.contains("lead") && e.contains("255 tiles"), "{e}");
}
