//! Review rv71's probes of 723107ec (the flow walk descends a chain only
//! through links the elaborator marked). Each case checked and found sound.

use super::rv66b_fixes::both_say;

const KINDS: &str = "actor U 8x8 {\n  hp: u8 = 1\n  mate: Ball? = none\n}\n\
                     record R {\n  m: Ball? = none\n}\n\
                     actor W 8x8 {\n  u: U = U()\n  ms: Ball?[2] = [none, none]\n  r: R = R()\n}\n\
                     proc hurt(x: Ball) {\n  n = 1\n}\n";

/// Today's checker's verdict on `body` after rv66b's head and `KINDS`.
fn today(body: &str) -> Vec<String> {
    both_say(&format!("{KINDS}{body}")).0
}

/// A chain read through an unwrapped name, through parentheses, a nested
/// field, a subscript, a record field, in a `guard let`, in a task and a
/// handler, read, killed, passed and written, is one D-OPTIONAL-UNCHECKED
/// at its optional link.
#[test]
fn rv71_marked_links_reach_every_chain_form() {
    let wrap =
        |stmt: &str| format!("proc p(w: W?, i: u8) {{\n  if let w {{\n    {stmt}\n  }}\n}}\n");
    let mut cases: Vec<(String, &str)> = [
        ("n = w.u.mate.hp", "w.u.mate"),
        ("n = (w.u).mate.hp", "(w.u).mate"),
        ("n = (w).u.mate.hp", "(w).u.mate"),
        ("n = w.ms[0].hp", "w.ms[0]"),
        ("n = (w.ms)[0].hp", "(w.ms)[0]"),
        ("kill (w.ms[i])", "w.ms[i]"),
        ("hurt(w.ms[i])", "w.ms[i]"),
        ("n = w.r.m.hp", "w.r.m"),
        ("kill w.r.m", "w.r.m"),
        ("hurt(w.r.m)", "w.r.m"),
        ("w.r.m.hp = 2", "w.r.m"),
        ("hurt((w.u).mate)", "(w.u).mate"),
        ("let x: Ball = w.u.mate\n    n = x.hp", "w.u.mate"),
    ]
    .into_iter()
    .map(|(s, at)| (wrap(s), at))
    .collect();
    cases.push((
        "proc p(w: W?) {\n  guard let w else { return }\n  n = w.u.mate.hp\n}\n".into(),
        "w.u.mate",
    ));
    cases.push((
        "task t(w: W?) {\n  if let w {\n    yield\n    n = w.u.mate.hp\n  }\n}\n".into(),
        "w.u.mate",
    ));
    cases.push((
        "actor H 8x8 {\n  o: W? = none\n  every frame {\n    if let x = o {\n      n = x.u.mate.hp\n    }\n  }\n}\n".into(),
        "x.u.mate",
    ));
    for (src, at) in cases {
        let got = today(&src);
        let want = format!("D-OPTIONAL-UNCHECKED {at} may be none here");
        assert!(
            got.len() == 1 && got[0].starts_with(&want),
            "{src}\n{got:#?}"
        );
    }
}

/// The same chains unwrapped, defaulted or compared are clean: no marked
/// link reports past its check.
#[test]
fn rv71_marked_links_report_nothing_past_a_check() {
    for stmt in [
        "n = w.u.mate?.hp ?? 0",
        "if let m = (w.u).mate {\n      n = m.hp\n    }",
        "n = w.u.hp",
        "n = (w.u).hp",
        "if w.u.mate != none {\n      n = 1\n    }",
        "n = w.ms[0]?.hp ?? 0",
        "if let m = w.r.m {\n      kill m\n    }",
    ] {
        let src = format!("proc p(w: W?) {{\n  if let w {{\n    {stmt}\n  }}\n}}\n");
        let got = today(&src);
        assert!(got.is_empty(), "{src}\n{got:#?}");
    }
}
