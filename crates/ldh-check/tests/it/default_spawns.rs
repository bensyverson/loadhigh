//! D-DEFAULT-SPAWNS-OWN-KIND (rulings ▸ Hundred-seventh round 4; review
//! rv109 F3, leaves `PWjDxd` and `i1OUnK`): a kind's field defaults run
//! while the actor they belong to is half made, holding its slot but not
//! yet in its pool's spawn order, so a default may not spawn another actor
//! of the same kind, through any depth of procs, record and parameter
//! defaults, and other kinds' spawns, which run every default of their
//! own, given or not. Every pool
//! counts: a `recycle` pool (whose only slot may be the half-made one, so
//! the spawn had no member to replace), a fixed pool, a pool parameter,
//! and a kind with no pool (its one slot). A spawn cannot be written in a
//! default itself (`spawn` is a statement or a `let`'s value), so every
//! report names the call, construction or spawn in the default that leads
//! to one, the proc that spawns and its line.

use ldh_diag::Diagnostic;

use super::rv101_probes::diags_files;

const HEAD: &str = "game T { target: dmg, edition: 1 }\n";

/// Lines 2 to 6: a scene that spawns `Shot` into `shots` and a start. A
/// test's own declarations start on line 7.
const SCENE: &str = "scene S {\n  spawn Shot(hp: 1) in shots\n  loop { yield }\n}\nstart S\n";

fn diags(decls: &str) -> Vec<Diagnostic> {
    diags_files(&[("t.ldh", &format!("{HEAD}{SCENE}{decls}"))])
}

/// Each diagnostic as `line:col CODE: message | remedy`.
fn all(decls: &str) -> Vec<String> {
    diags(decls)
        .iter()
        .map(|d| {
            format!(
                "{}:{} {}: {} | {}",
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

fn clean(decls: &str) {
    assert_eq!(all(decls), Vec::<String>::new(), "{decls}");
}

/// `proc more` (lines 7 to 10) spawns a `Shot` into `shots`.
const MORE: &str = "proc more() -> u8 {\n  spawn Shot() in shots\n  return 3\n}\n";

/// `actor Shot` (lines 11 to 15), its `k` defaulting to `more()`.
const SHOT: &str = "actor Shot 8x8 {\n  hp: u8 = 0\n  k: u8 = more()\n  loop { yield }\n}\n";

const REMEDY: &str = "give Shot.k a default that spawns nothing, and spawn the other Shot from Shot's script, which runs once this one is made";

fn refused(line: u32, col: u32, call: &str, at: u32, proc: &str) -> String {
    format!(
        "{line}:{col} D-DEFAULT-SPAWNS-OWN-KIND: the default of Shot.k runs {call}, which spawns another Shot at :{at} in {proc} before this one is made | {REMEDY}"
    )
}

#[test]
fn a_default_calling_a_proc_that_spawns_into_a_recycle_pool_is_refused() {
    let src = format!("{MORE}{SHOT}pool shots: Shot[2] recycle\n");
    assert_eq!(all(&src), [refused(13, 11, "more()", 8, "proc more")]);
}

#[test]
fn a_fixed_pool_is_refused_too() {
    let src = format!("{MORE}{SHOT}pool shots: Shot[2]\n");
    assert_eq!(all(&src), [refused(13, 11, "more()", 8, "proc more")]);
}

/// A kind with no pool has one slot (04 §3), which its half-made actor
/// holds.
#[test]
fn a_kind_with_no_pool_is_refused_too() {
    let src = "proc more() -> u8 {\n  spawn Shot()\n  return 3\n}\nactor Shot 8x8 {\n  hp: u8 = 0\n  k: u8 = more()\n  loop { yield }\n}\n";
    let got = diags_files(&[(
        "t.ldh",
        &format!("{HEAD}scene S {{\n  spawn Shot(hp: 1)\n  loop {{ yield }}\n}}\nstart S\n{src}"),
    )]);
    let shown: Vec<String> = got
        .iter()
        .map(|d| format!("{}:{} {}", d.primary.line, d.primary.col, d.message))
        .collect();
    assert_eq!(
        shown,
        [
            "13:11 the default of Shot.k runs more(), which spawns another Shot at :8 in proc more before this one is made"
        ]
    );
}

/// The probes' shape (crates/ldh-interp's recycle_running.rs and
/// rv109_probes.rs): the spawn runs only on a condition, and the spawn
/// gives every field, so the new actor runs no default; the half-made one
/// is still in the pool.
#[test]
fn a_spawn_under_a_condition_that_gives_every_field_is_refused() {
    let src = format!(
        "var go: u8 = 0\nproc more() -> u8 {{\n  if go == 1 {{\n    go = 0\n    let b = spawn Shot(hp: 5, k: 1) in shots\n    b.hp = 2\n  }}\n  return 3\n}}\n{SHOT}pool shots: Shot[1] recycle\n"
    );
    assert_eq!(all(&src), [refused(18, 11, "more()", 11, "proc more")]);
}

#[test]
fn a_spawn_through_a_pool_parameter_is_refused() {
    let src = format!(
        "proc fill(xs: pool Shot) -> u8 {{\n  spawn Shot() in xs\n  return 1\n}}\nproc more() -> u8 {{\n  let f = fill(shots)\n  return f\n}}\n{SHOT}pool shots: Shot[2]\n"
    );
    assert_eq!(all(&src), [refused(17, 11, "more()", 8, "proc fill")]);
}

#[test]
fn a_spawn_two_procs_down_names_the_innermost() {
    let src = format!(
        "proc inner() {{\n  spawn Shot() in shots\n}}\nproc more() -> u8 {{\n  inner()\n  return 3\n}}\n{SHOT}pool shots: Shot[2]\n"
    );
    assert_eq!(all(&src), [refused(16, 11, "more()", 8, "proc inner")]);
}

#[test]
fn a_record_default_the_default_constructs_is_followed() {
    let src = format!(
        "{MORE}record Q {{ b: u8 = more() }}\nactor Shot 8x8 {{\n  hp: u8 = 0\n  k: Q = Q()\n  loop {{ yield }}\n}}\npool shots: Shot[2]\n"
    );
    assert_eq!(all(&src), [refused(14, 10, "Q()", 8, "proc more")]);
}

#[test]
fn a_parameter_default_the_default_leaves_out_is_followed() {
    let src = format!(
        "{MORE}record Q {{ b: u8 = more() }}\nproc two(n: Q = Q()) -> u8 {{\n  return n.b\n}}\nactor Shot 8x8 {{\n  hp: u8 = 0\n  k: u8 = two()\n  loop {{ yield }}\n}}\npool shots: Shot[2]\n"
    );
    assert_eq!(all(&src), [refused(17, 11, "two()", 8, "proc more")]);
}

/// `Shot`'s default spawns a `Jet`, leaving out `Jet.j`, whose default
/// spawns a `Shot`: each kind's default reaches a spawn of its own kind,
/// so both are refused.
#[test]
fn another_kinds_left_out_default_is_followed() {
    let src = "proc more() -> u8 {\n  spawn Shot() in shots\n  return 3\n}\nproc launch() -> u8 {\n  spawn Jet() in jets\n  return 1\n}\nactor Jet 8x8 {\n  j: u8 = more()\n  loop { yield }\n}\nactor Shot 8x8 {\n  hp: u8 = 0\n  k: u8 = launch()\n  loop { yield }\n}\npool shots: Shot[2]\npool jets: Jet[2]\n";
    let got: Vec<String> = diags(src)
        .iter()
        .map(|d| format!("{}:{} {}", d.primary.line, d.primary.col, d.message))
        .collect();
    assert_eq!(
        got,
        [
            "16:11 the default of Jet.j runs more(), which spawns another Jet at :12 in proc launch before this one is made",
            "21:11 the default of Shot.k runs launch(), which spawns another Shot at :8 in proc more before this one is made",
        ]
    );
}

#[test]
fn each_default_that_reaches_one_is_reported() {
    let src = format!(
        "{MORE}actor Shot 8x8 {{\n  hp: u8 = 0\n  k: u8 = more()\n  m: u8 = more()\n  loop {{ yield }}\n}}\npool shots: Shot[2]\n"
    );
    let at: Vec<(u32, u32)> = diags(&src)
        .iter()
        .map(|d| (d.primary.line, d.primary.col))
        .collect();
    assert_eq!(at, [(13, 11), (14, 11)]);
}

// ---- Not reached ---------------------------------------------------------------

/// The remedy: the script runs once the actor is made.
#[test]
fn a_spawn_in_the_kinds_script_is_clean() {
    clean(
        "var go: u8 = 0\nactor Shot 8x8 {\n  hp: u8 = 0\n  if go == 1 {\n    go = 0\n    spawn Shot() in shots\n  }\n  loop { yield }\n}\npool shots: Shot[2] recycle\n",
    );
}

#[test]
fn a_default_spawning_another_kind_is_clean() {
    clean(
        "proc launch() -> u8 {\n  spawn Jet() in jets\n  return 1\n}\nactor Jet 8x8 {\n  j: u8 = 0\n  loop { yield }\n}\nactor Shot 8x8 {\n  hp: u8 = 0\n  k: u8 = launch()\n  loop { yield }\n}\npool shots: Shot[2]\npool jets: Jet[2]\n",
    );
}

/// The `Jet` the default spawns gives `j`, and `Jet.j`'s default, which
/// spawns a `Shot`, still runs there: a spawn runs every default of its
/// kind before it sets the arguments (rulings ▸ Fifty-fifth round 3;
/// review rv186 F6).
#[test]
fn another_kinds_default_the_spawn_gives_is_followed() {
    let src = "proc more() -> u8 {\n  spawn Shot() in shots\n  return 3\n}\nproc launch() -> u8 {\n  spawn Jet(j: 1) in jets\n  return 1\n}\nactor Jet 8x8 {\n  j: u8 = more()\n  loop { yield }\n}\nactor Shot 8x8 {\n  hp: u8 = 0\n  k: u8 = launch()\n  loop { yield }\n}\npool shots: Shot[2]\npool jets: Jet[2]\n";
    let got: Vec<String> = diags(src)
        .iter()
        .map(|d| format!("{}:{} {}", d.primary.line, d.primary.col, d.code.name()))
        .collect();
    // Jet.j's more() spawns a Shot, whose Shot.k's launch() spawns a Jet;
    // Shot.k's launch() spawns a Jet, whose Jet.j's more() spawns a Shot.
    assert_eq!(
        got,
        [
            "16:11 D-DEFAULT-SPAWNS-OWN-KIND",
            "21:11 D-DEFAULT-SPAWNS-OWN-KIND"
        ]
    );
}

/// Two kinds whose defaults spawn each other, every spawn giving the field
/// whose default spawns: each default still runs, so `Shot.k` spawns a
/// `Jet`, whose `Jet.j` spawns a `Shot` before the first is made. Before,
/// a spawn followed only the defaults it left out, and the program checked
/// clean (review rv186 F6).
#[test]
fn defaults_that_spawn_each_other_through_given_fields_are_refused() {
    let src = "proc more() -> u8 {\n  spawn Shot(k: 1) in shots\n  return 3\n}\nproc launch() -> u8 {\n  spawn Jet(j: 1) in jets\n  return 1\n}\nactor Jet 8x8 {\n  j: u8 = more()\n  loop { yield }\n}\nactor Shot 8x8 {\n  hp: u8 = 0\n  k: u8 = launch()\n  loop { yield }\n}\npool shots: Shot[2]\npool jets: Jet[2]\n";
    assert_eq!(
        all(src),
        [
            "16:11 D-DEFAULT-SPAWNS-OWN-KIND: the default of Jet.j runs more(), which spawns another Jet at :12 in proc launch before this one is made | give Jet.j a default that spawns nothing, and spawn the other Jet from Jet's script, which runs once this one is made",
            "21:11 D-DEFAULT-SPAWNS-OWN-KIND: the default of Shot.k runs launch(), which spawns another Shot at :8 in proc more before this one is made | give Shot.k a default that spawns nothing, and spawn the other Shot from Shot's script, which runs once this one is made",
        ]
    );
}

#[test]
fn a_scene_fields_default_that_spawns_is_clean() {
    clean(
        "proc more() -> u8 {\n  spawn Shot() in shots\n  return 3\n}\nactor Shot 8x8 {\n  hp: u8 = 0\n  loop { yield }\n}\npool shots: Shot[2]\nscene P {\n  n: u8 = more()\n  loop { yield }\n}\n",
    );
}

/// A proc that spawns the kind, called from its script and not from its
/// defaults.
#[test]
fn a_spawning_proc_the_defaults_do_not_call_is_clean() {
    clean(&format!(
        "{MORE}proc three() -> u8 {{\n  return 3\n}}\nactor Shot 8x8 {{\n  hp: u8 = 0\n  k: u8 = three()\n  if hp == 1 {{\n    hp = more()\n  }}\n  loop {{ yield }}\n}}\npool shots: Shot[2]\n"
    ));
}

/// A record whose default spawns, constructed in the kind's script, not
/// in a default.
#[test]
fn a_record_default_constructed_in_the_script_is_clean() {
    clean(&format!(
        "{MORE}record Q {{ b: u8 = more() }}\nactor Shot 8x8 {{\n  hp: u8 = 0\n  if hp == 1 {{\n    let q = Q()\n    hp = q.b\n  }}\n  loop {{ yield }}\n}}\npool shots: Shot[2]\n"
    ));
}

// ---- Implied defaults (review rv169 F1) -----------------------------------------

/// A field written with no default starts at its type's defaults, as if
/// written `Q()` (04 ▸ Power-on: "a record's fields at their defaults,
/// recursively"; 03 ▸ Records), so the spawn that makes the actor runs
/// them while it is half made. The report stands at the field, naming
/// the construction it stands for.
fn implied(line: u32, field: &str, call: &str, at: u32, proc: &str) -> String {
    format!(
        "{line}:3 D-DEFAULT-SPAWNS-OWN-KIND: the default of Shot.{field} runs {call}, which spawns another Shot at :{at} in {proc} before this one is made | give Shot.{field} a default that spawns nothing, and spawn the other Shot from Shot's script, which runs once this one is made"
    )
}

/// `record Q` (line 11), its `b` defaulting to `more()`.
const Q: &str = "record Q { b: u8 = more() }\n";

#[test]
fn a_record_field_with_no_default_is_followed() {
    let src = format!(
        "{MORE}{Q}actor Shot 8x8 {{\n  hp: u8 = 0\n  k: Q\n  loop {{ yield }}\n}}\npool shots: Shot[1] recycle\n"
    );
    assert_eq!(all(&src), [implied(14, "k", "Q()", 8, "proc more")]);
}

/// A kind none of whose fields is written with a default.
#[test]
fn a_kind_with_no_written_default_is_followed() {
    let src = format!(
        "{MORE}{Q}actor Shot 8x8 {{\n  hp: u8\n  k: Q\n  loop {{ yield }}\n}}\npool shots: Shot[2]\n"
    );
    assert_eq!(all(&src), [implied(14, "k", "Q()", 8, "proc more")]);
}

#[test]
fn an_array_of_records_with_no_default_is_followed() {
    let src = format!(
        "{MORE}{Q}actor Shot 8x8 {{\n  hp: u8 = 0\n  k: Q[2]\n  loop {{ yield }}\n}}\npool shots: Shot[2]\n"
    );
    assert_eq!(all(&src), [implied(14, "k", "Q()", 8, "proc more")]);
}

/// `O.q` has no default either, so `O`'s start reaches `Q.b`.
#[test]
fn a_record_nested_in_a_record_is_followed() {
    let src = format!(
        "{MORE}{Q}record O {{ q: Q }}\nactor Shot 8x8 {{\n  hp: u8 = 0\n  k: O\n  loop {{ yield }}\n}}\npool shots: Shot[2]\n"
    );
    assert_eq!(all(&src), [implied(15, "k", "O()", 8, "proc more")]);
}

/// A union starts at its first variant, with its payload's defaults.
#[test]
fn a_unions_first_payload_is_followed() {
    let src = format!(
        "{MORE}union U {{ A(b: u8 = more()), B }}\nactor Shot 8x8 {{\n  hp: u8 = 0\n  k: U\n  loop {{ yield }}\n}}\npool shots: Shot[2]\n"
    );
    assert_eq!(all(&src), [implied(14, "k", "U.A()", 8, "proc more")]);
}

/// `Shot.k` spawns a `Jet`, leaving out `Jet.q`, which has no default:
/// `Q.b` runs there and spawns a `Shot`. Each kind's defaults reach a
/// spawn of its own kind.
#[test]
fn another_kinds_left_out_field_with_no_default_is_followed() {
    let src = format!(
        "{MORE}{Q}proc launch() -> u8 {{\n  spawn Jet() in jets\n  return 1\n}}\nactor Jet 8x8 {{\n  q: Q\n  loop {{ yield }}\n}}\n{}pool shots: Shot[2]\npool jets: Jet[2]\n",
        SHOT.replace("more()", "launch()")
    );
    let got: Vec<String> = diags(&src)
        .iter()
        .map(|d| format!("{}:{} {}", d.primary.line, d.primary.col, d.message))
        .collect();
    assert_eq!(
        got,
        [
            "17:3 the default of Jet.q runs Q(), which spawns another Jet at :13 in proc launch before this one is made",
            "22:11 the default of Shot.k runs launch(), which spawns another Shot at :8 in proc more before this one is made",
        ]
    );
}

#[test]
fn a_record_field_whose_defaults_spawn_nothing_is_clean() {
    clean(
        "proc three() -> u8 {\n  return 3\n}\nrecord Q { b: u8 = three() }\nactor Shot 8x8 {\n  hp: u8 = 0\n  k: Q\n  r: Q[2]\n  loop { yield }\n}\npool shots: Shot[2]\n",
    );
}

/// The field's own default gives `b`, so `Q.b`'s never runs there.
#[test]
fn a_written_default_that_gives_the_field_is_clean() {
    clean(&format!(
        "{MORE}{Q}actor Shot 8x8 {{\n  hp: u8 = 0\n  k: Q = Q(b: 1)\n  loop {{ yield }}\n}}\npool shots: Shot[2]\n"
    ));
}
