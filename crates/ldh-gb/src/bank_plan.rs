//! The bank plan (06 ▸ Banking; patterns.md Errata 102, 409): where each
//! movable unit of a banked game goes, from the bytes its measuring
//! build's `.map` gives each section. ROM0 first holds its fixed
//! sections, then the routines a tick calls most (a routine's call sites
//! in the program's own code, weighted through the routines that call it,
//! decide against their size), then scripts shared by scenes while it has
//! room; each scene family's scripts and its scenes' walks, with the
//! tables only they read, first-fit largest first into the switchable
//! banks; hUGEDriver's code and the songs as one group where they fit one
//! bank (patterns.md Errata 431); then the maps, each
//! `bank NAME` group whole, first-fit largest first (patterns.md Errata
//! 169); the other tables first-fit; each parted sprite's store first-fit
//! largest first (Errata 204).
//!
//! A routine outside ROM0 costs [`crate::switches::TRAMPOLINE_M`] more at
//! each call (switches.rs), so ROM0 goes to the routines whose calls a
//! tick save the most per byte of ROM0, not in the order of their bytes:
//! a small change in ROM0's room must not trade a hot routine for a cold
//! one (leaf `lVjAuF`, Errata 402's correction; review rv235 F1). A
//! routine's weight is its call sites in the program's own scripts, each
//! multiplied by the weight of the routine it sits in; a site in the
//! backend's fixed ROM0 code counts the routine called, not how often,
//! since a scene's lifecycle and the sound player look alike there. The
//! order is weight per net byte (its size less the trampoline reserve
//! ROM0 already holds), then weight, then fewer bytes, then index: the
//! greedy choice of a knapsack whose value is the calls a tick kept off
//! trampolines and whose cost is ROM0's bytes. A routine needing no net
//! byte (no larger than its trampoline) sorts first and always fits.
//!
//! The ROM0 pass stops at the first routine that does not fit, so the
//! set it places is a prefix of that fixed order and therefore monotone
//! in ROM0's room: more room only extends the prefix, so no byte another
//! change frees or spends can bank a routine it kept (rv235 F1). The rest
//! is left to the shared scripts, whose place costs no M-cycles a tick —
//! a scene's bank is mapped while it runs — so a script taking what the
//! routines leave cannot cost a tick anything. The routines ROM0 leaves
//! are banked after the scene families, each beside the callers it shares
//! the most calls with (plan_cost.rs), so a call within a bank is direct.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use ldh_ir::lir::{ArrayAt, Block, Op, Program};

use crate::banks::{
    BANK_BYTES, BankPlan, Banked, MAX_BANK, Place, ROM0_HEADROOM, RomOverflow, TRAMPOLINE_BYTES,
    TRAMPOLINES, Unit, script_scenes, section_sizes,
};

/// The constant tables `blocks` read.
fn tables_read(blocks: &[Block], out: &mut BTreeSet<usize>) {
    for op in blocks.iter().flat_map(|b| &b.ops) {
        if let Op::LoadAt {
            array: ArrayAt::Rom(n),
            ..
        }
        | Op::CopyTable { table: n, .. } = op
        {
            out.insert(*n);
        }
    }
}

/// Union-find over scenes.
struct Families(Vec<usize>);

impl Families {
    fn root(&mut self, s: usize) -> usize {
        let mut r = s;
        while self.0[r] != r {
            r = self.0[r];
        }
        self.0[s] = r;
        r
    }

    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.root(a), self.root(b));
        if a != b {
            self.0[a.max(b)] = a.min(b);
        }
    }
}

/// The switchable banks being filled, bank 1 at index 0.
#[derive(Default)]
struct Banks {
    used: Vec<u32>,
    held: Vec<Vec<(String, u32)>>,
}

impl Banks {
    /// Whether bank `bank` is open and has `bytes` of room.
    fn room(&self, bank: u16, bytes: u32) -> bool {
        usize::from(bank)
            .checked_sub(1)
            .and_then(|b| self.used.get(b))
            .is_some_and(|used| used + bytes <= BANK_BYTES)
    }

    /// The first bank `bytes` fits, `prefer` tried first, a new one opened
    /// where none has room.
    fn fit(&mut self, prefer: Option<u16>, name: &str, bytes: u32) -> Result<u16, RomOverflow> {
        let free = |b: usize, used: &[u32]| used[b] + bytes <= BANK_BYTES;
        let chosen = prefer
            .map(|b| usize::from(b) - 1)
            .filter(|&b| b < self.used.len() && free(b, &self.used))
            .or_else(|| (0..self.used.len()).find(|&b| free(b, &self.used)));
        let b = match chosen {
            Some(b) => b,
            None => {
                if bytes > BANK_BYTES {
                    return Err(RomOverflow {
                        bank: bank_number(self.used.len()),
                        over: bytes - BANK_BYTES,
                        contents: vec![(name.to_owned(), bytes)],
                        group: name.to_owned(),
                    });
                }
                self.used.push(0);
                self.held.push(Vec::new());
                self.used.len() - 1
            }
        };
        self.used[b] += bytes;
        self.held[b].push((name.to_owned(), bytes));
        let n = bank_number(b);
        if n > MAX_BANK {
            return Err(RomOverflow {
                bank: n,
                over: bytes,
                contents: largest(self.held[b].clone()),
                group: name.to_owned(),
            });
        }
        Ok(n)
    }
}

/// Bank index `b` (bank 1 at 0) as its number.
fn bank_number(b: usize) -> u16 {
    u16::try_from(b + 1).unwrap_or(u16::MAX)
}

/// `items` largest first, at most four.
fn largest(mut items: Vec<(String, u32)>) -> Vec<(String, u32)> {
    items.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    items.truncate(4);
    items
}

/// Whether the section line `line` is aligned (its padding counts
/// against ROM0).
fn aligned(line: &str) -> bool {
    line.contains("ALIGN[")
}

/// Whether the section line `line` sits at an address of its own, which
/// the linker places before any floating section.
fn placed(line: &str) -> bool {
    aligned(line) || line.contains("ROM0[")
}

/// The most padding one aligned section can cost: its alignment less one
/// byte (every aligned section here is `ALIGN[8]` at most).
const WORST_PADDING: u32 = 255;

/// ROM0's bytes the linker leaves empty around the sections it places at
/// addresses of their own, from the measuring build's `.map`: `obstacles`
/// are those sections as `(name, bytes, aligned)`, `floating` the other
/// sections that stay in ROM0 whatever the plan does, with their bytes,
/// and `movable` the units the plan may still leave in ROM0 (routines,
/// shared scripts, walks), which the map shows banked or not as the
/// measuring build left them. rgblink puts the aligned and fixed sections
/// first and then each floating one, largest first, at the lowest address
/// it fits, so a hole below an aligned section is filled by the floating
/// sections that fit it, and what none fits is the cost. A movable unit
/// that stays can take a hole before the sections that would have filled
/// it and leave a remainder none fits, so the cost is the worst of the
/// holes with none of them, with each alone, and with all of them (the
/// sets in between are not tried). A map with no address for an aligned
/// section (the measuring build linked it elsewhere) costs
/// [`WORST_PADDING`] each, and the estimate is never above that.
pub fn rom0_padding(
    map: &str,
    obstacles: &[(String, u32, bool)],
    aligned: u32,
    (floating, movable): (&[u32], &[u32]),
) -> u32 {
    let worst = WORST_PADDING * aligned;
    let starts = crate::banks::rom0_starts(map);
    let mut spans = Vec::new();
    for (name, bytes, is_aligned) in obstacles {
        let Some(&start) = starts.get(name) else {
            if *is_aligned {
                return worst;
            }
            continue;
        };
        spans.push((start, start + bytes));
    }
    spans.sort_unstable();
    let mut holes = Vec::new();
    let mut end = 0;
    for (start, stop) in spans {
        if start > end {
            holes.push(start - end);
        }
        end = end.max(stop);
    }
    let with = |extra: &[u32]| -> u32 {
        let mut left = holes.clone();
        let mut floats: Vec<u32> = floating.iter().chain(extra).copied().collect();
        floats.sort_unstable_by(|a, b| b.cmp(a));
        for bytes in floats {
            if let Some(hole) = left.iter_mut().find(|h| **h >= bytes) {
                *hole -= bytes;
            }
        }
        left.iter().sum()
    };
    let mut cost = with(&[]).max(with(movable));
    for unit in movable {
        cost = cost.max(with(&[*unit]));
    }
    cost.min(worst)
}

/// The banked layout of `p`, from `banked` (its measuring assembly and its
/// units) and the `.map` of that assembly's build.
pub fn plan(p: &Program, banked: &Banked, map: &str) -> Result<BankPlan, RomOverflow> {
    let sizes = section_sizes(map);
    let unit_of: HashMap<&str, Unit> = banked
        .units
        .iter()
        .map(|(name, u)| (name.as_str(), *u))
        .collect();
    let size = |u: Unit| -> u32 {
        banked
            .units
            .iter()
            .find(|(_, v)| *v == u)
            .and_then(|(name, _)| sizes.get(name))
            .copied()
            .unwrap_or(0)
    };
    let name_of = |u: Unit| -> String {
        match u {
            Unit::Script(s) => p.scripts[s].name.clone(),
            Unit::Routine(r) => p.routines[r].name.clone(),
            Unit::Table(n) => format!("Table{n}"),
            Unit::Map(h) => format!("map {}", p.maps[h].name),
            Unit::PartsStore(i) => format!("parts store {i}"),
            Unit::Tiles(i) => format!("tileset {}", p.tile_runs[i].tileset),
            Unit::FontTiles(i) => format!("font tiles {i}"),
            Unit::PictureTiles => "picture tiles".to_owned(),
            Unit::SpriteTiles => "sprite tiles".to_owned(),
            Unit::Walk(si) => format!("{} walk", p.scenes[si].name),
            Unit::Music => "music".to_owned(),
            Unit::Saves => "save routines".to_owned(),
        }
    };

    // ROM0's fixed bytes: every ROM section that is no unit and no
    // trampoline, each aligned one's worst padding, and the headroom.
    let mut fixed: Vec<(String, u32)> = Vec::new();
    let mut obstacles: Vec<(String, u32, bool)> = Vec::new();
    let mut aligned_sections = 0;
    for line in banked.asm.lines().filter(|l| l.starts_with("SECTION ")) {
        let Some(name) = line.split('"').nth(1) else {
            continue;
        };
        if unit_of.contains_key(name) || name.ends_with(&format!(":{TRAMPOLINES}")) {
            continue;
        }
        if let Some(&bytes) = sizes.get(name) {
            fixed.push((name.to_owned(), bytes));
            if placed(line) {
                obstacles.push((name.to_owned(), bytes, aligned(line)));
                aligned_sections += u32::from(aligned(line));
            }
        }
    }
    // A source beside the assembly (hUGEDriver's code, "Sound Driver") is
    // no section the assembly declares, so the measuring build left it
    // where its own text puts it: one it linked in ROM0 stays there, but
    // the driver's code where it shares a bank with the songs (below).
    let declared: BTreeSet<&str> = banked
        .asm
        .lines()
        .filter(|l| l.starts_with("SECTION "))
        .filter_map(|l| l.split('"').nth(1))
        .collect();
    let mut driver = None;
    for (name, bytes) in crate::banks::rom0_sections(map) {
        if declared.contains(name.as_str()) {
            continue;
        }
        if name == crate::hugedriver::CODE_SECTION {
            driver = Some(bytes);
        }
        fixed.push((name, bytes));
    }
    // The driver runs only with a song's bank mapped (music.rs ▸
    // MusicStart, MusicTick), so its code and every song's data share one
    // bank where they fit one, and ROM0 holds none of it (Errata 431).
    let music = driver.filter(|_| !p.songs.is_empty()).and_then(|code| {
        let songs: Option<u32> = p
            .songs
            .iter()
            .map(|s| {
                sizes
                    .get(&ldh_ir::lir::Song::data_section_of(&s.name))
                    .copied()
            })
            .sum();
        songs
            .map(|songs| code + songs)
            .filter(|&bytes| bytes <= BANK_BYTES)
    });
    if music.is_some() {
        fixed.retain(|(name, _)| name != crate::hugedriver::CODE_SECTION);
    }
    // Each routine needs ROM0 bytes wherever it goes: its own there, or
    // its trampoline's beside a bank; the least of the two is reserved
    // now (a routine smaller than a trampoline never needs one; rv160 S1).
    let reserve = |r: usize| size(Unit::Routine(r)).min(TRAMPOLINE_BYTES);
    let reserved: u32 = (0..p.routines.len()).map(reserve).sum();
    let floating: Vec<u32> = fixed
        .iter()
        .filter(|(name, _)| !obstacles.iter().any(|(o, ..)| o == name))
        .map(|(_, b)| *b)
        .collect();
    let shared = script_scenes(p);
    let movable: Vec<u32> = banked
        .units
        .iter()
        .filter(|(_, u)| match u {
            Unit::Routine(_) | Unit::Walk(_) => true,
            Unit::Script(s) => shared[*s].len() > 1,
            _ => false,
        })
        .filter_map(|(name, _)| sizes.get(name).copied())
        .collect();
    let padding = if aligned_sections > 0 {
        rom0_padding(map, &obstacles, aligned_sections, (&floating, &movable))
    } else {
        0
    };
    let rom0_fixed: u32 =
        fixed.iter().map(|(_, b)| b).sum::<u32>() + padding + ROM0_HEADROOM + reserved;
    if rom0_fixed > BANK_BYTES {
        let mut contents = largest(fixed);
        if !p.routines.is_empty() {
            contents.push((TRAMPOLINES.to_owned(), reserved));
        }
        return Err(RomOverflow {
            bank: 0,
            over: rom0_fixed - BANK_BYTES,
            contents,
            group: "the hardware layer and the actors' walks".to_owned(),
        });
    }
    let mut places = BTreeMap::new();
    let mut banks = Banks::default();
    // The save routines' section stays in ROM0 where the plan has room for
    // it — every build that fit before keeps the same plan and the same
    // bytes — and goes to a bank where it has none (question 771 (b)): the
    // paging that lets a slot or a record cross a save-RAM bank costs ~955
    // bytes, and the three entry points then need ROM0 trampolines (~90),
    // which the measuring build already counts in `fixed`, so keeping the
    // routines in ROM0 gives those bytes back.
    let saves = size(Unit::Saves);
    let save_tramps: u32 = (banked.asm.lines())
        .filter(|l| l.starts_with("SECTION "))
        .filter_map(|l| l.split('"').nth(1))
        .filter(|n| n.ends_with(":save trampolines"))
        .filter_map(|n| sizes.get(n).copied())
        .sum();
    let mut saves_banked = false;
    if saves > 0 && rom0_fixed + saves - save_tramps <= BANK_BYTES {
        places.insert(Unit::Saves, Place::Rom0);
    } else if saves > 0 {
        saves_banked = true;
    }
    let mut rom0_free = if saves > 0 && !saves_banked {
        BANK_BYTES - rom0_fixed + save_tramps - saves
    } else {
        BANK_BYTES - rom0_fixed
    };

    // Routines: ROM0 goes to the routines worth most per byte, by the
    // order above, and a routine outside ROM0 pays a trampoline's
    // M-cycles (switches.rs ▸ TRAMPOLINE_M) at each call. The pass stops
    // at the first routine that does not fit: the set is then a prefix of
    // the fixed order, so more room never banks a routine it kept (rv235
    // F1); a routine in ROM0 needs no trampoline, so its reserve is room
    // for it (rv160 S1). A banked routine takes a bank's room and its
    // trampoline's reserve. Placed before the shared scripts: a script's
    // place costs no M-cycles a tick.
    let graph = crate::plan_cost::call_graph(p, &banked.asm, &unit_of);
    let weight = &graph.weight;
    let routine_size = |r: usize| size(Unit::Routine(r));
    let mut routines: Vec<usize> = (0..p.routines.len()).collect();
    routines.sort_by(|&a, &b| {
        let (sa, sb) = (routine_size(a), routine_size(b));
        let (na, nb) = (sa.saturating_sub(reserve(a)), sb.saturating_sub(reserve(b)));
        let per_byte = match (na, nb) {
            (0, 0) => std::cmp::Ordering::Equal,
            (0, _) => std::cmp::Ordering::Less,
            (_, 0) => std::cmp::Ordering::Greater,
            _ => (u128::from(weight[b]) * u128::from(na))
                .cmp(&(u128::from(weight[a]) * u128::from(nb))),
        };
        per_byte
            .then_with(|| weight[b].cmp(&weight[a]))
            .then_with(|| sa.cmp(&sb))
            .then_with(|| a.cmp(&b))
    });
    let mut stopped = false;
    let mut banked_routines = Vec::new();
    for r in routines {
        let u = Unit::Routine(r);
        let bytes = size(u);
        if !stopped && bytes <= rom0_free + reserve(r) {
            rom0_free = rom0_free + reserve(r) - bytes;
            places.insert(u, Place::Rom0);
        } else {
            stopped = true;
            banked_routines.push(r);
        }
    }

    // Scripts shared by scenes go to ROM0 while it has room after the
    // routines, largest first; one that does not fit joins its scenes
    // into one family.
    let scenes = script_scenes(p);
    let mut families = Families((0..p.scenes.len()).collect());
    let mut shared: Vec<usize> = (0..p.scripts.len())
        .filter(|&s| scenes[s].len() > 1)
        .collect();
    shared.sort_by_key(|&s| (std::cmp::Reverse(size(Unit::Script(s))), s));
    for s in shared {
        let bytes = size(Unit::Script(s));
        if bytes <= rom0_free {
            rom0_free -= bytes;
            places.insert(Unit::Script(s), Place::Rom0);
            continue;
        }
        let mut members = scenes[s].iter();
        if let Some(&first) = members.next() {
            for &other in members {
                families.join(first, other);
            }
        }
    }

    // Each family's scripts and its scenes' walks, as one bucket, first-fit
    // largest first. Every family has one: a scene's walk goes to its
    // bank whether or not a script does (Errata 431).
    let mut buckets: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for si in 0..p.scenes.len() {
        buckets.entry(families.root(si)).or_default();
    }
    let walks_of = |families: &mut Families, root: usize| -> Vec<Unit> {
        (0..p.scenes.len())
            .filter(|&si| families.root(si) == root)
            .map(Unit::Walk)
            .filter(|u| unit_of.values().any(|v| v == u))
            .collect()
    };
    let mut family_walks: BTreeMap<usize, Vec<Unit>> = buckets
        .keys()
        .map(|&root| (root, walks_of(&mut families, root)))
        .collect();
    for (s, runs_in) in scenes.iter().enumerate() {
        if places.contains_key(&Unit::Script(s)) {
            continue;
        }
        if let Some(&si) = runs_in.iter().next() {
            buckets.entry(families.root(si)).or_default().push(s);
        }
    }
    // A walk that does not fit beside its family's scripts in one bank
    // falls back to ROM0, where every walk lived before they banked, if
    // ROM0 has room; the largest walks first, until the rest fit. Decided
    // here, after the routines and shared scripts took their ROM0 bytes
    // and before the tables and anything later read `rom0_free`, so the
    // bytes it takes are no one else's.
    for (root, walks) in &mut family_walks {
        let scripts: u32 = buckets[root].iter().map(|&s| size(Unit::Script(s))).sum();
        walks.sort_by_key(|&w| std::cmp::Reverse(size(w)));
        let mut held: u32 = scripts + walks.iter().map(|&w| size(w)).sum::<u32>();
        // Scripts past a bank alone are the family's overflow whatever a
        // walk does, so no walk spends ROM0 on them.
        while scripts <= BANK_BYTES
            && held > BANK_BYTES
            && let Some(&w) = walks.first()
            && size(w) <= rom0_free
        {
            rom0_free -= size(w);
            held -= size(w);
            places.insert(w, Place::Rom0);
            walks.remove(0);
        }
    }
    // A table only one family's scripts read joins its bucket: a scene's
    // working set shares a bank where it fits.
    let mut table_families: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    for (s, script) in p.scripts.iter().enumerate() {
        let mut read = BTreeSet::new();
        tables_read(&script.blocks, &mut read);
        let family = match places.get(&Unit::Script(s)) {
            Some(Place::Rom0) => None,
            _ => scenes[s].iter().next().map(|&si| families.root(si)),
        };
        for n in read {
            // usize::MAX: read from ROM0, or by no scene's scripts.
            table_families
                .entry(n)
                .or_default()
                .insert(family.unwrap_or(usize::MAX));
        }
    }
    for r in &p.routines {
        let mut read = BTreeSet::new();
        tables_read(&r.blocks, &mut read);
        for n in read {
            table_families.entry(n).or_default().insert(usize::MAX);
        }
    }
    let mut own_tables: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (&n, fams) in &table_families {
        if let (1, Some(&root)) = (fams.len(), fams.iter().next())
            && root != usize::MAX
        {
            own_tables.entry(root).or_default().push(n);
        }
    }
    // The units that must share the family's bank: its scripts and walks.
    let members = |root: usize| -> Vec<Unit> {
        buckets[&root]
            .iter()
            .map(|&s| Unit::Script(s))
            .chain(family_walks[&root].iter().copied())
            .collect()
    };
    let script_bytes = |root: usize| -> u32 { members(root).into_iter().map(size).sum() };
    let table_bytes = |root: usize| -> u32 {
        own_tables
            .get(&root)
            .map_or(0, |ts| ts.iter().map(|&n| size(Unit::Table(n))).sum())
    };
    let mut order: Vec<usize> = buckets.keys().copied().collect();
    order.sort_by_key(|&root| {
        (
            std::cmp::Reverse(script_bytes(root) + table_bytes(root)),
            root,
        )
    });
    let mut family_bank: BTreeMap<usize, u16> = BTreeMap::new();
    for root in order {
        let label = format!("scene {}", p.scenes[root].name);
        let whole = script_bytes(root) + table_bytes(root);
        // The bank that holds the whole working set, else one that holds
        // the scripts, whose tables then fit where they can.
        let bytes = if whole <= BANK_BYTES {
            whole
        } else {
            script_bytes(root)
        };
        let bank = banks.fit(None, &label, bytes).map_err(|mut e| {
            e.contents = largest(
                members(root)
                    .into_iter()
                    .map(|u| (name_of(u), size(u)))
                    .collect(),
            );
            e.group = p.scenes[root].name.clone();
            e
        })?;
        family_bank.insert(root, bank);
        for u in members(root) {
            places.insert(u, Place::Bank(bank));
        }
        if bytes == whole {
            for &n in own_tables.get(&root).into_iter().flatten() {
                places.insert(Unit::Table(n), Place::Bank(bank));
            }
        }
    }
    let first_bank = family_bank.values().next().copied().unwrap_or(1);
    let scene_banks: Vec<u16> = (0..p.scenes.len())
        .map(|si| {
            let root = families.root(si);
            family_bank.get(&root).copied().unwrap_or(first_bank)
        })
        .collect();

    // The banked routines, hottest first, each beside the callers (and
    // callees) already placed that its calls weigh most with, where that
    // bank has room: a call within one bank is direct (banks.rs ▸
    // routine_target), so the trampolines a tick pays are the calls that
    // cross banks. Placed by size alone, a routine's neighbors depended on
    // every other routine's bytes, and a change that shrank some routine
    // moved a hot callee away from its caller (leaf Q74h1X). Sizes still
    // read only the measuring build's `.map`, so it moves no byte.
    banked_routines.sort_by_key(|&r| {
        (
            std::cmp::Reverse(weight[r]),
            std::cmp::Reverse(size(Unit::Routine(r))),
            r,
        )
    });
    for r in banked_routines {
        let u = Unit::Routine(r);
        let bytes = size(u);
        let mut pull: BTreeMap<u16, u64> = BTreeMap::new();
        for &(neighbor, w) in &graph.neighbors[r] {
            if let Some(Place::Bank(b)) = places.get(&neighbor) {
                let sum = pull.entry(*b).or_default();
                *sum = sum.saturating_add(w);
            }
        }
        let mut wanted: Vec<(u16, u64)> = pull.into_iter().collect();
        wanted.sort_by_key(|&(b, w)| (std::cmp::Reverse(w), b));
        let prefer = wanted
            .into_iter()
            .map(|(b, _)| b)
            .find(|&b| banks.room(b, bytes));
        let bank = banks.fit(prefer, &name_of(u), bytes)?;
        places.insert(u, Place::Bank(bank));
    }

    // The driver and the songs, as one group, where they share a bank.
    if let Some(bytes) = music {
        let bank = banks.fit(None, &name_of(Unit::Music), bytes)?;
        places.insert(Unit::Music, Place::Bank(bank));
    }

    // Maps (question 753 (a); patterns.md Errata 169): each `bank NAME`
    // group whole, and each map naming none alone, first-fit largest
    // first, the bank of the first scene showing one of them tried first.
    // Every map read switches the map's bank in, so any bank is right.
    let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (h, m) in p.maps.iter().enumerate() {
        let key = match &m.bank {
            Some(name) => format!("bank {name}"),
            None => format!("map {}", m.name),
        };
        groups.entry(key).or_default().push(h);
    }
    let group_bytes = |maps: &[usize]| -> u32 { maps.iter().map(|&h| size(Unit::Map(h))).sum() };
    let mut order: Vec<(&String, &Vec<usize>)> = groups.iter().collect();
    order.sort_by_key(|(key, maps)| (std::cmp::Reverse(group_bytes(maps)), *key));
    for (key, maps) in order {
        let prefer = p
            .scenes
            .iter()
            .position(|s| {
                s.map.as_ref().is_some_and(|sm| {
                    sm.options
                        .iter()
                        .any(|o| maps.contains(&usize::from(o.map)))
                })
            })
            .map(|si| scene_banks[si]);
        let bank = banks.fit(prefer, key, group_bytes(maps)).map_err(|mut e| {
            e.contents = largest(
                maps.iter()
                    .map(|&h| (name_of(Unit::Map(h)), size(Unit::Map(h))))
                    .collect(),
            );
            e.group = key.clone();
            e
        })?;
        for &h in maps {
            places.insert(Unit::Map(h), Place::Bank(bank));
        }
    }

    // Scripts no scene runs (a kind no scene holds) go anywhere.
    for (s, runs_in) in scenes.iter().enumerate() {
        if runs_in.is_empty() {
            let u = Unit::Script(s);
            let bank = banks.fit(None, &name_of(u), size(u))?;
            places.insert(u, Place::Bank(bank));
        }
    }

    // The other tables: their family's bank where it has room, else the
    // first bank with room. Every table is read through FarRead, so any
    // bank is right; sharing one only keeps a scene's working set together.
    // A table read through a cursor is no unit: it stays in ROM0
    // (arrays.rs ▸ cursor_tables).
    let mut tables: Vec<usize> = (0..p.tables.len())
        .filter(|&n| !places.contains_key(&Unit::Table(n)))
        .filter(|&n| banked.units.iter().any(|(_, u)| *u == Unit::Table(n)))
        .collect();
    tables.sort_by_key(|&n| (std::cmp::Reverse(size(Unit::Table(n))), n));
    for n in tables {
        let u = Unit::Table(n);
        let prefer = own_tables
            .iter()
            .find(|(_, ts)| ts.contains(&n))
            .and_then(|(root, _)| family_bank.get(root).copied());
        let bank = banks.fit(prefer, &name_of(u), size(u))?;
        places.insert(u, Place::Bank(bank));
    }

    // Each parted sprite's store, each tileset's, font's and picture's
    // tiles, first-fit largest first: every read of one maps its bank (the
    // ROM0 index's `BANK(PartsDesc_<i>)`, ProgramInit's
    // `BANK(TilesetTiles<i>)`, PicturesInit's `BANK(PictureTiles)`), so
    // any bank is right (patterns.md Errata 204).
    let mut stores: Vec<Unit> = banked
        .units
        .iter()
        .map(|(_, u)| *u)
        .filter(|u| {
            matches!(
                u,
                Unit::PartsStore(_)
                    | Unit::Tiles(_)
                    | Unit::FontTiles(_)
                    | Unit::PictureTiles
                    | Unit::SpriteTiles
            )
        })
        .collect();
    stores.sort_by_key(|&u| (std::cmp::Reverse(size(u)), u));
    for u in stores {
        let bank = banks.fit(None, &name_of(u), size(u))?;
        places.insert(u, Place::Bank(bank));
    }

    // The save routines go to a bank of their own where ROM0 had no room
    // for them; placed last, so no family's or routine's bank moves for it.
    // Their data stays in ROM0 and is visible from the bank.
    if saves_banked {
        let bank = banks.fit(None, &name_of(Unit::Saves), saves)?;
        places.insert(Unit::Saves, Place::Bank(bank));
    }

    let mut used = vec![BANK_BYTES - rom0_free];
    used.extend(banks.used);
    Ok(BankPlan {
        scene_banks,
        places,
        used,
    })
}
