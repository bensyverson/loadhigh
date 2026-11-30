//! `ldh version [--json]`, and its alias `ldh --version` (07 ▸ `ldh
//! version`): which `ldh` this is, from the stamp `build.rs` set.

use ldh_help::ExitCode;
use serde::Serialize;

use crate::{Output, envelope};

/// What the binary was built from; each of the last three is None for a
/// build outside a git checkout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Version {
    /// The crate version, which many commits share.
    pub version: &'static str,
    /// The commit's full hash.
    pub commit: Option<&'static str>,
    /// The commit's committer date, ISO 8601.
    pub date: Option<&'static str>,
    /// Whether what the binary is built from differed from the commit.
    pub dirty: Option<bool>,
}

/// This binary's.
pub const BUILT: Version = Version {
    version: env!("CARGO_PKG_VERSION"),
    commit: known(env!("LDH_BUILD_COMMIT")),
    date: known(env!("LDH_BUILD_DATE")),
    dirty: match known(env!("LDH_BUILD_TREE")) {
        Some(tree) => Some(matches!(tree.as_bytes(), b"dirty")),
        None => None,
    },
};

const fn known(stamp: &'static str) -> Option<&'static str> {
    if stamp.is_empty() { None } else { Some(stamp) }
}

impl Version {
    /// One fact a line, the same four lines whatever is known.
    pub fn text(&self) -> String {
        const UNKNOWN: &str = "unknown";
        let tree = self
            .dirty
            .map(|dirty| if dirty { "dirty" } else { "clean" });
        format!(
            "ldh {}\ncommit: {}\ndate: {}\ntree: {}\n",
            self.version,
            self.commit.unwrap_or(UNKNOWN),
            self.date.unwrap_or(UNKNOWN),
            tree.unwrap_or(UNKNOWN),
        )
    }
}

pub fn version_verb(json: bool) -> Output {
    let text = if json {
        envelope::ok(&BUILT)
    } else {
        BUILT.text()
    };
    Output::stdout(text, ExitCode::Success)
}
