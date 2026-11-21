//! Rulings ▸ Ninety-fourth round 4 (question 632 (a)): every kind has a
//! single slot, and a spawn with no `in` fills it even where the kind has
//! a pool. D-NOT-SINGLE-KIND says that the kind's name names no one actor
//! (there is a slot, but the name does not reach it), and the object sums
//! of 04 Revision 141 count the kind's single slot, not its pools, for a
//! spawn that names none.

fn parse(src: &str) -> ldh_syntax::Parse {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}\n{src}", p.errors());
    p
}

/// Every diagnostic: `CODE [text at the primary span] message | remedy`.
fn all(src: &str) -> Vec<String> {
    ldh_check::check(&[parse(src)])
        .diagnostics
        .iter()
        .map(|d| {
            let at = src
                .get(d.primary.start..d.primary.end)
                .unwrap_or("?")
                .trim();
            format!(
                "{} [{at}] {} | {}",
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

// ---- D-NOT-SINGLE-KIND's wording -------------------------------------------

#[test]
fn a_pooled_kinds_field_through_its_name_names_no_one_actor() {
    let src = "actor Paddle 8x8 {\n  pos: u8 = 0\n}\npool paddles: Paddle[2]\nvar x: u8 = 0\nproc p() {\n  x = Paddle.pos\n}\n";
    let d = all(src);
    assert!(
        d.iter().any(|d| d.ends_with(
            "Paddle.pos: Paddle has pool paddles, so Paddle names no one actor | iterate the pool, or unwrap its first: if let p = paddles.first"
        )),
        "{d:?}"
    );
}

// ---- 04 Revision 141: a spawn that names no pool fills the single slot ------

// Objects per sprite in 8×16 mode: 8x8 is 1, 32x32 is 8, 88x48 is 33.
const SPRITES: &str = "sprite dot 8x8 (a)
sprite boss 32x32 (a)
sprite tall 88x48 (a)
actor Dot 8x8 sprite dot {}
actor Boss 32x32 sprite boss {}
actor Tall 88x48 sprite tall {}
pool dots: Dot[8]
pool bosses: Boss[5]
pool talls: Tall[1]
";

fn stage(body: &str) -> String {
    format!("{SPRITES}scene Stage {{\n{body}\n}}\nstart Stage\n")
}

/// `spawn Boss()` fills Boss's single slot, 8 objects, not pool bosses'
/// 40, so Stage shows 8 + 8, under the table.
#[test]
fn a_spawn_naming_no_pool_counts_the_single_slot_not_the_pools() {
    let s = stage("  spawn Boss()\n  spawn Dot() in dots else { return }");
    assert_eq!(all(&s), Vec::<String>::new(), "{s}");
}

/// Both a pool spawn and a spawn naming none: the slot and the pool count.
#[test]
fn a_spawn_naming_no_pool_beside_a_pool_spawn_counts_both() {
    let s = stage(
        "  spawn Boss()\n  spawn Boss() in bosses else { return }\n  spawn Dot() in dots else { return }",
    );
    assert_eq!(
        all(&s),
        [
            "W-OAM-OVERSUBSCRIBED [Stage] scene Stage can show 56 objects at once (pool dots 8 × 1, Boss 8, pool bosses 5 × 8); OAM holds 40 | shrink a pool, or declare sprites cycle in the scene so the excess takes turns"
        ],
        "{s}"
    );
}

/// A kept pooled kind spawned with no `in` keeps its one slot: Dot takes
/// 1 of 40, and Tall's 33 fit (pool dots' 8 would leave Tall 32).
#[test]
fn a_kept_kind_spawned_naming_no_pool_keeps_its_single_slot() {
    let s =
        stage("  sprites cycle keep Dot\n  spawn Dot()\n  spawn Tall() in talls else { return }");
    assert_eq!(all(&s), Vec::<String>::new(), "{s}");
}

/// The single slot counts in the keep's sum and its terms.
#[test]
fn a_kept_kind_spawned_naming_no_pool_shows_its_slot_in_the_sum() {
    let s = stage(
        "  sprites cycle keep Boss, Dot\n  spawn Boss()\n  spawn Dot()\n  spawn Dot() in dots else { return }",
    );
    // Boss 8 + Dot 1 + pool dots 8 = 17, over a line's 10.
    let d = all(&s);
    assert!(
        d.iter().any(|d| d.starts_with(
            "W-CYCLE-KEEP-LINE [sprites cycle keep Boss, Dot] scene Stage keeps 17 objects (Boss 8, Dot 1, pool dots 8 × 1)"
        )),
        "{s}\n{d:?}"
    );
}

/// A pool parameter's spawn still counts the pool passed, not the slot.
#[test]
fn a_pool_parameters_spawn_counts_the_pool_passed() {
    let s = format!(
        "{SPRITES}proc fill(into: pool Boss) {{\n  spawn Boss() in into else {{ return }}\n}}\nscene Stage {{\n  fill(bosses)\n  spawn Dot() in dots else {{ return }}\n}}\nstart Stage\n"
    );
    let d = all(&s);
    assert!(
        d.iter().any(|d| d.starts_with(
            "W-OAM-OVERSUBSCRIBED [Stage] scene Stage can show 48 objects at once (pool dots 8 × 1, pool bosses 5 × 8)"
        )),
        "{s}\n{d:?}"
    );
}

// ---- W-PARTS-SHARED: a pooled kind's single slot counts ---------------------

const LEAD: &str = "sprite lead 32x32 (rest) part hat (bare, wide)
actor A 32x32 sprite lead { }
pool band: A[1]
";

fn shared(src: &str) -> Vec<String> {
    all(src)
        .into_iter()
        .filter(|d| d.starts_with("W-PARTS-SHARED"))
        .collect()
}

/// A pool of one plus a spawn naming no pool, which fills the kind's
/// single slot: two actors show sprite lead.
#[test]
fn a_pool_of_one_and_the_single_slot_hold_two() {
    let src = format!(
        "{LEAD}scene Stage {{\n  spawn A(pos: (0, 0)) in band\n  spawn A(pos: (40, 0))\n}}\n"
    );
    assert_eq!(
        shared(&src),
        [
            "W-PARTS-SHARED [Stage] scene Stage can hold two actors showing sprite lead, which has parts: both show one look | give each actor its own sprite, or drop the parts"
        ],
        "{src}"
    );
}

/// The single slot filled by a proc the scene calls counts too.
#[test]
fn a_single_slot_a_called_proc_fills_counts() {
    let src = format!(
        "{LEAD}proc more() {{\n  spawn A(pos: (40, 0))\n}}\nscene Stage {{\n  spawn A(pos: (0, 0)) in band\n  more()\n}}\n"
    );
    assert_eq!(shared(&src).len(), 1, "{src}");
}
// The pool of one alone and the single slot alone stay clean:
// thirty_seventh_round.rs ▸ a_pool_of_one_is_clean and
// a_single_kind_spawned_twice_is_clean.

// ---- W-PARTS-SHARED: a pool counts only where a reached spawn names it -----

const PAIR: &str = "sprite lead 32x32 (rest) part hat (bare, wide)
actor A 32x32 sprite lead { }
pool band: A[2]
";

/// No spawn names pool band, so A's only member is its single slot.
#[test]
fn a_pool_no_spawn_names_is_not_counted() {
    let src = format!("{PAIR}scene Stage {{\n  spawn A(pos: (0, 0))\n}}\n");
    assert_eq!(shared(&src), Vec::<String>::new(), "{src}");
}

/// A map legend's spawn names no pool, so it fills the single slot only.
#[test]
fn a_legend_spawn_of_a_pooled_kind_counts_the_single_slot_only() {
    let src = format!(
        "{PAIR}map stage1 legend {{ '.': floor, 'a': floor spawn A }} \"\"\"\n.a\n\"\"\"\nscene Stage {{\n  map stage1\n}}\n"
    );
    assert_eq!(shared(&src), Vec::<String>::new(), "{src}");
}

/// Another scene's spawn into the pool does not count here.
#[test]
fn a_pool_only_another_scene_spawns_into_is_not_counted() {
    let src = format!(
        "{PAIR}scene One {{\n  spawn A(pos: (0, 0)) in band\n}}\nscene Two {{\n  spawn A(pos: (0, 0))\n}}\n"
    );
    let got = shared(&src);
    assert_eq!(got.len(), 1, "{src}\n{got:?}");
    assert!(got[0].starts_with("W-PARTS-SHARED [One]"), "{got:?}");
}

/// The pool passed to a proc that spawns into its parameter counts.
#[test]
fn a_pool_passed_to_a_spawning_proc_counts() {
    let src = format!(
        "{PAIR}proc fill(into: pool A) {{\n  spawn A(pos: (0, 0)) in into else {{ return }}\n}}\nscene Stage {{\n  fill(band)\n}}\n"
    );
    assert_eq!(shared(&src).len(), 1, "{src}");
}

/// A pool named by a spawn in a proc the scene calls counts.
#[test]
fn a_pool_a_called_proc_spawns_into_counts() {
    let src = format!(
        "{PAIR}proc more() {{\n  spawn A(pos: (0, 0)) in band else {{ return }}\n}}\nscene Stage {{\n  more()\n}}\n"
    );
    assert_eq!(shared(&src).len(), 1, "{src}");
}
