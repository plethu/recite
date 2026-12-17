//! A crate the release publishes reaches only crates.io and other published workspace crates
//! through its normal and build dependencies.
//!
//! `cargo publish` takes a dependency that names both `version` and `git` from crates.io, and
//! drops the workspace's `[patch]` tables, without an error. A crate that builds here against a
//! fork or a pinned revision would build from upstream once published. Forks and pins belong in
//! crates with `publish = false`.

use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::Path;
use std::process::Command;

/// How `cargo metadata` names crates.io: its default index, or the same index by its sparse URL.
const CRATES_IO: &[&str] = &[
    "registry+https://github.com/rust-lang/crates.io-index",
    "sparse+https://index.crates.io/",
];

enum Package<'a> {
    Member { published: bool },
    External { source: Option<&'a str> },
}

impl Package<'_> {
    /// Why a published crate can't reach this one, or `None` if it can.
    fn problem(&self) -> Option<String> {
        match self {
            Self::Member { published: true } => None,
            Self::Member { published: false } => Some("is not published".to_owned()),
            Self::External {
                source: Some(source),
            } if CRATES_IO.contains(source) => None,
            Self::External {
                source: Some(source),
            } => Some(format!("comes from {source}")),
            Self::External { source: None } => {
                Some("comes from a path outside the workspace".to_owned())
            }
        }
    }
}

fn strings(value: &Value) -> impl Iterator<Item = &str> {
    value
        .as_array()
        .expect("a list")
        .iter()
        .map(|item| item.as_str().expect("a string"))
}

/// Each package a published workspace crate reaches that crates.io won't give it, once, with
/// the dependencies that reach it.
fn violations(metadata: &Value) -> Vec<String> {
    let members: BTreeSet<&str> = strings(&metadata["workspace_members"]).collect();
    let mut names = BTreeMap::new();
    let packages: BTreeMap<&str, Package<'_>> = metadata["packages"]
        .as_array()
        .expect("packages")
        .iter()
        .map(|package| {
            let id = package["id"].as_str().expect("package id");
            names.insert(id, package["name"].as_str().expect("package name"));
            let entry = if members.contains(id) {
                // The same rule as `scripts/release/publish-crates.sh plan`: a manifest without
                // `publish` is published to crates.io.
                Package::Member {
                    published: package["publish"].is_null(),
                }
            } else {
                Package::External {
                    source: package["source"].as_str(),
                }
            };
            (id, entry)
        })
        .collect();
    let edges: BTreeMap<&str, Vec<&str>> = metadata["resolve"]["nodes"]
        .as_array()
        .expect("resolve nodes")
        .iter()
        .map(|node| {
            let shipped = node["deps"]
                .as_array()
                .expect("node deps")
                .iter()
                .filter(|dep| {
                    dep["dep_kinds"]
                        .as_array()
                        .expect("dep kinds")
                        .iter()
                        .any(|kind| kind["kind"].is_null() || kind["kind"] == "build")
                })
                .map(|dep| dep["pkg"].as_str().expect("dep id"))
                .collect();
            (node["id"].as_str().expect("node id"), shipped)
        })
        .collect();

    let mut found = BTreeMap::new();
    let roots = members
        .iter()
        .filter(|id| matches!(packages[*id], Package::Member { published: true }));
    for root in roots {
        let mut seen = BTreeSet::from([*root]);
        // Breadth first, so each package is named by its shortest route.
        let mut pending: VecDeque<Vec<&str>> =
            edges[root].iter().map(|id| vec![*root, id]).collect();
        while let Some(path) = pending.pop_front() {
            let id = path[path.len() - 1];
            if !seen.insert(id) {
                continue;
            }
            // A crates.io crate is walked too: `[patch]` can swap what it depends on.
            match packages[id].problem() {
                Some(why) => {
                    let route: Vec<&str> = path.iter().map(|id| names[id]).collect();
                    found
                        .entry(id)
                        .or_insert_with(|| format!("{}, which {why}", route.join(" -> ")));
                }
                None => pending.extend(edges[id].iter().map(|next| {
                    let mut longer = path.clone();
                    longer.push(next);
                    longer
                })),
            }
        }
    }
    found.into_values().collect()
}

#[test]
fn published_crates_reach_only_crates_io() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let output = Command::new(cargo)
        .current_dir(root)
        // Not `--offline`: the resolve names every platform's packages, and a build here fetches
        // only this one's.
        .args([
            "metadata",
            "--format-version",
            "1",
            "--all-features",
            "--locked",
        ])
        .output()
        .expect("run cargo metadata");
    assert!(
        output.status.success(),
        "cargo metadata failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let metadata = serde_json::from_slice(&output.stdout).expect("cargo metadata output");
    let found = violations(&metadata);
    assert!(
        found.is_empty(),
        "published crates that would build differently from crates.io:\n  {}",
        found.join("\n  ")
    );
}

const FORK: &str = "git+https://github.com/plethu/xilem?rev=04a67ab";

fn package(id: &str, source: Option<&str>, publish: Option<&[&str]>) -> Value {
    json!({ "id": id, "name": id, "source": source, "publish": publish })
}

fn from_crates_io(id: &str) -> Value {
    package(id, Some(CRATES_IO[0]), None)
}

fn from_fork(id: &str) -> Value {
    package(id, Some(FORK), None)
}

/// A workspace crate, or a path dependency outside the workspace.
fn local(id: &str) -> Value {
    package(id, None, None)
}

fn unpublished(id: &str) -> Value {
    package(id, None, Some(&[]))
}

/// A workspace as `cargo metadata` describes it, with edges `(from, to, kind)`.
fn workspace(members: &[&str], packages: &[Value], edges: &[(&str, &str, Option<&str>)]) -> Value {
    let edges: Vec<_> = edges
        .iter()
        .map(|(from, to, kind)| (*from, *to, json!([{ "kind": kind }])))
        .collect();
    workspace_with_kinds(members, packages, &edges)
}

/// A workspace whose edges `(from, to, dep_kinds)` give each kind in `cargo metadata`'s form.
fn workspace_with_kinds(
    members: &[&str],
    packages: &[Value],
    edges: &[(&str, &str, Value)],
) -> Value {
    let nodes: Vec<Value> = packages
        .iter()
        .map(|package| {
            let id = &package["id"];
            let deps: Vec<Value> = edges
                .iter()
                .filter(|(from, ..)| id == from)
                .map(|(_, to, kinds)| json!({ "pkg": to, "dep_kinds": kinds }))
                .collect();
            json!({ "id": id, "deps": deps })
        })
        .collect();
    json!({ "workspace_members": members, "packages": packages, "resolve": { "nodes": nodes } })
}

#[test]
fn a_fork_reached_directly_through_a_build_script_or_through_a_patch_is_caught() {
    let metadata = workspace(
        &["base"],
        &[
            local("base"),
            from_fork("xilem"),
            from_crates_io("accesskit"),
            from_fork("accesskit_consumer"),
            from_fork("cc"),
        ],
        &[
            ("base", "xilem", None),
            ("base", "accesskit", None),
            ("accesskit", "accesskit_consumer", None),
            ("base", "cc", Some("build")),
        ],
    );
    assert_eq!(
        violations(&metadata),
        [
            format!("base -> accesskit -> accesskit_consumer, which comes from {FORK}"),
            format!("base -> cc, which comes from {FORK}"),
            format!("base -> xilem, which comes from {FORK}"),
        ]
    );
}

#[test]
fn an_unpublished_workspace_crate_or_an_outside_path_is_caught() {
    let metadata = workspace(
        &["base", "lab"],
        &[local("base"), unpublished("lab"), local("vendored")],
        &[("base", "lab", None), ("base", "vendored", None)],
    );
    assert_eq!(
        violations(&metadata),
        [
            "base -> lab, which is not published",
            "base -> vendored, which comes from a path outside the workspace",
        ]
    );
}

#[test]
fn a_fork_is_reported_once_through_any_kind_of_shipped_edge() {
    let metadata = workspace_with_kinds(
        &["base", "core"],
        &[
            local("base"),
            local("core"),
            from_crates_io("bindgen"),
            from_fork("cc"),
            from_fork("winit"),
        ],
        &[
            ("base", "core", json!([{ "kind": "dev" }, { "kind": null }])),
            (
                "core",
                "winit",
                json!([{ "kind": null, "target": "cfg(windows)" }]),
            ),
            ("core", "bindgen", json!([{ "kind": "build" }])),
            ("bindgen", "cc", json!([{ "kind": "build" }])),
        ],
    );
    assert_eq!(
        violations(&metadata),
        [
            format!("base -> core -> bindgen -> cc, which comes from {FORK}"),
            format!("base -> core -> winit, which comes from {FORK}"),
        ]
    );
}

#[test]
fn unpublished_crates_and_dev_dependencies_may_use_forks() {
    let metadata = workspace(
        &["base", "lab"],
        &[
            local("base"),
            unpublished("lab"),
            from_crates_io("serde"),
            from_fork("xilem"),
        ],
        &[
            ("base", "serde", None),
            ("base", "xilem", Some("dev")),
            ("base", "lab", Some("dev")),
            ("lab", "xilem", None),
            ("lab", "base", None),
        ],
    );
    assert_eq!(violations(&metadata), Vec::<String>::new());
}
