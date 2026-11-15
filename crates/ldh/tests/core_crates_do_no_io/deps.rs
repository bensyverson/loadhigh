//! The dependency check: each core crate's normal dependencies, by package
//! name, from `cargo metadata`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Deserialize;

use crate::HOST_CRATES;

/// The part of `cargo metadata --format-version 1` this test reads.
#[derive(Deserialize)]
pub(crate) struct Metadata {
    pub(crate) packages: Vec<Package>,
}

#[derive(Deserialize)]
pub(crate) struct Package {
    pub(crate) name: String,
    dependencies: Vec<Dependency>,
}

#[derive(Deserialize)]
struct Dependency {
    /// The package depended on, whatever the manifest renames it to.
    name: String,
    /// `None` for a normal dependency.
    kind: Option<DependencyKind>,
}

#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum DependencyKind {
    Dev,
    Build,
}

/// The workspace members at `root` and their declared dependencies.
pub(crate) fn metadata(root: &Path) -> Metadata {
    let output = Command::new(env!("CARGO"))
        .args([
            "metadata",
            "--format-version",
            "1",
            "--no-deps",
            "--offline",
        ])
        .arg("--manifest-path")
        .arg(root.join("Cargo.toml"))
        .output()
        .expect("cargo metadata runs");
    assert!(
        output.status.success(),
        "cargo metadata failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("cargo metadata's JSON")
}

/// Each normal dependency of a core crate on a host crate, as `package: host
/// crate`, sorted.
pub(crate) fn host_dependencies(metadata: &Metadata) -> Vec<String> {
    let mut problems: Vec<String> = metadata
        .packages
        .iter()
        .filter(|p| !HOST_CRATES.contains(&p.name.as_str()))
        .flat_map(|p| {
            p.dependencies
                .iter()
                .filter(|d| d.kind.is_none() && HOST_CRATES.contains(&d.name.as_str()))
                .map(|d| format!("{}: {}", p.name, d.name))
        })
        .collect();
    problems.sort();
    problems
}

/// The normal dependencies of workspace package `name`, sorted.
pub(crate) fn normal_dependencies(metadata: &Metadata, name: &str) -> Vec<String> {
    let mut deps: Vec<String> = metadata
        .packages
        .iter()
        .filter(|p| p.name == name)
        .flat_map(|p| p.dependencies.iter())
        .filter(|d| d.kind.is_none())
        .map(|d| d.name.clone())
        .collect();
    deps.sort();
    deps
}

/// A throwaway workspace under the test's temp directory holding the two
/// host library crates and one core crate per `(name, manifest tail)` in
/// `cores`, the tail being what follows `[package]`.
fn fixture_workspace(name: &str, cores: &[(&str, &str)]) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&root);
    let mut members = Vec::new();
    let hosts = [("ldh-assets", ""), ("ldh-oracle", "")];
    for (krate, tail) in hosts.iter().chain(cores) {
        let dir = root.join("crates").join(krate);
        fs::create_dir_all(dir.join("src")).expect("a fixture crate directory");
        fs::write(dir.join("src/lib.rs"), "").expect("a fixture lib.rs");
        fs::write(
            dir.join("Cargo.toml"),
            format!(
                "[package]\nname = \"{krate}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n{tail}"
            ),
        )
        .expect("a fixture manifest");
        members.push(format!("\"crates/{krate}\""));
    }
    fs::write(
        root.join("Cargo.toml"),
        format!(
            "[workspace]\nresolver = \"3\"\nmembers = [{}]\n",
            members.join(", ")
        ),
    )
    .expect("a fixture workspace manifest");
    root
}

#[test]
fn finds_a_host_dependency_in_table_form_or_renamed() {
    let root = fixture_workspace(
        "io-guard-forms",
        &[
            (
                "table-form",
                "[dependencies.ldh-assets]\npath = \"../ldh-assets\"\n",
            ),
            (
                "renamed",
                "[dependencies]\noracle = { package = \"ldh-oracle\", path = \"../ldh-oracle\" }\n",
            ),
        ],
    );
    assert_eq!(
        host_dependencies(&metadata(&root)),
        ["renamed: ldh-oracle", "table-form: ldh-assets"]
    );
}

#[test]
fn allows_a_host_crate_as_a_dev_dependency() {
    let root = fixture_workspace(
        "io-guard-dev",
        &[(
            "dev-only",
            "[dev-dependencies]\nldh-assets = { path = \"../ldh-assets\" }\n",
        )],
    );
    assert_eq!(host_dependencies(&metadata(&root)), Vec::<String>::new());
}
