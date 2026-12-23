//! The game's Rust code, carried across renames in Recite's Rust API.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use super::files::Change;
use crate::error::CliError;
use crate::fs::display_path;

mod imports;
mod preview_names;
mod tokens;

use tokens::Tokens;

/// Where the game's Rust code is, seen from the project.
struct HostRoot {
    path: PathBuf,
    /// The path from the project up to it, as the report shows it.
    shown: PathBuf,
}

struct RustFile {
    path: PathBuf,
    shown: String,
    text: String,
    tokens: Tokens,
}

pub(super) fn changes(project_root: &Path) -> Result<Vec<Change>, CliError> {
    let project_root = fs::canonicalize(project_root).map_err(|source| CliError::Read {
        path: project_root.to_owned(),
        source,
    })?;
    let files = rust_files(&host_root(&project_root));
    let declared = files
        .iter()
        .flat_map(|file| preview_names::declared(&file.tokens))
        .collect::<BTreeSet<_>>();
    Ok(files
        .into_iter()
        .filter_map(|file| {
            let after = preview_names::rewrite(&file.text, &file.tokens, &declared)?;
            Some(Change::new(file.path, file.shown, file.text, after))
        })
        .collect())
}

/// The Cargo workspace the project lies in, else its package, else the project itself.
fn host_root(project_root: &Path) -> HostRoot {
    let mut package = None;
    for (levels, directory) in project_root.ancestors().enumerate() {
        let Ok(manifest) = recite_core::read_text(directory.join("Cargo.toml")) else {
            continue;
        };
        let found = HostRoot {
            path: directory.to_owned(),
            shown: std::iter::repeat_n("..", levels).collect(),
        };
        if manifest
            .parse::<toml::Table>()
            .is_ok_and(|manifest| manifest.contains_key("workspace"))
        {
            return found;
        }
        package.get_or_insert(found);
    }
    package.unwrap_or_else(|| HostRoot {
        path: project_root.to_owned(),
        shown: PathBuf::new(),
    })
}

/// The files that may use a renamed name, in path order.
fn rust_files(root: &HostRoot) -> Vec<RustFile> {
    let mut paths = Vec::new();
    collect(&root.path, &mut paths);
    paths.sort();
    paths
        .into_iter()
        .filter_map(|path| {
            let text = recite_core::read_text(&path).ok()?;
            if !preview_names::may_use(&text) {
                return None;
            }
            let shown = display_path(&root.shown.join(path.trim_prefix(&root.path)));
            Some(RustFile {
                tokens: Tokens::read(&text)?,
                path,
                shown,
                text,
            })
        })
        .collect()
}

/// Skips what it can't read: a workspace may hold directories that belong to other programs.
fn collect(directory: &Path, paths: &mut Vec<PathBuf>) {
    let vendored = directory.join(".cargo-checksum.json").exists();
    let built = directory.join("CACHEDIR.TAG").exists();
    if vendored || built {
        return;
    }
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if name.as_encoded_bytes().starts_with(b".") || name == "node_modules" {
            continue;
        }
        let path = entry.path();
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => collect(&path, paths),
            Ok(kind) if kind.is_file() && path.extension().is_some_and(|kind| kind == "rs") => {
                paths.push(path);
            }
            _ => {}
        }
    }
}
