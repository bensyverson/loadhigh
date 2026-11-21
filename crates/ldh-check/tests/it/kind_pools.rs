//! A kind with several pools (04 Revision 141: "every pool of its kind"):
//! every reader of a kind's pools sees all of them, in declaration order,
//! whichever order they are declared in (leaf `PwShkY`; review rv136 F2
//! was W-PARTS-SHARED reading only the last-declared pool). A spawn that
//! names no pool fills the kind's single slot (question 632 (a)), so its
//! failure is the slot's, never a pool's.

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

const PADDLE: &str = "actor Paddle 8x8 {\n  hp: u8 = 0\n}\n";

/// Paddle with pools `lefts` and `rights`, declared in `order`, the first
/// written first, then `rest`.
fn two_pools(order: [&str; 2], rest: &str) -> String {
    format!(
        "{PADDLE}pool {}: Paddle[2]\npool {}: Paddle[2]\nvar x: u8 = 0\n{rest}",
        order[0], order[1]
    )
}

const ORDERS: [[&str; 2]; 2] = [["lefts", "rights"], ["rights", "lefts"]];

/// D-NOT-SINGLE-KIND's message and remedy, naming `pool`.
fn not_single(at: &str, head: &str, pool: &str) -> String {
    format!(
        "D-NOT-SINGLE-KIND [{at}] {head}: Paddle has pool {pool}, so Paddle names no one actor | iterate the pool, or unwrap its first: if let p = {pool}.first"
    )
}

// ---- D-NOT-SINGLE-KIND names the first-declared pool -----------------------

/// A read through the kind's name (members.rs ▸ single_member).
#[test]
fn a_read_through_a_two_pool_kinds_name_names_its_first_pool() {
    for order in ORDERS {
        let src = two_pools(order, "proc p() {\n  x = Paddle.hp\n}\n");
        assert_eq!(
            all(&src),
            [not_single("Paddle", "Paddle.hp", order[0])],
            "{src}"
        );
    }
}

/// A write through the kind's name (place_base.rs ▸ pooled_single_place).
#[test]
fn a_write_through_a_two_pool_kinds_name_names_its_first_pool() {
    for order in ORDERS {
        let src = two_pools(order, "proc p() {\n  Paddle.hp = 1\n}\n");
        assert_eq!(
            all(&src),
            [not_single("Paddle.hp", "Paddle.hp", order[0])],
            "{src}"
        );
    }
}

/// `if let Paddle` (shape_refusals.rs ▸ single_kind_never_none).
#[test]
fn an_if_let_of_a_two_pool_kinds_name_names_its_first_pool() {
    for order in ORDERS {
        let src = two_pools(order, "proc p() {\n  if let Paddle {\n    x = 1\n  }\n}\n");
        assert_eq!(
            all(&src),
            [not_single("let Paddle", "let Paddle", order[0])],
            "{src}"
        );
    }
}

/// `Paddle.alive` is the single slot's, pooled or not: no refusal, and the
/// single-kind guard walk (single_kind.rs ▸ kind_at) still skips a pooled
/// kind's field read, which D-NOT-SINGLE-KIND alone refuses. Sound before
/// the change; kept as a regression test.
#[test]
fn a_two_pool_kinds_name_is_not_a_single_kind_to_the_guard_walk() {
    for order in ORDERS {
        let src = two_pools(
            order,
            "proc p() {\n  if Paddle.alive {\n    x = 1\n  }\n}\n",
        );
        assert_eq!(all(&src), Vec::<String>::new(), "{src}");
        let src = two_pools(order, "proc p() {\n  x = Paddle.hp\n}\n");
        let d = all(&src);
        assert!(
            !d.iter().any(|d| d.starts_with("D-SINGLE-KIND-UNGUARDED")),
            "{d:?}"
        );
    }
}

// ---- A spawn naming no pool can fail as the single slot's ------------------

/// `spawn Paddle()` with no `in` fills the single slot, so the reason
/// names the kind, not a pool (optional_judge.rs ▸ spawn_reason_of, for
/// both the elaborator and the flow walk).
#[test]
fn a_spawn_naming_no_pool_of_a_two_pool_kind_can_fail_as_the_slot() {
    for order in ORDERS {
        let src = two_pools(
            order,
            "scene Main {\n  let s = spawn Paddle()\n  x = s.hp\n}\nstart Main\n",
        );
        let d = all(&src);
        assert!(
            d.iter()
                .any(|d| d.contains("s may be none here (spawn of Paddle can fail)")),
            "{src}\n{d:?}"
        );
        assert!(!d.iter().any(|d| d.contains("spawn in")), "{d:?}");
    }
}

/// A spawn naming a pool still names that pool, whichever is declared
/// last. Sound before the change; kept as a regression test.
#[test]
fn a_spawn_into_either_pool_names_that_pool() {
    for order in ORDERS {
        for pool in order {
            let src = two_pools(
                order,
                &format!(
                    "scene Main {{\n  let s = spawn Paddle() in {pool}\n  x = s.hp\n}}\nstart Main\n"
                ),
            );
            let d = all(&src);
            let reason = format!("s may be none here (spawn in {pool} can fail)");
            assert!(d.iter().any(|d| d.contains(&reason)), "{src}\n{d:?}");
        }
    }
}

// ---- The object sums count every pool a scene spawns into ------------------

/// `sprites cycle keep Dot` with two pools of 8 Dots, both spawned into:
/// 16 kept objects, whichever pool is declared last (sprites_cycle.rs
/// counts a kind's pools from the pool list, and reads the kind only for
/// whether it has a pool). Sound before the change; kept as a regression
/// test.
#[test]
fn a_kept_kind_with_two_pools_counts_both() {
    for order in [["xs", "ys"], ["ys", "xs"]] {
        let src = format!(
            "sprite dot 8x8 (a)\nactor Dot 8x8 sprite dot {{}}\npool {}: Dot[8]\npool {}: Dot[8]\nscene Stage {{\n  sprites cycle keep Dot\n  spawn Dot() in xs else {{ return }}\n  spawn Dot() in ys else {{ return }}\n}}\nstart Stage\n",
            order[0], order[1]
        );
        let d = all(&src);
        let terms = format!(
            "keeps 16 objects (pool {} 8 × 1, pool {} 8 × 1)",
            order[0], order[1]
        );
        assert!(
            d.iter()
                .any(|d| d.starts_with("W-CYCLE-KEEP-LINE") && d.contains(&terms)),
            "{src}\n{d:?}"
        );
    }
}
