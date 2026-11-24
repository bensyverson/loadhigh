//! One `gbcli serve` process: a request per line on its stdin, a response
//! per line on its stdout, in the protocol crate's own types. Starting one
//! checks its protocol through the `version` op before anything relies on
//! it (07 ▸ How `ldh` talks to gbcli). Every wait on it is bounded: an
//! answer by the request's wall guard plus [`ANSWER_MARGIN`] (a `build`'s by
//! [`build_deadline`] of its sources, since the guard does not apply to
//! it), its exit by
//! [`EXIT_GRACE`], after which the child is killed.

use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gbcli_protocol::{
    BuildArgs, BuildMade, Op, Request, Response, ResultBody, SongArgs, SongAsm, VersionMade,
    WallGuardSeconds,
};

use crate::{FoundProtocol, HarnessError, check_protocol};

/// gbcli's own wall guard when a request names none (gbcli
/// crates/server/src/watchdog.rs `WALL_GUARD`): gbcli answers every
/// request within it, with `wall_guard` if it ran out.
const GBCLI_WALL_GUARD: Duration = Duration::from_secs(60);
/// How long past its wall guard an answer may take: the guard's trip, the
/// emulator's poll of it and the answer's line. A healthy gbcli needs
/// milliseconds of it; past it gbcli is wedged.
const ANSWER_MARGIN: Duration = Duration::from_secs(2);
/// How long one build tool may run in gbcli: its per-tool timeout (gbcli
/// crates/build/src/project.rs `TOOL_TIMEOUT`, 120 s), then up to twice
/// its stderr grace (crates/build/src/project/tool.rs `GRACE`, 0.5 s).
/// gbcli's wall guard does not apply to a `build` (review rv84b F1).
const TOOL_RUN: Duration = Duration::from_secs(121);
/// The tool runs a build makes past its sources: rgblink and rgbfix, and
/// both again when the first link spills past bank 1 (project.rs ▸
/// `build`'s second `link`).
const LINK_RUNS: u32 = 4;
/// Where gbcli finds songs, each assembled as a source of its own (gbcli
/// crates/build/src/music.rs `MUSIC_DIR`), and their extensions.
const MUSIC_DIR: &str = "assets/music";
const SONG_EXTENSIONS: [&str; 2] = ["song", "uge"];

/// How long a `build` of `sources` sources may take: gbcli runs rgbasm on
/// every source, timed-out ones included, then the link runs, each at most
/// [`TOOL_RUN`], plus [`ANSWER_MARGIN`] (review rv85 F6: this was three
/// tool runs whatever the sources).
pub fn build_deadline(sources: usize) -> Duration {
    let runs = u32::try_from(sources)
        .unwrap_or(u32::MAX)
        .saturating_add(LINK_RUNS);
    TOOL_RUN.saturating_mul(runs).saturating_add(ANSWER_MARGIN)
}

/// How many sources gbcli's `build` would assemble for `args`, sent to a
/// `gbcli serve` started with `--dir serve_dir`, read as gbcli reads its
/// layout (crates/build/src/project/layout.rs): every `.asm` under each
/// source directory (default `src`, relative to `dir`, itself default `.`
/// and relative to `serve_dir`, where `serve` anchors its working
/// directory: gbcli crates/cli/src/lib.rs ▸ `Env::anchored`, server/src/
/// handle/host.rs ▸ `resolve`; review rv102 F3), recursively, a directory
/// reached twice walked once but each file path counted, as gbcli dedups
/// paths, not the files they reach (rv102 F4); every song directly under
/// `assets/music`; and one for the images source gbcli generates when the
/// project has images, always counted, since only a longer wait comes of
/// counting it when there is none. A directory that cannot be read counts
/// nothing: gbcli refuses the layout before any tool runs.
pub fn build_sources(serve_dir: &Path, args: &BuildArgs) -> usize {
    let project = serve_dir.join(args.dir.as_deref().unwrap_or("."));
    let src: Vec<PathBuf> = if args.src.is_empty() {
        vec![PathBuf::from("src")]
    } else {
        args.src.iter().map(PathBuf::from).collect()
    };
    let mut asm = BTreeSet::new();
    let mut seen = HashSet::new();
    for dir in &src {
        asm_files(&project.join(dir), &mut asm, &mut seen);
    }
    let songs = fs::read_dir(project.join(MUSIC_DIR)).map_or(0, |entries| {
        entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.is_file() && has_extension(p, &SONG_EXTENSIONS))
            .count()
    });
    asm.len() + songs + 1
}

/// Adds every `.asm` path under `dir` to `out`, recursively, as gbcli's
/// layout.rs ▸ `asm_files` does: each directory walked once by its
/// canonical path, each file kept by the path it was reached by.
fn asm_files(dir: &Path, out: &mut BTreeSet<PathBuf>, seen: &mut HashSet<PathBuf>) {
    let Ok(canonical) = fs::canonicalize(dir) else {
        return;
    };
    if !seen.insert(canonical) {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for path in entries.filter_map(Result::ok).map(|e| e.path()) {
        if path.is_dir() {
            asm_files(&path, out, seen);
        } else if has_extension(&path, &["asm"]) {
            out.insert(path);
        }
    }
}

fn has_extension(path: &Path, extensions: &[&str]) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| extensions.contains(&e))
}
/// How long gbcli may take to exit once its stdin closes before it is
/// killed: `serve` ends at EOF, its last request already answered.
const EXIT_GRACE: Duration = Duration::from_secs(3);
/// The first and the longest pause between checks for gbcli's exit.
const EXIT_POLL_FIRST: Duration = Duration::from_micros(100);
const EXIT_POLL_MAX: Duration = Duration::from_millis(10);
/// How long a dead gbcli's stderr is waited on to explain its death; a
/// grandchild may hold the pipe open past the child's exit.
const STDERR_GRACE: Duration = Duration::from_millis(500);

/// `gbcli serve`'s flag for sessions kept in memory, and what a gbcli
/// without it says (its usage error names the flag).
const EPHEMERAL_FLAG: &str = "--ephemeral";
const EPHEMERAL_REFUSAL: &str = "has no flag --ephemeral";

/// A running `gbcli serve`, its protocol checked.
pub struct Serve {
    child: Child,
    stdin: Option<ChildStdin>,
    /// Each line gbcli writes on stdout, read on a thread so a wait for one
    /// can time out.
    answers: Receiver<io::Result<String>>,
    /// What gbcli has written on stderr so far, and a signal at its end.
    stderr: Arc<Mutex<String>>,
    stderr_end: Receiver<()>,
    next_id: u64,
    wall_guard: Option<WallGuardSeconds>,
    /// The `--dir` it was started with, where it resolves a request's
    /// relative paths.
    dir: PathBuf,
}

impl Serve {
    /// Starts `binary serve`, anchored at `dir` (gbcli's `--dir`), with
    /// `session` created from its ROM when given, and refuses it unless it
    /// speaks this crate's protocol. Its sessions are kept in gbcli's
    /// memory (`--ephemeral`): a harness run reads nothing back from the
    /// store, so none of its history is written. A gbcli from before the
    /// flag (it speaks the same protocol) is started without it.
    pub fn start(
        binary: &Path,
        dir: &Path,
        session: Option<(&str, &Path)>,
    ) -> Result<Serve, HarnessError> {
        match Serve::spawn(binary, dir, session, Some(EPHEMERAL_FLAG)) {
            Err(HarnessError::Pipe(why)) if why.contains(EPHEMERAL_REFUSAL) => {
                Serve::spawn(binary, dir, session, None)
            }
            started => started,
        }
    }

    fn spawn(
        binary: &Path,
        dir: &Path,
        session: Option<(&str, &Path)>,
        flag: Option<&str>,
    ) -> Result<Serve, HarnessError> {
        let mut cmd = Command::new(binary);
        cmd.arg("serve").arg("--dir").arg(dir);
        cmd.args(flag);
        if let Some((name, rom)) = session {
            cmd.arg("--session").arg(name).arg("--rom").arg(rom);
        }
        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| HarnessError::Missing {
                binary: binary.display().to_string(),
                why: e.to_string(),
            })?;
        let stdin = child.stdin.take();
        let mut stdout = BufReader::new(child.stdout.take().expect("stdout is piped"));
        let (send, answers) = mpsc::channel();
        std::thread::spawn(move || {
            loop {
                let mut line = String::new();
                match stdout.read_line(&mut line) {
                    Ok(0) => break,
                    Ok(_) => {
                        if send.send(Ok(line)).is_err() {
                            break;
                        }
                    }
                    Err(e) => {
                        let _ = send.send(Err(e));
                        break;
                    }
                }
            }
        });
        // Drained as it comes, so a chatty stderr cannot fill its pipe and
        // stall gbcli; kept to explain a death.
        let mut stderr_pipe = child.stderr.take().expect("stderr is piped");
        let stderr = Arc::new(Mutex::new(String::new()));
        let (end, stderr_end) = mpsc::channel();
        let text = Arc::clone(&stderr);
        std::thread::spawn(move || {
            let mut chunk = [0u8; 4096];
            while let Ok(n @ 1..) = stderr_pipe.read(&mut chunk) {
                if let Ok(mut t) = text.lock() {
                    t.push_str(&String::from_utf8_lossy(&chunk[..n]));
                }
            }
            let _ = end.send(());
        });
        let mut serve = Serve {
            child,
            stdin,
            answers,
            stderr,
            stderr_end,
            next_id: 0,
            wall_guard: None,
            dir: dir.to_owned(),
        };
        let made = serve.version()?;
        check_protocol(made.protocol)?;
        Ok(serve)
    }

    /// Raises gbcli's wall guard for every later request (`wall_guard_s`),
    /// for a request that runs long; None leaves gbcli's default. The wait
    /// for each answer follows it.
    pub fn set_wall_guard(&mut self, guard: Option<WallGuardSeconds>) {
        self.wall_guard = guard;
    }

    /// How long a request's answer is waited for: its wall guard, which
    /// gbcli promises to answer within, plus [`ANSWER_MARGIN`].
    fn answer_deadline(&self) -> Duration {
        self.wall_guard
            .map_or(GBCLI_WALL_GUARD, |g| Duration::from_secs(g.get()))
            + ANSWER_MARGIN
    }

    /// Sends `op` to the default session and gives its result, or gbcli's
    /// error verbatim. A gbcli that does not answer within the request's
    /// wall guard plus [`ANSWER_MARGIN`] is killed, and the call fails.
    pub fn call(&mut self, op: Op) -> Result<ResultBody, HarnessError> {
        let deadline = self.answer_deadline();
        self.call_within(op, deadline)
    }

    /// [`Self::call`] with the answer waited for up to `deadline`.
    fn call_within(&mut self, op: Op, deadline: Duration) -> Result<ResultBody, HarnessError> {
        self.next_id += 1;
        let id = self.next_id.to_string();
        let request = Request {
            id: id.clone(),
            session: None,
            actor: None,
            rev: None,
            allow_rom_change: false,
            wall_guard_s: self.wall_guard,
            op,
        };
        let line = serde_json::to_string(&request)
            .map_err(|e| HarnessError::Pipe(format!("a request did not encode: {e}")))?;
        let stdin = self
            .stdin
            .as_mut()
            .ok_or_else(|| HarnessError::Pipe("stdin is closed".into()))?;
        if let Err(e) = writeln!(stdin, "{line}").and_then(|()| stdin.flush()) {
            return Err(self.dead(&format!("writing request {id}: {e}")));
        }
        let answer = match self.answers.recv_timeout(deadline) {
            Ok(Ok(answer)) => answer,
            Ok(Err(e)) => {
                return Err(self.dead(&format!("reading the answer to request {id}: {e}")));
            }
            Err(RecvTimeoutError::Disconnected) => {
                return Err(self.dead(&format!("no answer to request {id}")));
            }
            Err(RecvTimeoutError::Timeout) => {
                let _ = self.child.kill();
                return Err(self.dead(&format!(
                    "no answer to request {id} within {} s, so gbcli was stopped",
                    deadline.as_secs()
                )));
            }
        };
        let response: Response = serde_json::from_str(&answer).map_err(|e| {
            HarnessError::Pipe(format!("the answer to request {id} is not a response: {e}"))
        })?;
        if response.id != id {
            return Err(HarnessError::Pipe(format!(
                "request {id} was answered as `{}`",
                response.id
            )));
        }
        response.outcome.map_err(|error| HarnessError::Gbcli {
            request: id,
            error: Box::new(error),
        })
    }

    /// gbcli's version and protocol. Any error answer to `version` means
    /// gbcli does not speak this crate's protocol (one from before the op
    /// answers `bad_request`), so it is a protocol mismatch, gbcli's error
    /// kept in it.
    pub fn version(&mut self) -> Result<VersionMade, HarnessError> {
        match self.call(Op::Version) {
            Ok(body) => body
                .version
                .ok_or_else(|| HarnessError::Pipe("`version` answered no version".into())),
            Err(HarnessError::Gbcli { error, .. }) => Err(HarnessError::ProtocolMismatch {
                found: FoundProtocol::NoVersion(error),
                want: gbcli_protocol::PROTOCOL_VERSION,
            }),
            Err(e) => Err(e),
        }
    }

    /// A song file's RGBDS source for hUGEDriver (gbcli's `song` op), its
    /// labels scoped to `args.descriptor`.
    pub fn song(&mut self, args: SongArgs) -> Result<SongAsm, HarnessError> {
        self.call(Op::Song(args))?
            .song_asm
            .ok_or_else(|| HarnessError::Pipe("`song` answered no song_asm".into()))
    }

    /// Builds a ROM (gbcli's `build` op), waiting [`build_deadline`] of the
    /// sources it assembles.
    pub fn build(&mut self, args: BuildArgs) -> Result<BuildMade, HarnessError> {
        let deadline = build_deadline(build_sources(&self.dir, &args));
        self.call_within(Op::Build(args), deadline)?
            .build
            .ok_or_else(|| HarnessError::Pipe("`build` answered no build".into()))
    }

    /// Closes stdin and reaps gbcli, killing it if it has not exited
    /// within [`EXIT_GRACE`]; its exit status, or why there is none.
    fn end(&mut self) -> String {
        self.stdin = None;
        let until = Instant::now() + EXIT_GRACE;
        // A healthy gbcli exits within a millisecond of its stdin closing,
        // so the poll starts fine and backs off: a fixed 10 ms cost every
        // drop that much.
        let mut pause = EXIT_POLL_FIRST;
        loop {
            match self.child.try_wait() {
                Ok(Some(status)) => return status.to_string(),
                Ok(None) if Instant::now() < until => {
                    std::thread::sleep(pause);
                    pause = (pause * 2).min(EXIT_POLL_MAX);
                }
                Ok(None) => {
                    let _ = self.child.kill();
                    return match self.child.wait() {
                        Ok(s) => format!(
                            "{s}, stopped after {} s without exiting",
                            EXIT_GRACE.as_secs()
                        ),
                        Err(e) => e.to_string(),
                    };
                }
                Err(e) => return e.to_string(),
            }
        }
    }

    /// The pipe broke: ends gbcli and names what it said on stderr.
    fn dead(&mut self, what: &str) -> HarnessError {
        let status = self.end();
        let _ = self.stderr_end.recv_timeout(STDERR_GRACE);
        let stderr = self.stderr.lock().map(|t| t.clone()).unwrap_or_default();
        HarnessError::Pipe(format!(
            "{what}; gbcli serve ended ({status}): {}",
            stderr.trim()
        ))
    }
}

impl Drop for Serve {
    fn drop(&mut self) {
        // Closing stdin ends `serve`; reaping it is bounded.
        self.end();
    }
}
