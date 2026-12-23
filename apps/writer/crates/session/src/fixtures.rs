//! A preview run saved among the project's fixtures.
use crate::files;
use recite_config::{PROJECT_MANIFEST_FILE, ProjectManifest};
use recite_writer_model::RecordedRun;
use std::{io, path::Path};

const FOLDER: &str = "tests";

/// Where a run's fixture would go, for the writer to name.
pub struct Proposal {
    scene: String,
    /// The scene's title, or its id.
    pub scene_name: String,
    /// Project-relative; empty for the project's own folder.
    pub folder: String,
    pub name: String,
    run: RecordedRun,
    manifest: ProjectManifest,
}

pub struct Saved {
    pub key: String,
    /// Whether `[discovery].fixtures` selects it, as coverage needs.
    pub selected: bool,
}

/// Reads the project from disk; call from a worker.
pub fn propose(root: &Path, run: RecordedRun) -> Result<Proposal, String> {
    let report = recite_config::discover_project(root).map_err(|error| error.to_string())?;
    let manifest = report.manifest().clone();
    let scenes = &manifest.source().manifest().scenes;
    let scene = scenes
        .iter()
        .find(|scene| scene.block == run.block())
        .ok_or_else(|| {
            format!(
                "No scene in {PROJECT_MANIFEST_FILE} starts at {}. A fixture plays a scene from \
                 its first beat, so preview from there or add a [[scenes]] entry for this beat.",
                run.block()
            )
        })?;
    let name = scene.id.replace(['/', '\\'], "-");
    let folder = folder(&manifest, &name);
    let name = unused(root, &folder, name);
    Ok(Proposal {
        scene: scene.id.clone(),
        scene_name: scene.title.as_ref().unwrap_or(&scene.id).clone(),
        folder,
        name,
        run,
        manifest,
    })
}

impl Proposal {
    pub fn save(&self, name: &str) -> Result<Saved, String> {
        let name = name.trim().trim_suffix(".toml");
        if name.is_empty() || name.starts_with('.') || name.contains(['/', '\\']) {
            return Err("Give the fixture a file name, without a folder.".into());
        }
        let key = key(&self.folder, name);
        let path = self.manifest.project_root().join(&key);
        files::create_new(&path, self.run.fixture(&self.scene).as_bytes()).map_err(|error| {
            if error.kind() == io::ErrorKind::AlreadyExists {
                format!("{key} already exists. Choose another name.")
            } else {
                format!("{key} was not saved: {error}")
            }
        })?;
        Ok(Saved {
            selected: self.manifest.fixture_key(&path).is_some(),
            key,
        })
    }
}

fn key(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        format!("{name}.toml")
    } else {
        format!("{folder}/{name}.toml")
    }
}

/// The first folder where `[discovery].fixtures` would select the file: one a pattern names, or
/// one that already holds a fixture.
fn folder(manifest: &ProjectManifest, name: &str) -> String {
    let named = manifest.fixture_folders();
    let found = manifest
        .find_fixtures()
        .unwrap_or_else(recite_config::Incomplete::into_readable);
    let used = found.into_iter().map(|fixture| {
        let key = fixture.key().as_str();
        key.rsplit_once('/')
            .map_or("", |(folder, _)| folder)
            .to_owned()
    });
    named
        .into_iter()
        .chain(used)
        .find(|folder| {
            let path = manifest.project_root().join(key(folder, name));
            manifest.fixture_key(&path).is_some()
        })
        .unwrap_or_else(|| FOLDER.to_owned())
}

/// `name`, or the first of `name-2`, `name-3` and so on that no file has.
fn unused(root: &Path, folder: &str, name: String) -> String {
    let taken = |name: &str| root.join(key(folder, name)).exists();
    if !taken(&name) {
        return name;
    }
    (2_u32..)
        .map(|number| format!("{name}-{number}"))
        .find(|numbered| !taken(numbered))
        .unwrap_or(name)
}
