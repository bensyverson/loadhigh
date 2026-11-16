//! Review rv131's lowering probes of commit d5963bf0: programs the
//! checker accepts that the lowering must lower or refuse by name, never
//! panic on.

use crate::support::lower_text;

const HEAD: &str = "game P { target: dmg, edition: 1 }\n";

/// `any` over a pool no code spawns into: statics.rs ▸ pool_group
/// panics ("every pool a spawn names has a group"), reached from
/// protocols.rs ▸ any_all.
#[test]
#[ignore = "red probe: rv131 F4"]
fn rv131_any_over_a_never_spawned_pool_does_not_panic() {
    let text = format!(
        "{HEAD}var e: bool = true\nactor D 8x8 {{ t: u8 = 4 }}\npool ds: D[2]\nscene S {{\n  every frame {{ e = any(ds, it.t > 0) }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let r = std::panic::catch_unwind(|| lower_text("p", &text).map(|_| ()));
    assert!(r.is_ok(), "the lowering panics");
}

/// A `for` over a pool no code spawns into, the same `pool_group`
/// (code_flow.rs ▸ the `for` lowering).
#[test]
#[ignore = "red probe: rv131 F4"]
fn rv131_for_over_a_never_spawned_pool_does_not_panic() {
    let text = format!(
        "{HEAD}var n: u8 = 0\nactor D 8x8 {{ t: u8 = 4 }}\npool ds: D[2]\nscene S {{\n  every frame {{\n    for d in ds {{ n += d.t }}\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let r = std::panic::catch_unwind(|| lower_text("p", &text).map(|_| ()));
    assert!(r.is_ok(), "the lowering panics");
}
