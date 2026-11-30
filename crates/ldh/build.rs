//! Stamps the binary with the commit it is built from, for `ldh version`.
//! The stamp reaches that verb alone: no ROM, trace or report holds it, so
//! builds stay byte-stable (07 ▸ Determinism).

#[path = "stamp.rs"]
mod stamp;

use std::path::PathBuf;

fn main() {
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets it"));
    let workspace = manifest.parent().and_then(|p| p.parent());
    let read = stamp::read(workspace.expect("crates/ldh is two folders down"));
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=stamp.rs");
    for path in &read.watch {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    let tree = read
        .dirty
        .map(|dirty| if dirty { "dirty" } else { "clean" });
    // Empty is unknown.
    for (name, value) in [
        ("LDH_BUILD_COMMIT", read.commit.as_deref()),
        ("LDH_BUILD_DATE", read.date.as_deref()),
        ("LDH_BUILD_TREE", tree),
    ] {
        println!("cargo:rustc-env={name}={}", value.unwrap_or(""));
    }
}
