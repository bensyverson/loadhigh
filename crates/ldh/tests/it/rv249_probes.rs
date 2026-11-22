//! Review rv249's probes of the music path (37eb841c, 37ac29e4).

use std::path::{Path, PathBuf};

use ldh_ir::{Address, Layout, LayoutItem, SoundWriter};
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

const TUNE: &str = include_str!("song/tune.song");

/// gbcli as the crate's other ROM tests find it, failing rather than
/// skipping when it is missing.
fn gbcli() -> PathBuf {
    if let Some(p) = std::env::var_os("LDH_GBCLI") {
        return PathBuf::from(p);
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .map(|a| a.join("gbcli/target/debug/gbcli"))
        .find(|p| p.is_file())
        .expect("gbcli: set LDH_GBCLI or build the sibling checkout")
}

/// A game declaring `n` songs, each the same tune, whose scene plays song
/// number `play`.
fn many_songs(n: usize, play: usize) -> String {
    let mut s = String::from("game G { target: dmg, edition: 1 }\n");
    for i in 1..=n {
        s.push_str(&format!("song s{i} from \"assets/song/tune.song\"\n"));
    }
    s.push_str(&format!(
        "scene A {{\n  music s{play}\n  loop {{ yield }}\n}}\nstart A\n"
    ));
    s
}

/// The driver's register writes per tick, for 40 ticks, of `src`.
fn driver_writes(bin: &Path, name: &str, src: &str) -> Vec<Vec<(u16, u8)>> {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv249")
        .join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join(".gbcli")).unwrap();
    std::fs::create_dir_all(d.join("assets/song")).unwrap();
    std::fs::write(d.join("g.ldh"), src).unwrap();
    std::fs::write(d.join("assets/song/tune.song"), TUNE).unwrap();
    let path = d.join("g.ldh").display().to_string();
    let g = ldh::game::load(&path, None).unwrap();
    let checked = ldh::game::check(&path, &g).unwrap_or_else(|e| panic!("{e:?}"));
    let lowered =
        ldh::build::lower_and_emit_from(bin, &path, &checked, &ldh_opt::Passes::all(), None)
            .unwrap_or_else(|e| panic!("{e:?}"));
    let rom = d.join("g.gb");
    ldh_gbcli::build_asm_with(bin, &d.join("work"), &lowered.asm, &lowered.sources, &rom)
        .unwrap_or_else(|e| panic!("{e:?}"));
    let map = std::fs::read_to_string(rom.with_extension("map")).unwrap();
    let line = map
        .lines()
        .find(|l| l.contains("SECTION:") && l.contains("Sound Driver\"]"))
        .expect("the driver's section");
    let range = line.split("SECTION:").nth(1).unwrap().trim();
    let (from, rest) = range.split_once('-').unwrap();
    let to = rest.split_whitespace().next().unwrap();
    let hex = |s: &str| u16::from_str_radix(s.trim_start_matches('$'), 16).unwrap();
    let layout = ldh_lower::layout_map(&lowered.lir);
    let mut items: Vec<LayoutItem> = layout
        .items
        .iter()
        .filter(|i| !matches!(i, LayoutItem::Sound(_)))
        .cloned()
        .collect();
    items.push(LayoutItem::Sound(SoundWriter {
        from: Address::absolute(hex(from)),
        to: Address::absolute(hex(to) + 1),
    }));
    let sym = std::fs::read_to_string(rom.with_extension("sym")).unwrap();
    let plan = Plan::new(&Layout { items }, &Symbols::parse(&sym)).unwrap();
    let mut serve = Serve::start(bin, &d, Some((name, &rom))).unwrap();
    let input = ldh_ir::Input {
        ticks: 40,
        keys: Vec::new(),
        pokes: Vec::new(),
    };
    run_rom(&mut serve, &plan, &input)
        .unwrap()
        .into_iter()
        .map(|r| r.sound.unwrap_or_default())
        .collect()
}

/// Every song is the same tune, so playing the last of `n` must sound as
/// playing the first does. MusicStart's 3 × (n − 1) is 8-bit (ldh-gb
/// music.rs ▸ start): past song 86 it wraps and reads another entry.
fn last_sounds_as_first(n: usize) {
    let bin = gbcli();
    let first = driver_writes(&bin, &format!("rv249-songs{n}-first"), &many_songs(n, 1));
    let last = driver_writes(&bin, &format!("rv249-songs{n}-last"), &many_songs(n, n));
    assert!(first.iter().any(|w| !w.is_empty()), "the tune sounds");
    assert_eq!(first, last, "song {n} of {n} sounds unlike song 1");
}

#[test]
fn rv249_the_86th_of_86_songs_sounds_as_the_first() {
    last_sounds_as_first(86);
}

#[test]
fn rv249_the_87th_of_87_songs_sounds_as_the_first() {
    last_sounds_as_first(87);
}
