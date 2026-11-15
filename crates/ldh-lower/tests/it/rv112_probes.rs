//! Review rv112's probes of commit c3d8e167 (the LIR and the order
//! programs' lowering). Each red probe is a finding; see the report.

use ldh_ir::lir::{self, Op, Raise, Term};

use crate::support::{lower, lower_text};

fn script<'a>(p: &'a lir::Program, name: &str) -> &'a lir::Script {
    p.scripts
        .iter()
        .find(|s| s.name == name)
        .unwrap_or_else(|| {
            panic!(
                "no script {name}: {:?}",
                p.scripts.iter().map(|s| &s.name).collect::<Vec<_>>()
            )
        })
}

/// A local read on a loop's back edge after a wait is live across the
/// wait, and frames are not built: the lowering must refuse it by name,
/// not read a temporary the wait killed (patterns.md §1).
#[test]
fn local_read_after_wait_through_a_loop_back_edge_is_refused() {
    let text = "game P { target: dmg, edition: 1 }
var out: u8 = 0
scene S {
  let x: u8 = 5
  loop {
    out = x
    yield
  }
}
start S
";
    let r = lower_text("p", text);
    match r {
        Err(ldh_lower::LowerError::Unsupported { what, .. }) => {
            assert!(what.contains("live across a wait"), "{what}")
        }
        other => panic!("lowered a local live across a wait: {other:?}"),
    }
}

/// The same through a `while` whose body lets a second local after the
/// wait: the second takes the first's temporary.
#[test]
fn local_live_across_a_wait_in_a_while_is_refused() {
    let text = "game P { target: dmg, edition: 1 }
var out: u8 = 0
var y: u8 = 0
scene S {
  let x: u8 = 5
  while out < 200 {
    out +%= x
    wait 1
    let z: u8 = y + 1
    y = z
  }
  loop { yield }
}
start S
";
    let r = lower_text("p", text);
    assert!(
        matches!(r, Err(ldh_lower::LowerError::Unsupported { .. })),
        "lowered a local live across a wait: {:?}",
        r.map(|p| p
            .scripts
            .iter()
            .map(|s| s.blocks.clone())
            .collect::<Vec<_>>())
    );
}

/// An `emit` in a loop of an event handler runs nested (at its enterer's
/// place) on the first pass only; after the loop's wait it runs at the
/// handler's own turn. `on tick`'s raise must count both emitters: the
/// press handler's place (0, ahead) and `on go`'s own (2, behind `on
/// tick` at 1), so it compares; `Always` raises a record the walk has
/// already passed.
#[test]
fn an_emit_in_a_handlers_loop_counts_the_handlers_own_place() {
    let text = "game P { target: dmg, edition: 1 }
var n: u8 = 0
scene S {
  on press a { emit go }
  on tick {
    yield
    n +%= 1
  }
  on go {
    loop {
      emit tick
      yield
    }
  }
  loop { yield }
}
start S
";
    let p = lower_text("p", text).unwrap();
    let s = &p.scenes[0];
    let tick = p.events.iter().position(|e| e == "tick").unwrap();
    let d = s.dispatches.iter().find(|d| d.event == tick).unwrap();
    let raise = &d.entries[0].raise;
    assert!(
        matches!(raise, Raise::Compare { .. }),
        "`on tick`'s raise is {raise:?}, but `on go` emits from place 2 after its first wait"
    );
}

/// A `break` out of a `suspend others` body leaves the body: its bit must
/// be cleared (T16 at body end), or the suspension never ends.
#[test]
fn a_break_out_of_a_suspend_body_clears_its_bit() {
    let text = "game P { target: dmg, edition: 1 }
var n: u8 = 0
scene S {
  every frame { n +%= 1 }
  loop {
    suspend others {
      wait 2
      break
    }
  }
  loop { yield }
}
start S
";
    let p = match lower_text("p", text) {
        Ok(p) => p,
        Err(e) => panic!("refused: {e}"),
    };
    let main = script(&p, "S.main");
    let clears = main
        .blocks
        .iter()
        .flat_map(|b| &b.ops)
        .filter(|op| matches!(op, Op::SuspendClear(_)))
        .count();
    assert!(
        clears > 0,
        "no SuspendClear on the `break` path: {:#?}",
        main.blocks
    );
}

/// `repeat` is refused by the code lowering; check the shape facts never
/// see it lowered (control for first_waits' blind spots).
#[test]
fn repeat_is_refused_by_name() {
    let text = "game P { target: dmg, edition: 1 }
var n: u8 = 0
scene S {
  on press a { emit go }
  on go {
    repeat 2 { yield }
    n +%= 1
  }
  loop { yield }
}
start S
";
    let r = lower_text("p", text);
    assert!(
        matches!(r, Err(ldh_lower::LowerError::Unsupported { .. })),
        "{r:?}"
    );
}

/// 04 §3 and the interpreter (crates/ldh-interp/src/model.rs ▸ groups:
/// "each kind's pools in declaration order, then its single slot") walk a
/// kind's pools before its single slot; the interpreter's trace of this
/// program gives `order` 231 (pool ids 2, 3, then the single 1).
#[test]
fn a_kinds_pools_walk_before_its_single_slot() {
    let text = "game P { target: dmg, edition: 1 }
var order: u8 = 0
actor W 8x8 {
  id: u8 = 0
  every frame { order = order *% 10 +% id }
}
pool ws: W[2]
scene S {
  every frame { order = 0 }
  spawn W(id: 1)
  spawn W(id: 2) in ws
  spawn W(id: 3) in ws
  loop { yield }
}
start S
";
    let p = lower_text("p", text).unwrap();
    let walk: Vec<Option<String>> = p.scenes[0]
        .walk
        .iter()
        .filter_map(|s| match s {
            lir::WalkStep::Slots(g) => Some(p.groups[*g].pool.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        walk,
        vec![Some("ws".to_owned()), None],
        "walk order of W's groups"
    );
}

/// K8 raise's same-kind compare is a slot-base compare: it needs a kind's
/// slots at ascending addresses in walk order. A first pool that must sit
/// in one page is pushed to the next page, and a later pool of the same
/// kind first-fits into the gap before it.
#[test]
fn a_kinds_slots_ascend_in_walk_order_where_a_raise_compares_them() {
    let text = "game P { target: dmg, edition: 1 }
var n: u8 = 0
actor W 8x8 {
  a: u16 = 0
  b: u16 = 0
  on press a { emit go }
  on go {
    yield
    n +%= 1
  }
}
pool big: W[11]
pool small: W[2]
scene S {
  spawn W in big
  spawn W in small
  loop { yield }
}
start S
";
    let p = lower_text("p", text).unwrap();
    let compares = p.scenes[0]
        .dispatches
        .iter()
        .flat_map(|d| &d.entries)
        .any(|e| {
            matches!(
                e.raise,
                Raise::Compare {
                    kind_places: Some(_),
                    ..
                }
            )
        });
    let addrs: Vec<u16> = p.scenes[0]
        .walk
        .iter()
        .filter_map(|s| match s {
            lir::WalkStep::Slots(g) => Some(p.groups[*g].slots.clone()),
            _ => None,
        })
        .flatten()
        .collect();
    let ascending = addrs.windows(2).all(|w| w[0] < w[1]);
    assert!(
        !compares || ascending,
        "a same-kind compare over slots out of address order: {:x?} (record {})",
        addrs,
        p.kinds[0].record_size
    );
}

/// A `var`'s or field's initial value the lowering cannot fold must be
/// refused by name, never started at 0.
#[test]
fn a_start_value_it_cannot_fold_is_not_zero() {
    let text = "game P { target: dmg, edition: 1 }
let K: u8 = 7
var a: u8 = K
var b: u8 = 3 + 4
actor W 8x8 {
  c: u8 = K + 1
  every frame { a = c }
}
scene S {
  d: u8 = K
  spawn W
  loop { yield }
}
start S
";
    let p = match lower_text("p", text) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("refused: {e}");
            return;
        }
    };
    let starts: Vec<(String, i64)> = p
        .vars
        .iter()
        .chain(&p.kinds[0].fields)
        .chain(&p.scenes[0].fields)
        .filter(|f| ["a", "b", "c", "d"].contains(&f.name.as_str()))
        .map(|f| (f.name.clone(), f.start))
        .collect();
    assert_eq!(
        starts,
        vec![
            ("a".to_owned(), 7),
            ("b".to_owned(), 7),
            ("c".to_owned(), 8),
            ("d".to_owned(), 7)
        ]
    );
}

/// `every N` past a u16 is clamped by idle_and_end to 65,535 silently.
#[test]
fn every_past_a_u16_is_refused_or_kept() {
    let text = "game P { target: dmg, edition: 1 }
var n: u8 = 0
scene S {
  every 70000 { n +%= 1 }
  loop { yield }
}
start S
";
    let parses = vec![ldh_syntax::check("p.ldh", text)];
    let checked = ldh_check::check(&parses);
    if checked.runnable().is_none() {
        eprintln!("the checker refuses it");
        return;
    }
    match ldh_lower::lower(&checked) {
        Err(e) => eprintln!("refused: {e}"),
        Ok(p) => {
            let t = &p.scenes[0].trails[0];
            assert_eq!(t.trigger, lir::Trigger::Every(70000));
            assert!(
                !matches!(t.idle, lir::Idle::Timer(65535)),
                "every 70000 lowered as a 65,535 timer: {:?}",
                t.idle
            );
        }
    }
}

/// An `every N` handler whose body never waits: the checker's fact for it
/// is Timed (its trigger is a timer), the code's Never, and the assert
/// crashes the lowering with an internal error.
#[test]
fn an_every_n_handler_that_never_waits_lowers() {
    let text = "game P { target: dmg, edition: 1 }
var n: u8 = 0
scene S {
  every 30 { n +%= 1 }
  loop { yield }
}
start S
";
    let p = lower_text("p", text).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(p.scenes[0].trails[0].shape, lir::Shape::T);
}

/// Renaming kinds, scenes and events so name order reverses declaration
/// order changes nothing but the names.
#[test]
fn renaming_to_flip_name_order_changes_only_names() {
    for name in ["r19-nest", "r19-scenes", "r19-hit", "r13-walk", "r19-susp"] {
        let src = crate::support::source(name);
        let p = lower(name);
        let mut renamed = src.clone();
        let mut pairs: Vec<(String, String)> = Vec::new();
        let mut names: Vec<String> = p.kinds.iter().map(|k| k.name.clone()).collect();
        names.extend(p.scenes.iter().map(|s| s.name.clone()));
        for (i, n) in names.iter().enumerate() {
            let to = format!("Q{}{}", (b'z' - i as u8) as char, n);
            pairs.push((n.clone(), to));
        }
        // Implied events sit at file 0, byte 0, so their order is their
        // names' (gotchas 2026-11-13): keep it by one shared prefix.
        for n in &p.events {
            pairs.push((n.clone(), format!("qq{n}")));
        }
        for (from, to) in &pairs {
            renamed = replace_word(&renamed, from, to);
        }
        let q = lower_text(name, &renamed).unwrap_or_else(|e| panic!("{name}: {e}"));
        let mut qj = serde_json::to_string(&q).unwrap();
        for (from, to) in &pairs {
            qj = qj.replace(to.as_str(), from);
        }
        let back: lir::Program = serde_json::from_str(&qj).unwrap();
        assert_eq!(back.kinds, p.kinds, "{name}: kinds");
        assert_eq!(back.scenes, p.scenes, "{name}: scenes");
        assert_eq!(back.groups, p.groups, "{name}: groups");
        assert_eq!(back.memory, p.memory, "{name}: memory");
        assert_eq!(back.suspend_sites, p.suspend_sites, "{name}: sites");
        for (a, b) in back.scripts.iter().zip(&p.scripts) {
            let ops = |s: &lir::Script| -> Vec<(Vec<Op>, Term)> {
                s.blocks
                    .iter()
                    .map(|b| (b.ops.clone(), b.term.clone()))
                    .collect()
            };
            assert_eq!(ops(a), ops(b), "{name}: {}", b.name);
        }
    }
}

fn replace_word(text: &str, from: &str, to: &str) -> String {
    let mut out: Vec<u8> = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    let ident = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    while i < bytes.len() {
        if bytes[i..].starts_with(from.as_bytes())
            && (i == 0 || !ident(bytes[i - 1]))
            && bytes.get(i + from.len()).is_none_or(|&c| !ident(c))
        {
            out.extend_from_slice(to.as_bytes());
            i += from.len();
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap()
}

/// A pooled kind's trail holding two `others` sites: the CW_SUSP owner
/// test must pass the issuer while either site's bit is set, but the
/// LIR's `owner_test` names one site (the first).
#[test]
fn a_pooled_trail_with_two_sites_owner_tests_both() {
    let text = "game P { target: dmg, edition: 1 }
var gy: u8 = 0
actor W 8x8 {
  lead: bool = false
  on go {
    if lead {
      suspend others { wait 2 }
      suspend others { wait 3 }
    } else {
      yield
      gy += 1
    }
  }
}
pool ws: W[2]
scene F {
  on press a { emit go }
  spawn W(lead: false) in ws
  spawn W(lead: true) in ws
  loop { yield }
}
start F
";
    let p = lower_text("p", text).unwrap_or_else(|e| panic!("{e}"));
    let t = &p.kinds[0].trails[0];
    assert_eq!(t.sites.len(), 2);
    assert_eq!(
        t.owner_test, t.sites,
        "the owner test must cover every site the trail holds"
    );
}

/// 04 §6 compares two integer types by value: `i8 < u8` with -1 and 200
/// is true. LIR's Compare must carry operands of one type, or say how
/// two are compared.
#[test]
fn a_compare_of_two_integer_types_reaches_lir_of_one_type() {
    let text = "game P { target: dmg, edition: 1 }
var a: i8 = -1
var b: u8 = 200
var c: u16 = 300
var out: u8 = 0
scene S {
  every frame {
    if a < b { out = 1 }
    if b < c { out = 2 }
  }
  loop { yield }
}
start S
";
    let p = match lower_text("p", text) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("refused: {e}");
            return;
        }
    };
    for s in &p.scripts {
        for b in &s.blocks {
            if let Term::If {
                cond: lir::Cond::Compare { a, b, .. },
                ..
            } = &b.term
            {
                assert_eq!(a.ty(), b.ty(), "{}: compare of {a:?} and {b:?}", s.name);
            }
        }
    }
}

#[allow(dead_code)]
fn terms(p: &lir::Program, name: &str) -> Vec<Term> {
    script(p, name)
        .blocks
        .iter()
        .map(|b| b.term.clone())
        .collect()
}

#[allow(dead_code)]
fn order(name: &str) -> lir::Program {
    lower(name)
}
