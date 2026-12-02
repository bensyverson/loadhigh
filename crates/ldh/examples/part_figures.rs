//! What a game's parted sprites cost: for each, its distinct 8x16 units,
//! slots, index entries and the tiles its slots take (two a slot), as
//! `ldh build` composes them, without lowering the game (04 §7 ▸ Sprite parts; 09 ▸ Sprite parts).
//! Needs gbcli (`LDH_GBCLI`, else `ldh build`'s own search).
//!
//! Usage: `cargo run -q -p ldh --example part_figures -- PATH`. The totals
//! line is what a game's sprite tile budget (128 tiles at `$8000`) counts.

fn main() {
    let Some(path) = std::env::args().nth(1) else {
        eprintln!("usage: part_figures PATH");
        std::process::exit(2);
    };
    // The art alone, not the lowering: a game over its sprite tile budget
    // is refused there, and its figures are what say by how much.
    let fail = |e: &dyn std::fmt::Debug| -> ! {
        eprintln!("part_figures: {e:?}");
        std::process::exit(1)
    };
    let g = ldh::game::load(&path, None).unwrap_or_else(|e| fail(&e));
    let checked = ldh::game::check(&path, &g).unwrap_or_else(|e| fail(&e));
    let typed = checked.runnable().expect("the game checks");
    let plan = ldh_assets::plan(
        typed,
        &std::path::absolute(&path).unwrap_or_else(|e| fail(&e)),
    );
    let work = ldh::build::scratch_dir("part-figures");
    let art = ldh_assets::convert(&ldh::build::gbcli(), &plan, &work).unwrap_or_else(|e| fail(&e));
    let parts = ldh_assets::parts::parts(typed, &art).unwrap_or_else(|e| fail(&e));
    let (mut units, mut slots, mut entries, mut tiles) = (0, 0, 0, 0);
    println!("sprite   units  slots  entries  tiles");
    for a in &parts {
        let e: usize = a.slots.iter().map(|s| s.entries.len()).sum();
        println!(
            "{:<8} {:>5} {:>6} {:>8} {:>6}",
            a.name,
            a.unit_count(),
            a.slots.len(),
            e,
            2 * a.slots.len()
        );
        units += a.unit_count();
        slots += a.slots.len();
        entries += e;
        tiles += 2 * a.slots.len();
    }
    println!(
        "{:<8} {units:>5} {slots:>6} {entries:>8} {tiles:>6}",
        "total"
    );
}
