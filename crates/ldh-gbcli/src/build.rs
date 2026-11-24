//! A ROM from one assembly source, through gbcli's `build` op: the source
//! written into a working folder of its own (gbcli writes object files
//! under the project whatever `out` says, gotchas 2026-11-07), built, and
//! the ROM, `.sym` and `.map` written where `rom` says.

use std::fmt;
use std::path::Path;

use gbcli_protocol::{BuildArgs, BuildMade};
use ldh_ir::lir::AsmSource;

use crate::{HarnessError, Serve};

/// Why a build made no ROM.
#[derive(Debug)]
pub enum BuildError {
    /// The working folder or the source could not be written.
    Io(String),
    /// gbcli could not be run, or refused the build (its error verbatim).
    Harness(HarnessError),
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BuildError::Io(why) => f.write_str(why),
            BuildError::Harness(e) => write!(f, "{e}"),
        }
    }
}

/// Writes `asm` as `work/src/main.asm` and builds it with the gbcli at
/// `binary` into `rom` (the `.sym` and `.map` beside it). `work` gets its
/// own `.gbcli/` session store, so no other run's sessions are seen.
pub fn build_asm(
    binary: &Path,
    work: &Path,
    asm: &str,
    rom: &Path,
) -> Result<BuildMade, BuildError> {
    build_asm_with(binary, work, asm, &[], rom)
}

/// [`build_asm`] with `sources` written beside `main.asm`, each at its
/// path under `work` (a song's source and hUGEDriver's files, ldh-gb
/// hugedriver.rs): every `.asm` under `src/` is assembled, and `include/`,
/// when a source puts a file there, is the include path.
pub fn build_asm_with(
    binary: &Path,
    work: &Path,
    asm: &str,
    sources: &[AsmSource],
    rom: &Path,
) -> Result<BuildMade, BuildError> {
    let io = |what: &str, p: &Path, e: std::io::Error| {
        BuildError::Io(format!("cannot write {what} `{}`: {e}", p.display()))
    };
    let src = work.join("src");
    std::fs::create_dir_all(&src).map_err(|e| io("the build folder", &src, e))?;
    let store = work.join(".gbcli");
    std::fs::create_dir_all(&store).map_err(|e| io("the session store", &store, e))?;
    let main = src.join("main.asm");
    std::fs::write(&main, asm).map_err(|e| io("the assembly", &main, e))?;
    for source in sources {
        let path = work.join(&source.path);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| io("the build folder", dir, e))?;
        }
        std::fs::write(&path, &source.text).map_err(|e| io("a source", &path, e))?;
    }
    let mut serve = Serve::start(binary, work, None).map_err(BuildError::Harness)?;
    serve
        .build(BuildArgs {
            dir: Some(work.display().to_string()),
            src: vec!["src".to_owned()],
            include: Vec::new(),
            out: Some(rom.display().to_string()),
            ..BuildArgs::default()
        })
        .map_err(BuildError::Harness)
}
