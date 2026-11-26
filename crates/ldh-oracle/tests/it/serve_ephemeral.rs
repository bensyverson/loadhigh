//! `Serve::start` asks gbcli to keep its sessions in memory (`serve
//! --ephemeral`), and starts a gbcli from before the flag without it, against
//! fake gbcli binaries (shell scripts that answer as a given gbcli would).

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use gbcli_protocol::{PROTOCOL_VERSION, Response, ResultBody, VersionMade};
use ldh_oracle::gbcli::{HarnessError, Serve};

/// A scratch folder for one test's fake gbcli and its launch log.
fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("serve-ephemeral")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn version_line() -> String {
    let made = VersionMade {
        gbcli: "0.1.0".into(),
        protocol: PROTOCOL_VERSION,
        sameboy: "x".into(),
        patch_set: "y".into(),
    };
    let body = ResultBody {
        version: Some(made),
        ..ResultBody::default()
    };
    serde_json::to_string(&Response::ok("1", None, body)).unwrap()
}

/// A fake gbcli that logs each launch's arguments to `launches`, then runs
/// `body`: `rejects_flag` makes it refuse `--ephemeral` as a gbcli from
/// before the flag does (its usage error, exit 2).
fn fake_gbcli(dir: &Path, rejects_flag: bool, body: &str) -> PathBuf {
    let path = dir.join("gbcli");
    let reject = if rejects_flag {
        "case \"$*\" in *--ephemeral*) \
         printf '%s\\n' 'gbcli: bad_request: `gbcli serve` has no flag --ephemeral' >&2; \
         exit 2;; esac"
    } else {
        ""
    };
    let script = format!(
        "#!/bin/sh\necho \"$*\" >> '{log}'\n{reject}\n{body}\n",
        log = dir.join("launches").display()
    );
    fs::write(&path, script).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn answers_version() -> String {
    format!(
        "read line\nprintf '%s\\n' '{}'\ncat >/dev/null",
        version_line()
    )
}

fn launches(dir: &Path) -> Vec<String> {
    fs::read_to_string(dir.join("launches"))
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect()
}

#[test]
fn serve_asks_for_sessions_kept_in_memory() {
    let dir = scratch("asks");
    let bin = fake_gbcli(&dir, false, &answers_version());
    let rom = dir.join("a.gb");
    for session in [None, Some(("s", rom.as_path()))] {
        let _serve = Serve::start(&bin, &dir, session).expect("a gbcli that takes the flag");
    }
    let started = launches(&dir);
    assert_eq!(started.len(), 2, "{started:?}");
    for line in &started {
        assert!(line.starts_with("serve --dir"), "{line}");
        assert!(line.contains("--ephemeral"), "{line}");
    }
    assert!(started[1].contains("--session s --rom"), "{}", started[1]);
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_gbcli_from_before_the_flag_is_started_without_it() {
    let dir = scratch("old");
    let bin = fake_gbcli(&dir, true, &answers_version());
    let _serve = Serve::start(&bin, &dir, None).expect("the same gbcli, asked again");
    let started = launches(&dir);
    assert_eq!(started.len(), 2, "{started:?}");
    assert!(started[0].contains("--ephemeral"), "{}", started[0]);
    assert!(!started[1].contains("--ephemeral"), "{}", started[1]);
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_another_failure_is_not_retried_and_is_reported_as_it_was() {
    let dir = scratch("other");
    let bin = fake_gbcli(&dir, false, "echo 'out of memory' >&2\nexit 3");
    let e = Serve::start(&bin, &dir, None).err().expect("refused");
    assert!(matches!(e, HarnessError::Pipe(_)), "{e:?}");
    assert!(e.to_string().contains("out of memory"), "{e}");
    assert_eq!(launches(&dir).len(), 1, "no second launch");
}
