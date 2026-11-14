//! One `gbcli serve` process: a request per line on its stdin, a response
//! per line on its stdout, in the protocol crate's own types. Starting one
//! checks its protocol through the `version` op before anything relies on
//! it (07 ▸ How `ldh` talks to gbcli).

use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::thread::JoinHandle;

use gbcli_protocol::{
    BuildArgs, BuildMade, Op, Request, Response, ResultBody, VersionMade, WallGuardSeconds,
};

use super::{HarnessError, check_protocol};

/// A running `gbcli serve`, its protocol checked.
pub struct Serve {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
    /// What gbcli writes on stderr, collected until it exits.
    stderr: Option<JoinHandle<String>>,
    next_id: u64,
    wall_guard: Option<WallGuardSeconds>,
}

impl Serve {
    /// Starts `binary serve`, its session store found from `dir` (gbcli's
    /// `--dir`), with `session` created from its ROM when given, and
    /// refuses it unless it speaks this crate's protocol.
    pub fn start(
        binary: &Path,
        dir: &Path,
        session: Option<(&str, &Path)>,
    ) -> Result<Serve, HarnessError> {
        let mut cmd = Command::new(binary);
        cmd.arg("serve").arg("--dir").arg(dir);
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
        let stdout = BufReader::new(child.stdout.take().expect("stdout is piped"));
        // Drained as it comes, so a chatty stderr cannot fill its pipe and
        // stall gbcli; kept to explain a death.
        let mut stderr_pipe = child.stderr.take().expect("stderr is piped");
        let stderr = std::thread::spawn(move || {
            let mut text = String::new();
            let _ = stderr_pipe.read_to_string(&mut text);
            text
        });
        let mut serve = Serve {
            child,
            stdin,
            stdout,
            stderr: Some(stderr),
            next_id: 0,
            wall_guard: None,
        };
        let made = serve.version()?;
        check_protocol(made.protocol)?;
        Ok(serve)
    }

    /// Raises gbcli's wall guard for every later request (`wall_guard_s`),
    /// for a request that runs long; None leaves gbcli's default.
    pub fn set_wall_guard(&mut self, guard: Option<WallGuardSeconds>) {
        self.wall_guard = guard;
    }

    /// Sends `op` to the default session and gives its result, or gbcli's
    /// error verbatim.
    pub fn call(&mut self, op: Op) -> Result<ResultBody, HarnessError> {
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
        let mut answer = String::new();
        match self.stdout.read_line(&mut answer) {
            Ok(0) => return Err(self.dead(&format!("no answer to request {id}"))),
            Ok(_) => {}
            Err(e) => return Err(self.dead(&format!("reading the answer to request {id}: {e}"))),
        }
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

    /// gbcli's version and protocol.
    pub fn version(&mut self) -> Result<VersionMade, HarnessError> {
        self.call(Op::Version)?
            .version
            .ok_or_else(|| HarnessError::Pipe("`version` answered no version".into()))
    }

    /// Builds a ROM (gbcli's `build` op).
    pub fn build(&mut self, args: BuildArgs) -> Result<BuildMade, HarnessError> {
        self.call(Op::Build(args))?
            .build
            .ok_or_else(|| HarnessError::Pipe("`build` answered no build".into()))
    }

    /// The pipe broke: closes stdin, waits for gbcli to end, and names
    /// what it said on stderr.
    fn dead(&mut self, what: &str) -> HarnessError {
        self.stdin = None;
        let status = self
            .child
            .wait()
            .map_or_else(|e| e.to_string(), |s| s.to_string());
        let stderr = self
            .stderr
            .take()
            .and_then(|h| h.join().ok())
            .unwrap_or_default();
        HarnessError::Pipe(format!(
            "{what}; gbcli serve ended ({status}): {}",
            stderr.trim()
        ))
    }
}

impl Drop for Serve {
    fn drop(&mut self) {
        // Closing stdin ends `serve`; waiting reaps it.
        self.stdin = None;
        let _ = self.child.wait();
    }
}
