//! A task copies its by-value arguments at the call; only a `fn` or a
//! `proc` borrows (rulings ▸ Thirty-third round 3, open question 66). So
//! ruling 38's refusal of a by-value argument the callee writes, and the
//! refusal of a by-value argument beside a written actor, apply to procs
//! and fns only; and a task parameter taking a record or array over 16
//! bytes by value is W-TASK-COPIES-ARG, naming the bytes.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    parse
}

fn diags(src: &str) -> Vec<ldh_diag::Diagnostic> {
    ldh_check::check(&[parse_ok(src)]).diagnostics.clone()
}

fn names(src: &str) -> Vec<String> {
    diags(src)
        .iter()
        .map(|d| {
            format!(
                "{} :{}:{} {}",
                d.code.name(),
                d.primary.line,
                d.primary.col,
                d.message
            )
        })
        .collect()
}

#[track_caller]
fn clean(src: &str) {
    let got = names(src);
    assert!(got.is_empty(), "want nothing, got {got:#?}\n{src}");
}

#[track_caller]
fn exactly(src: &str, want: &str) {
    let got = names(src);
    assert!(
        got.len() == 1 && got[0] == want,
        "want exactly [{want}], got {got:#?}\n{src}"
    );
}

#[track_caller]
fn has_code(src: &str, code: &str) {
    let got = names(src);
    assert!(
        got.iter().any(|d| d.starts_with(code)),
        "want {code}, got {got:#?}\n{src}"
    );
}

const STATS: &str = "record Stats { hp: u8, mp: u8 }\nvar stats: Stats = Stats(hp: 3, mp: 1)\n";

// ---- a task's by-value argument is a copy ----------------------------------

#[test]
fn a_task_may_be_passed_a_global_it_writes() {
    clean(&format!(
        "{STATS}task t(h: Stats) {{\n  wait 1\n  stats.hp = h.hp\n}}\nscene Main {{\n  await t(stats)\n}}\n"
    ));
}

#[test]
fn a_task_may_be_passed_a_field_of_the_actor_it_writes() {
    clean(
        "record Body { vy: fx = 0 }\ntask hop(h: Hero, b: Body) {\n  h.pos.y = 1\n  wait 1\n}\nactor Hero 8x8 {\n  body: Body = Body()\n  on press a {\n    await hop(self, self.body)\n  }\n}\n",
    );
}

/// The borrow stands for a proc: the same call to a proc is refused.
#[test]
fn a_proc_passed_a_global_it_writes_is_still_refused() {
    has_code(
        &format!(
            "{STATS}proc p(h: Stats) {{\n  stats.hp = h.hp\n}}\nscene Main {{\n  p(stats)\n  wait 1\n}}\n"
        ),
        "D-EXCLUSIVITY",
    );
}

// ---- W-TASK-COPIES-ARG ---------------------------------------------------------

const PATH: &str =
    "record Path { a: u16, b: u16, c: u16, d: u16, e: u16, f: u16, g: u16, h: u16, i: u16 }\n";

#[test]
fn a_task_taking_a_record_over_16_bytes_warns_at_the_parameter() {
    exactly(
        &format!("{PATH}task spiral(path: Path) {{\n  wait 1\n}}\n"),
        "W-TASK-COPIES-ARG :2:13 task spiral copies path: Path, 18 bytes, at each call",
    );
}

#[test]
fn a_task_taking_an_array_over_16_bytes_warns() {
    exactly(
        "task show(row: u8[17]) {\n  wait 1\n}\n",
        "W-TASK-COPIES-ARG :1:11 task show copies row: u8[17], 17 bytes, at each call",
    );
}

#[test]
fn a_record_of_positions_counts_three_bytes_a_coordinate() {
    exactly(
        "record Trio { a: v2, b: v2, c: v2 }\ntask fly(t: Trio) {\n  wait 1\n}\n",
        "W-TASK-COPIES-ARG :2:10 task fly copies t: Trio, 18 bytes, at each call",
    );
}

#[test]
fn a_union_counts_its_tag_and_largest_payload() {
    exactly(
        "union Shot { Spread(a: v2, b: v2, c: v2), Single }\ntask fire(s: Shot) {\n  wait 1\n}\n",
        "W-TASK-COPIES-ARG :2:11 task fire copies s: Shot, 19 bytes, at each call",
    );
}

#[test]
fn sixteen_bytes_do_not_warn() {
    clean("task show(row: u8[16]) {\n  wait 1\n}\n");
}

#[test]
fn a_proc_taking_a_large_record_does_not_warn() {
    clean(&format!("{PATH}proc trace(path: Path) {{ }}\n"));
}

#[test]
fn an_actor_parameter_does_not_warn() {
    clean("actor Boss 8x8 {\n  hp: u8 = 1\n}\ntask chase(b: Boss) {\n  wait 1\n}\n");
}

/// A record that holds itself has no size: no warning, and no endless walk.
#[test]
fn a_record_that_holds_itself_does_not_warn() {
    let got =
        names("record Chain { pad: u8[20], next: Chain }\ntask walk(c: Chain) {\n  wait 1\n}\n");
    assert!(
        !got.iter().any(|d| d.starts_with("W-TASK-COPIES-ARG")),
        "{got:#?}"
    );
}

#[test]
fn the_warning_has_the_catalogs_remedy() {
    let d = diags(&format!("{PATH}task spiral(path: Path) {{\n  wait 1\n}}\n"));
    assert_eq!(
        d[0].remedy.as_deref(),
        Some("pass an actor that holds it, or call a proc from a loop")
    );
    assert_eq!(d[0].severity, ldh_diag::Severity::Warning);
}
