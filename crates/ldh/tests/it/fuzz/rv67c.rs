//! Review rv67c's probes of ldh-fuzz (8ee9740e): each failing one is
//! marked `#[ignore = "rv67c F<n>: …"]`, the fix's red test.

use ldh_fuzz::judge;

fn untyped_key(src: &str) -> String {
    let j = judge(src);
    assert!(j.accepted && !j.typed, "{j:?}\n{src}");
    j.failures[0].key.clone()
}

/// The KNOWN entry `untyped: D-UNKNOWN-NAME` (leaf npJ5ln, filed for
/// `Actor.gap` through a pool of protocol Actor) silences every accepted
/// program the elaborator alone refuses as an unknown name: a method of an
/// array (4371f136's new refusal, which today's checker does not give),
/// an undeclared font (rulings ▸ Eightieth round 2, its own build leaf),
/// all of one key. A new class of that code is never reported.
#[test]
#[ignore = "rv67c F6: KNOWN key `untyped: D-UNKNOWN-NAME` silences every unknown-name class"]
fn distinct_unknown_name_classes_have_distinct_keys() {
    let gap = "game G { target: dmg, edition: 1 }\nprotocol Rival { lane: px }\nactor Car: Rival 8x8 {\n  lane: px = 0\n}\npool cars: Car[2]\nproc show(cs: pool Actor) {\n  for c in cs {\n    let g = c.gap\n  }\n}\nscene A {\n  show(cars)\n  loop { yield }\n}\nstart A\n";
    let push = "game G { target: dmg, edition: 1 }\nvar hs: u8[3] = [0, 0, 0]\nscene A {\n  hs.push(1)\n  loop { yield }\n}\nstart A\n";
    let font = "game G { target: dmg, edition: 1 }\nfont talk fixed\nscene A {\n  text \"Hi\" at (1, 2) font tolk\n  loop { yield }\n}\nstart A\n";
    let (g, p, f) = (untyped_key(gap), untyped_key(push), untyped_key(font));
    assert!(
        g != p && g != f && p != f,
        "gap {g:?}, push {p:?}, font {f:?}"
    );
}
