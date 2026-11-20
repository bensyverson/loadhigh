//! Review rv193's probes of f3d60b66's `power_cycle` ROM swap
//! (test_rom.rs): repeated cycles, several tests, a third scene.

use std::path::{Path, PathBuf};

fn gbcli() -> Option<PathBuf> {
    std::env::var_os("LDH_GBCLI").map(PathBuf::from)
}

fn both(name: &str, source: &str) -> Option<serde_json::Value> {
    let bin = gbcli()?;
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("rv193-{name}-cli"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("p.ldh"), source).unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args([
            "test",
            dir.join("p.ldh").to_str().unwrap(),
            "--on",
            "both",
            "--json",
        ])
        .env("LDH_GBCLI", &bin)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    Some(serde_json::from_str(text.trim()).unwrap_or_else(|e| panic!("{e}: {text}")))
}

const GAME: &str = "game G { target: dmg, edition: 1, sram: 8192 }
var best: u8 = 1 saved
var seen: u8 = 0
var got: bool = false
var down: u8 = 0
scene A {
  got = restore(0)
  best += 1
  save(0)
  every frame { seen = 1 }
  every frame { if held.a { down +%= 1 } }
  loop { yield }
}
scene B {
  every frame { seen = 2 }
  loop { yield }
}
scene C {
  best = 50
  save(0)
  every frame { seen = 3 }
  loop { yield }
}
start A
test T1 \"two cycles from B\" in B {
  hold a for 1
  tick 2
  power_cycle
  tick 2
  power_cycle
  tick 2
}
test T2 \"another in B\" in B {
  tick 1
  power_cycle
  tick 2
}
test T3 \"from C\" in C {
  tick 2
  power_cycle
  tick 2
  power_cycle
  tick 1
}
test T4 \"in A\" {
  tick 1
  power_cycle
  tick 1
}
test T5 \"in B again, no cycle\" in B {
  tick 3
}
";

#[test]
fn repeated_cycles_and_tests_in_other_scenes_agree() {
    let Some(v) = both("multi", GAME) else {
        eprintln!("skipped: no gbcli");
        return;
    };
    assert_eq!(v["result"]["tests"].as_array().unwrap().len(), 5);
    for t in v["result"]["tests"].as_array().unwrap() {
        assert_eq!(t["rom"]["status"], "pass", "{t}");
    }
}

/// A union nested at the same field name in two variants of an outer
/// union: the payload fields' views each wait only on the inner tag
/// (composite.rs views replaces the outer `when`), so two views of
/// `o.m.x` match whichever the outer variant is, and `Plan::place` takes
/// the first, `A`'s `m`, though the record holds `B`, whose `m` is a byte
/// further.
#[test]
fn a_nested_union_named_in_two_variants_is_placed_by_the_outer_variant() {
    let Some(v) = both(
        "nested",
        "game G { target: dmg, edition: 1 }
union In { P(x: u8), R }
union Out { A(m: In), B(pad: u8, m: In) }
var o: Out = Out.B(pad: 1, m: In.P(x: 3))
var t: u8 = 0
scene S {
  every frame { t += 1 }
  loop { yield }
}
start S
test N \"set\" {
  tick 2
  set o = Out.B(pad: 2, m: In.P(x: 9))
  tick 2
  expect t == 4
}
",
    ) else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let t = &v["result"]["tests"][0];
    assert_eq!(t["status"], "pass", "{v}");
    assert_eq!(t["rom"]["status"], "pass", "{v}");
}

/// The same, three unions deep, the inner one named under two variants at
/// each level: a poke lands on the variant every enclosing union holds.
#[test]
fn a_union_three_deep_named_in_two_variants_at_each_level_is_placed_by_all_of_them() {
    let Some(v) = both(
        "three-deep",
        "game G { target: dmg, edition: 1 }
union C { P(x: u8), R }
union B { A(m: C), D(pad: u8, m: C) }
union T { L(m: B), M(pad: u8, m: B) }
var o: T = T.M(pad: 1, m: B.D(pad: 2, m: C.P(x: 3)))
var t: u8 = 0
scene S {
  every frame { t += 1 }
  loop { yield }
}
start S
test N \"set\" {
  tick 2
  set o = T.M(pad: 5, m: B.D(pad: 6, m: C.P(x: 9)))
  tick 2
  expect t == 4
}
",
    ) else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let t = &v["result"]["tests"][0];
    assert_eq!(t["status"], "pass", "{v}");
    assert_eq!(t["rom"]["status"], "pass", "{v}");
}

/// The decode side: the trace reader keeps a payload field only while
/// every tag above it holds, so a held `A` is not read again through
/// `B`'s view of `m.x` (the inner tag's path is the same under both).
#[test]
fn a_held_variant_of_the_outer_union_is_not_read_through_the_other_variants_view() {
    let Some(v) = both(
        "decode",
        "game G { target: dmg, edition: 1 }
union In { P(x: u8), R }
union Out { A(m: In), B(pad: u8, m: In) }
var o: Out = Out.A(m: In.P(x: 3))
var after: u8 = 77
var t: u8 = 0
scene S {
  every frame { t += 1 }
  loop { yield }
}
start S
test N \"read\" {
  tick 2
  expect t == 2
}
",
    ) else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let t = &v["result"]["tests"][0];
    assert_eq!(t["status"], "pass", "{v}");
    assert_eq!(t["rom"]["status"], "pass", "{v}");
}
