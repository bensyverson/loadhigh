//! Review rv83a's probes of the oracle: comparison, the layout plan's
//! decoding, and `Serve`'s protocol check and liveness against fake gbcli
//! binaries (shell scripts that answer as a given gbcli would). A probe
//! that confirms a bug is ignored with its finding number and asserts the
//! behavior the oracle should have.

use std::fs;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

use gbcli_protocol::{
    ErrorBody, ErrorCode, Op, PROTOCOL_VERSION, Response, ResultBody, VersionMade, WallGuardSeconds,
};
use ldh_ir::{ActorRecord, Button, Input, KeyChange, Layout, TraceRecord};
use ldh_oracle::gbcli::{HarnessError, Plan, Serve, Symbols, key_events};
use ldh_oracle::{FieldValue, compare, flatten};

const SYM: &str = "00:0150 Main\n00:c000 wTicks\n";

const BASE: &str = r#"{"actors": [], "at": {}, "budget": null, "camera": {"x": 0, "y": 0}, "measured": null, "pools": {}, "rng": {}, "scene": "A", "scene_fields": {}, "tick": 1, "vars": {}}"#;

fn plan(layout: &str) -> Plan {
    Plan::new(&Layout::from_json(layout).unwrap(), &Symbols::parse(SYM)).unwrap()
}

fn record(tick: u32) -> TraceRecord {
    let mut r = TraceRecord::from_json_line(BASE).unwrap();
    r.tick = tick;
    r
}

fn ball(slot: u8) -> ActorRecord {
    ActorRecord {
        fields: [("x".to_owned(), 7)].into(),
        generation: 0,
        kind: "Ball".into(),
        slot,
    }
}

/// F1. A `$live` owner whose fields the layout does not map (an actor
/// tested only for liveness, say to count a pool) is live on the ROM by
/// its kind byte, yet the decoded record has no actor for it, so
/// comparison sees it dead and reports a `.live` divergence the ROM does
/// not have. S2's retired oracle.py takes liveness from the kind byte and
/// agrees.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv83a_a_live_only_owner_is_live_on_the_rom_when_its_kind_byte_says_so() {
    let p = plan(
        r#"{
      "$live": {"actors.Ball[0]": "$D040"},
      "$pools": {"balls": ["actors.Ball[0]"]},
      "ticks": {"address": "wTicks", "type": "u16"}
    }"#,
    );
    // ticks = 1, Ball's kind byte 5: live.
    let rom = p.decode(&[1, 0, 5]).unwrap();
    assert_eq!(rom.pools["balls"], 1, "the pool counts the Ball live");
    let mut ours = record(1);
    ours.actors.push(ball(0));
    ours.pools.insert("balls".into(), 1);
    let v = compare(&[ours], &[rom], &p.scope(), "rom");
    assert!(v.agrees(), "{v}");
}

/// F2. A layout that maps `pools.N` to an address and also counts pool N
/// in `$pools`: the byte read at the address is decoded, then silently
/// replaced by the `$live` count, so the ROM's own counter is never
/// compared (and not listed as not compared). S2's retired oracle.py compares
/// both. Here the ROM's counter reads 7 while one Ball is live and the
/// interpreter says 1: the oracle agrees.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv83a_a_pool_counter_mapped_to_memory_is_compared_or_refused() {
    let layout = Layout::from_json(
        r#"{
      "$live": {"actors.Ball[0]": "$D040"},
      "$pools": {"balls": ["actors.Ball[0]"]},
      "ticks": {"address": "wTicks", "type": "u16"},
      "pools.balls": {"address": "$D060", "type": "u8"},
      "actors.Ball[0].x": {"address": "$D041", "type": "u8"}
    }"#,
    )
    .unwrap();
    let Ok(p) = Plan::new(&layout, &Symbols::parse(SYM)) else {
        return; // refusing the double mapping is a correct answer
    };
    // ticks 1; pools.balls byte 7; Ball.x 7; Ball's kind byte 5.
    let rom = p.decode(&[1, 0, 7, 7, 5]).unwrap();
    let mut ours = record(1);
    ours.actors.push(ball(0));
    ours.pools.insert("balls".into(), 1);
    let v = compare(&[ours], &[rom], &p.scope(), "rom");
    assert!(
        !v.agrees(),
        "the ROM's counter reads 7 and the interpreter's 1, yet:\n{v}"
    );
}

/// F2, the count: a pool both read and counted keeps the byte it read,
/// and its count of live actors is compared too, as `pools.<n>.$live`.
/// Here the counter reads 1 and agrees, but the ROM's Ball is dead, so
/// the count (0) differs from the interpreter's 1.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv83a_a_pool_both_read_and_counted_compares_its_count_as_dollar_live() {
    let p = plan(
        r#"{
      "$live": {"actors.Ball[0]": "$D040"},
      "$pools": {"balls": ["actors.Ball[0]"]},
      "ticks": {"address": "wTicks", "type": "u16"},
      "pools.balls": {"address": "$D060", "type": "u8"}
    }"#,
    );
    assert_eq!(
        p.scope().counted,
        [("balls".to_owned(), vec!["actors.Ball[0]".to_owned()])].into()
    );
    // ticks 1; pools.balls byte 1; Ball's kind byte 0: dead.
    let rom = p.decode(&[1, 0, 1, 0]).unwrap();
    assert_eq!(rom.pools["balls"], 1, "the byte read, not the count");
    let mut ours = record(1);
    ours.actors.push(ball(0));
    ours.pools.insert("balls".into(), 1);
    let v = compare(&[ours], &[rom], &p.scope(), "rom");
    let found: Vec<(&str, Option<i64>, Option<i64>)> = v
        .paths
        .iter()
        .map(|d| {
            let int = |x: &Option<FieldValue>| match x {
                Some(FieldValue::Int(i)) => Some(*i),
                _ => None,
            };
            (
                d.first.path.as_str(),
                int(&d.first.interpreter),
                int(&d.first.other),
            )
        })
        .collect();
    assert_eq!(
        found,
        [
            ("actors.Ball[0].live", Some(1), Some(0)),
            ("pools.balls.$live", Some(1), Some(0)),
        ],
        "{v}"
    );
    assert_eq!(v.fields, 3, "ticks, pools.balls and its count");
}

/// F1's ground: a `$live` entry must name an actor, since the decoded
/// record holds a live one as an actor.
#[test]
fn rv83a_a_live_entry_that_is_not_an_actor_is_refused() {
    let layout = Layout::from_json(
        r#"{
      "$live": {"vars.x": "$D040"},
      "ticks": {"address": "wTicks", "type": "u16"}
    }"#,
    )
    .unwrap();
    let e = Plan::new(&layout, &Symbols::parse(SYM)).unwrap_err();
    assert_eq!(e.exit_code(), 4, "{e}");
    assert!(
        e.to_string().contains("`vars.x`, which is not an actor"),
        "{e}"
    );
}

/// Sound: slot 10's liveness and fields are not slot 1's.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv83a_slot_ten_is_not_slot_one() {
    let p = plan(
        r#"{
      "$live": {"actors.Ball[1]": "$D040", "actors.Ball[10]": "$D050"},
      "ticks": {"address": "wTicks", "type": "u16"},
      "actors.Ball[1].x": {"address": "$D041", "type": "u8"},
      "actors.Ball[10].x": {"address": "$D051", "type": "u8"}
    }"#,
    );
    // Reads: ticks(2), Ball[1].x, Ball[10].x, live[1], live[10]. On the
    // ROM only Ball[10] is live.
    let rom = p.decode(&[1, 0, 7, 7, 0, 5]).unwrap();
    let mut ours = record(1);
    ours.actors.push(ball(1)); // the interpreter has Ball[1], not Ball[10]
    let v = compare(&[ours], &[rom], &p.scope(), "rom");
    let paths: Vec<&str> = v.paths.iter().map(|d| d.first.path.as_str()).collect();
    assert_eq!(
        paths,
        ["actors.Ball[10].live", "actors.Ball[1].live"],
        "{v}"
    );
}

/// Sound: a u32 counter's halves at 65,536 and a signed i16 at -2.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv83a_u32_halves_and_signed_i16_decode() {
    let p = plan(
        r#"{
      "ticks": {"address": "wTicks", "type": "u32"},
      "vars.v": {"address": "$D000", "type": "i16"}
    }"#,
    );
    let r = p.boundary(65_535, vec![], &[]).unwrap();
    assert_eq!(
        r.until.as_deref(),
        Some("u16[$C000] == 0 && u16[$C002] == 1")
    );
    let rom = p.decode(&[0, 0, 1, 0, 0xFE, 0xFF]).unwrap();
    assert_eq!((rom.tick, rom.vars["v"]), (65_536, -2));
    assert_eq!(flatten(&rom).len(), 5, "ticks, scene, camera.x|y, vars.v");
}

/// F3. A key script whose changes are not in tick order: the interpreter
/// holds, at each tick, the last change in the list at or before it
/// (ldh-interp session.rs `drive`); the harness walks the list in order
/// and stops at the first later change, so the two sides are given
/// different keys and diverge on input, not on the compiler.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv83a_an_unsorted_key_script_drives_the_rom_as_it_drives_the_interpreter() {
    let input = Input {
        ticks: 12,
        keys: vec![
            KeyChange {
                tick: 10,
                held: vec![Button::A],
            },
            KeyChange {
                tick: 5,
                held: vec![Button::B],
            },
        ],
        pokes: vec![],
    };
    // The interpreter's held set at each tick (session.rs `drive`).
    let interp: Vec<Vec<Button>> = (0..input.ticks)
        .map(|t| {
            input
                .keys
                .iter()
                .rev()
                .find(|k| k.tick <= t)
                .map(|k| k.held.clone())
                .unwrap_or_default()
        })
        .collect();
    let events = key_events(&input);
    // Tick 5's events: the interpreter presses B there.
    assert_eq!(interp[5], [Button::B]);
    assert!(
        !events[5].is_empty(),
        "the ROM gets no key change at tick 5: {events:?}"
    );
}

/// A fake gbcli: a shell script that answers its first request with
/// `first` (one JSON line) and then runs `then`.
fn fake_gbcli(name: &str, first: &str, then: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("rv83a");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    let body = format!("#!/bin/sh\nread line\nprintf '%s\\n' '{first}'\n{then}\n");
    fs::write(&path, body).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn version_answer(protocol: u32) -> String {
    let made = VersionMade {
        gbcli: "0.1.0".into(),
        protocol,
        sameboy: "x".into(),
        patch_set: "y".into(),
    };
    let body = ResultBody {
        version: Some(made),
        ..ResultBody::default()
    };
    serde_json::to_string(&Response::ok("1", None, body)).unwrap()
}

/// Sound: a fake gbcli of another protocol is refused with exit 5 by
/// `Serve::start` itself, not only by `check_protocol`.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv83a_serve_refuses_a_gbcli_of_another_protocol_with_exit_5() {
    let bin = fake_gbcli(
        "proto7",
        &version_answer(PROTOCOL_VERSION - 1),
        "cat >/dev/null",
    );
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let e = Serve::start(&bin, &dir, None).err().expect("refused");
    assert!(matches!(e, HarnessError::ProtocolMismatch { .. }), "{e:?}");
    assert_eq!(e.exit_code(), 5);
}

/// F4. A gbcli from before the `version` op (gbcli 8bd68e2, 2026-11-07,
/// protocol 1) answers `version` as its server answers any line that does
/// not parse (crates/server/src/serve.rs `answer_line`): `bad_request`,
/// exit 2, the request's id recovered. `Serve::start` passes that through
/// as gbcli's own error, exit 2 with the remedy "see `gbcli help schema`",
/// where a protocol mismatch must be refused with exit 5 naming the gbcli
/// to install.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv83a_a_gbcli_without_the_version_op_is_a_protocol_mismatch() {
    let body = ErrorBody::new(
        ErrorCode::BadRequest,
        "not a request: unknown variant `version`, expected one of `run`, `show`",
        "see `gbcli help schema` for the request shape",
    );
    let answer = serde_json::to_string(&Response::failed("1", None, body)).unwrap();
    let bin = fake_gbcli("proto1", &answer, "cat >/dev/null");
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let e = Serve::start(&bin, &dir, None).err().expect("refused");
    assert_eq!(e.exit_code(), 5, "{e:?}\nremedy: {}", e.remedy());
    assert!(
        e.remedy().contains("install the gbcli whose protocol is"),
        "{}",
        e.remedy()
    );
    let text = e.to_string();
    assert!(
        text.contains("bad_request: not a request: unknown variant `version`"),
        "gbcli's own message is kept: {text}"
    );
}

/// F5. A gbcli that stops answering (here: answers `version`, then reads
/// the next request and sleeps) blocks `Serve::call` with no bound on the
/// ldh side: `read_line` waits forever. gbcli's own wall guard bounds a
/// healthy gbcli's runs; nothing bounds a wedged one. The call's wait is
/// its wall guard plus a margin, so the guard is set to 1 s here to keep
/// the wait under the probe's 5 s; the call fails, gbcli stopped.
#[test]
#[ignore = "pre-release: measures time, waiting up to 5 s for a bounded call to give up"]
fn prerelease_timing_rv83a_a_gbcli_that_never_answers_does_not_hang_the_oracle() {
    let bin = fake_gbcli(
        "mute",
        &version_answer(PROTOCOL_VERSION),
        "read line\nsleep 20",
    );
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
        let mut s = Serve::start(&bin, &dir, None).expect("version answered");
        s.set_wall_guard(Some(WallGuardSeconds::new(1).unwrap()));
        let r = s.call(Op::Version).map(|_| ());
        let _ = tx.send(r);
    });
    let got = rx.recv_timeout(Duration::from_secs(5));
    assert!(
        got.is_ok(),
        "no answer within 5 s: the call is still blocked"
    );
    let e = got
        .unwrap()
        .expect_err("a gbcli that never answers fails the call");
    assert!(matches!(e, HarnessError::Pipe(_)), "{e:?}");
    assert!(e.to_string().contains("within 3 s"), "{e}");
}

/// F5, the drop: a gbcli that does not exit when its stdin closes (here:
/// answers `version`, then sleeps without reading) blocks `Serve`'s Drop,
/// which waits on the child with no bound.
#[test]
#[ignore = "pre-release: measures time, waiting up to 5 s for a bounded drop"]
fn prerelease_timing_rv83a_dropping_serve_does_not_wait_forever_on_its_child() {
    let bin = fake_gbcli("deaf", &version_answer(PROTOCOL_VERSION), "sleep 20");
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
        let s = Serve::start(&bin, &dir, None).expect("version answered");
        drop(s);
        let _ = tx.send(());
    });
    assert!(
        rx.recv_timeout(Duration::from_secs(5)).is_ok(),
        "the drop is still waiting after 5 s"
    );
}

/// The drop waits for gbcli's exit, not for a poll's tick: a gbcli that
/// exits as soon as its stdin closes is reaped within a few milliseconds
/// (a fixed 10 ms poll made every `Serve` drop cost 10 ms; the suite drops
/// about 4,000).
#[test]
#[ignore = "pre-release: measures time, a drop's latency"]
fn prerelease_timing_dropping_serve_returns_as_soon_as_gbcli_exits() {
    let bin = fake_gbcli(
        "prompt",
        &version_answer(PROTOCOL_VERSION),
        "exec cat >/dev/null",
    );
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let mut drops: Vec<Duration> = (0..15)
        .map(|_| {
            let s = Serve::start(&bin, &dir, None).expect("version answered");
            let t = std::time::Instant::now();
            drop(s);
            t.elapsed()
        })
        .collect();
    drops.sort();
    let median = drops[drops.len() / 2];
    assert!(median < Duration::from_millis(4), "median drop {median:?}");
}
