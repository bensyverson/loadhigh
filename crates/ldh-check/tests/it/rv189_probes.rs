//! Review rv189's probes of 5bb84faa (D-DEFAULT-NEEDS-TRAIL over a
//! default's `suspend` and a spawn's arguments; starts.rs ▸ spawned
//! following every default a spawn runs).

use super::rv101_probes::diags_files;

/// Lines 1 to 16: a game, two scenes, a flag and `proc leave`, whose
/// `goto B` is on line 13.
const BASE: &str = "game T { target: dmg, edition: 1 }\nscene S {\n  loop { yield }\n}\nscene B {\n  loop { yield }\n}\nstart S\nvar go: bool = false\nvar n: u8 = 0\nproc leave() -> u8 {\n  if go {\n    goto B\n  }\n  return 1\n}\n";

/// Each error as `line:col CODE: message`.
fn errors(decls: &str) -> Vec<String> {
    diags_files(&[("t.ldh", &format!("{BASE}{decls}"))])
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| {
            format!(
                "{}:{} {}: {}",
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message
            )
        })
        .collect()
}

/// `proc frz` suspends and writes nothing; `record R`'s default calls it.
const FRZ: &str = "proc frz() -> u8 {\n  suspend others { }\n  return 1\n}\nrecord R { b: u8 = frz() }\nactor K 8x8 {\n  x: u8 = 0\n  loop { yield }\n}\n";

/// A `fn` called in a spawn's argument whose body constructs a record
/// whose left-out default suspends: the construction runs in the spawn,
/// outside every trail. Some error must stand.
#[test]
fn a_fn_in_a_spawns_argument_reaching_a_suspend_is_refused() {
    let src = format!(
        "{FRZ}fn pick() -> u8 {{\n  let r = R()\n  return r.b\n}}\nscene P {{\n  spawn K(x: pick())\n  loop {{ yield }}\n}}\n"
    );
    assert_ne!(errors(&src), Vec::<String>::new());
}

/// The same suspend-only default reached from a field default through a
/// `fn`.
#[test]
fn a_field_default_reaching_a_suspend_through_a_fn_is_refused() {
    let src = format!(
        "{FRZ}fn pick() -> u8 {{\n  let r = R()\n  return r.b\n}}\nactor L 8x8 {{\n  k: u8 = pick()\n  loop {{ yield }}\n}}\n"
    );
    assert_ne!(errors(&src), Vec::<String>::new());
}

const KQ: &str = "record Q { b: u8 = leave() }\nactor K 8x8 {\n  q: Q = Q(b: 1)\n  x: u8 = 0\n  loop { yield }\n}\n";

/// A `fn` called in a spawn's argument whose body constructs a record
/// leaving out a default that goes to a scene: the construction runs in
/// the spawn, outside every trail. Some error must stand.
#[test]
fn a_fn_in_a_spawns_argument_constructing_a_trail_default_is_refused() {
    let src = format!(
        "{KQ}fn pick() -> u8 {{\n  let q = Q()\n  return q.b\n}}\nscene P {{\n  spawn K(x: pick())\n  loop {{ yield }}\n}}\n"
    );
    let got = errors(&src);
    assert_ne!(got, Vec::<String>::new());
}

/// The same `fn` called on a statement of the trail: its construction runs
/// on the trail (question 352), so only what refuses the fn itself may
/// stand.
#[test]
fn the_fn_called_on_the_trail_is_what_it_was() {
    let src = format!(
        "{KQ}fn pick() -> u8 {{\n  let q = Q()\n  return q.b\n}}\nscene P {{\n  let v = pick()\n  spawn K(x: v)\n  loop {{ yield }}\n}}\n"
    );
    let got = errors(&src);
    assert!(
        got.iter().all(|e| !e.contains("D-DEFAULT-NEEDS-TRAIL")),
        "{got:?}"
    );
}

/// A record given whole in a spawn's argument leaves out no default: its
/// own field's default is not run (03 ▸ Records), so the spawn is clean.
#[test]
fn a_record_given_whole_whose_type_default_goes_to_a_scene_is_clean() {
    let src = format!(
        "record O {{ q: Q = Q() }}\n{KQ}actor L 8x8 {{\n  o: O = O(q: Q(b: 1))\n  loop {{ yield }}\n}}\nscene P {{\n  spawn L(o: O(q: Q(b: 2)))\n  loop {{ yield }}\n}}\n"
    );
    assert_eq!(errors(&src), Vec::<String>::new());
}

/// A spawn's argument in a scene's script whose construction is a
/// method-free `if` expression's branch.
#[test]
fn a_construction_in_an_if_expression_argument_is_refused() {
    let src = format!(
        "{KQ}scene P {{\n  spawn K(q: if go {{ Q() }} else {{ Q(b: 1) }})\n  loop {{ yield }}\n}}\n"
    );
    let got = errors(&src);
    assert!(
        got.iter().any(|e| e.contains("D-DEFAULT-NEEDS-TRAIL")),
        "{got:?}"
    );
}

/// A spawn in a handler's body.
#[test]
fn a_spawn_in_a_handler_is_refused_at_its_argument() {
    let src = format!(
        "{KQ}event Hit\nscene P {{\n  on Hit {{\n    spawn K(q: Q())\n  }}\n  loop {{ yield }}\n}}\n"
    );
    let got = errors(&src);
    assert!(
        got.iter().any(|e| e.contains("D-DEFAULT-NEEDS-TRAIL")),
        "{got:?}"
    );
}

/// Following every default a spawn runs must not make a given field's
/// default a fact the spawner did not have when the default is pure: a
/// `fn` spawner is refused for the spawn alone.
#[test]
fn a_pure_given_default_adds_nothing_to_a_spawner() {
    let src = "fn twice(v: u8) -> u8 {\n  return v + v\n}\nactor K 8x8 {\n  x: u8 = twice(3)\n  loop { yield }\n}\nscene P {\n  spawn K(x: 1)\n  loop { yield }\n}\n";
    assert_eq!(errors(src), Vec::<String>::new());
}

/// A given field's default that reads a scene's field: the spawn runs it
/// (Fifty-fifth round 3), in the spawning scene. Spawned from scene P,
/// whose field it reads, that is clean.
#[test]
fn a_given_default_reading_the_spawning_scenes_field_is_clean() {
    let src = "scene P {\n  m: u8 = 4\n  spawn K(x: 1)\n  loop { yield }\n}\nactor K 8x8 {\n  x: u8 = P.m\n  loop { yield }\n}\n";
    let got = errors(src);
    assert_eq!(got, Vec::<String>::new());
}

/// Two kinds whose defaults spawn each other through given fields:
/// D-DEFAULT-SPAWNS-OWN-KIND now (rv186 F6). Their spawns elsewhere,
/// giving the fields, are still one finding each, not a flood.
#[test]
fn mutually_spawning_given_defaults_are_reported_once_each() {
    let src = "proc mka() -> u8 {\n  spawn A(k: 1)\n  return 1\n}\nproc mkb() -> u8 {\n  spawn C(k: 1)\n  return 1\n}\nactor A 8x8 {\n  k: u8 = mkb()\n  loop { yield }\n}\nactor C 8x8 {\n  k: u8 = mka()\n  loop { yield }\n}\nscene P {\n  spawn A(k: 2)\n  loop { yield }\n}\n";
    let got = errors(src);
    eprintln!("{got:#?}");
    assert!(!got.is_empty());
    let mut sorted = got.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), got.len(), "{got:#?}");
}

/// A protocol spawn into a pool parameter runs the passed pool's kind's
/// defaults (ldh-interp lifecycle.rs ▸ spawn_in), and its arguments
/// outside the trail too.
#[test]
fn a_protocol_spawns_argument_is_refused() {
    let src = format!(
        "{KQ}protocol Has {{ q: Q }}\npool ks: K[2]\nproc mk(p: pool Has) {{\n  spawn Has(q: Q()) in p\n}}\nscene P {{\n  mk(ks)\n  loop {{ yield }}\n}}\n"
    );
    let got = errors(&src);
    assert!(
        got.iter().any(|e| e.contains("D-DEFAULT-NEEDS-TRAIL")),
        "{got:?}"
    );
}

/// `n` spawns in one scene, each argument a construction leaving out a
/// default, and `n` spawns in procs: the check's time.
fn spawns_time(n: usize) -> std::time::Duration {
    let mut src = String::from(
        "game T { target: dmg, edition: 1 }\nrecord Q { b: u8 = 1 }\nactor K 8x8 {\n  q: Q = Q(b: 1)\n  x: u8 = 0\n  loop { yield }\n}\npool ks: K[2]\n",
    );
    src += "scene S {\n";
    for _ in 0..n {
        src += "  spawn K(q: Q(), x: 1) in ks\n";
    }
    src += "  loop { yield }\n}\nstart S\n";
    let t = std::time::Instant::now();
    let d = diags_files(&[("t.ldh", &src)]);
    let e = t.elapsed();
    assert!(
        d.iter().all(|d| d.severity != ldh_diag::Severity::Error),
        "{:?}",
        d.first().map(|d| d.message.clone())
    );
    e
}

/// The spawn-argument scan is linear in the spawns of a body (gotchas: a
/// scan per form goes quadratic).
#[test]
#[ignore = "pre-release: a time bound"]
fn prerelease_timing_rv189_spawn_arguments_scan_is_linear() {
    let small = spawns_time(1000);
    let big = spawns_time(4000);
    eprintln!("1000: {small:?}, 4000: {big:?}");
    assert!(big < small * 8, "1000: {small:?}, 4000: {big:?}");
}

/// A positional argument names its field in the report and the remedy.
#[test]
fn a_positional_arguments_field_is_named() {
    let src = format!("{KQ}scene P {{\n  spawn K(Q())\n  loop {{ yield }}\n}}\n");
    let got = errors(&src);
    assert!(
        got.iter()
            .any(|e| e.contains("in the argument q of spawn K")),
        "{got:?}"
    );
}

/// `actor K` conforms to `protocol Has`; `mk` spawns into a pool of it.
const HAS: &str = "record Q { b: u8 = leave() }\nprotocol Has { q: Q }\nactor K: Has 8x8 {\n  q: Q = Q(b: 1)\n  loop { yield }\n}\npool ks: K[2]\n";

/// Each diagnostic as `CODE: message | remedy`.
fn shown(decls: &str) -> Vec<String> {
    diags_files(&[("t.ldh", &format!("{BASE}{decls}"))])
        .iter()
        .map(|d| {
            format!(
                "{}: {} | {}",
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

/// A protocol spawn's positional argument: the field is the protocol's.
/// The report says "the argument  of spawn Has" and the remedy "pass :
/// v": argument_of looks the field up among `symbols.kinds` only.
#[test]
#[ignore = "red probe: review rv189 F2"]
fn a_protocol_spawns_positional_arguments_field_is_named() {
    let src = format!(
        "{HAS}proc mk(p: pool Has) {{\n  spawn Has(Q()) in p\n}}\nscene P {{\n  mk(ks)\n  loop {{ yield }}\n}}\n"
    );
    let all = shown(&src);
    assert!(
        all.iter()
            .any(|e| e.contains("in the argument q of spawn Has") && e.contains("pass q: v")),
        "{all:#?}"
    );
}

/// A protocol spawn's named argument, the program otherwise clean: one
/// finding.
#[test]
fn a_protocol_spawns_argument_alone() {
    let src = format!(
        "{HAS}proc mk(p: pool Has) {{\n  spawn Has(q: Q()) in p\n}}\nscene P {{\n  mk(ks)\n  loop {{ yield }}\n}}\n"
    );
    let all = shown(&src);
    assert_eq!(all.len(), 1, "{all:#?}");
}

/// A protocol spawn from a kind's own default into a pool of that kind:
/// the default spawns another of its own kind before this one is made
/// (D-DEFAULT-SPAWNS-OWN-KIND), as `spawn K() in ks` there is. The check
/// is clean: starts.rs ▸ spawned looks the spawn's second word up among
/// the actors, and a protocol is none, so a protocol spawn follows no
/// default at all (the interpreter runs every default of the passed
/// pool's kind; ldh-interp rv189_probes runs this program).
#[test]
#[ignore = "red probe: review rv189 F1"]
fn a_protocol_spawn_of_the_defaults_own_kind_is_refused() {
    let src = "protocol Has { k: u8 }\nactor K: Has 8x8 {\n  k: u8 = mk(ks)\n  loop { yield }\n}\npool ks: K[4]\nproc mk(p: pool Has) -> u8 {\n  spawn Has(k: 1) in p\n  return 1\n}\nscene P {\n  spawn K() in ks\n  loop { yield }\n}\n";
    let all = shown(src);
    assert!(
        all.iter()
            .any(|e| e.starts_with("D-DEFAULT-SPAWNS-OWN-KIND")),
        "{all:#?}"
    );
}

/// default_effects.rs ▸ a_spawn_runs_every_field_default_of_the_kind with
/// a protocol spawn: `s`'s spawn runs `A.hp`'s `bump()`, which writes
/// `cnt`, passed to `s` by value (D-EXCLUSIVITY in the kind-named twin).
#[test]
#[ignore = "red probe: review rv189 F1"]
fn a_protocol_spawns_default_writes_are_the_spawners() {
    let src = "game T { target: dmg, edition: 1 }\nscene S {\n  loop { yield }\n}\nstart S\nvar cnt: u8 = 0\nproc bump() -> u8 {\n  cnt += 1\n  return cnt\n}\nprotocol P { hp: u8 }\nactor A: P 8x8 {\n  hp: u8 = bump()\n  loop { yield }\n}\npool as_: A[2]\nproc s(x: u8, p: pool P) {\n  spawn P(hp: 1) in p\n}\nproc u() {\n  s(cnt, as_)\n}\n";
    let kind = src
        .replace("spawn P(hp: 1) in p", "spawn A(hp: 1) in as_")
        .replace("p: pool P", "p: u8")
        .replace("s(cnt, as_)", "s(cnt, 0)");
    let codes = |s: &str| -> Vec<String> {
        diags_files(&[("t.ldh", s)])
            .iter()
            .map(|d| d.code.name().to_owned())
            .collect()
    };
    assert!(
        codes(&kind).contains(&"D-EXCLUSIVITY".to_owned()),
        "{:?}",
        codes(&kind)
    );
    assert!(
        codes(src).contains(&"D-EXCLUSIVITY".to_owned()),
        "{:?}",
        codes(src)
    );
}

/// The kind-named twin of the protocol probe above.
#[test]
fn a_kind_spawn_of_the_defaults_own_kind_is_refused() {
    let src = "actor K 8x8 {\n  k: u8 = mk()\n  loop { yield }\n}\npool ks: K[4]\nproc mk() -> u8 {\n  spawn K(k: 1) in ks\n  return 1\n}\nscene P {\n  spawn K() in ks\n  loop { yield }\n}\n";
    let all = shown(src);
    assert!(
        all.iter()
            .any(|e| e.starts_with("D-DEFAULT-SPAWNS-OWN-KIND")),
        "{all:#?}"
    );
}

/// A spawn's argument whose left-out default kills the spawner, through a
/// `var` holding it: the code runs as the spawner, outside its trail, and
/// the interpreter stops the run as Unsupported ("a call in an expression
/// that stops its trail"; ldh-interp rv189_probes runs it). Some error
/// must stand.
#[test]
#[ignore = "red probe: review rv189 F3"]
fn a_spawns_argument_whose_default_kills_the_spawner_is_refused() {
    let src = "var victim: E? = none\nproc zap() -> u8 {\n  if let v = victim {\n    kill v\n  }\n  return 1\n}\nrecord Q { b: u8 = zap() }\nactor K 8x8 {\n  q: Q = Q(b: 1)\n  loop { yield }\n}\nactor E 8x8 {\n  wait 1\n  spawn K(q: Q())\n  loop { yield }\n}\nscene P {\n  victim = spawn E()\n  loop { yield }\n}\n";
    assert_ne!(errors(src), Vec::<String>::new());
}

/// A `when` trigger's condition, evaluated before any trail of its
/// handler, constructs a record whose left-out default goes to a scene
/// (ldh-interp rv189_probes runs it: Unsupported). Some error must stand.
#[test]
#[ignore = "red probe: review rv189 F4"]
fn a_when_conditions_default_reaching_a_goto_is_refused() {
    let src = "record Q { b: u8 = leave() }\nscene P {\n  when Q().b >= 1 {\n    n += 1\n  }\n  loop { yield }\n}\n";
    assert_ne!(errors(src), Vec::<String>::new());
}
