//! Writes an import as a new project that `recite play` can open straight away.
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use recite_compiler::compile::CompileRequest;
use recite_core::schema::{ProjectSchema, load_schema_manifest_str};
use recite_import::{ImportReport, OriginalNames};

use crate::error::CliError;
use crate::fs::{LooseKeys, SourceSet, compile_options, write_new, write_staged_asset};

mod manifest;

use manifest::{Scene, manifest, scenes};

const MANIFEST: &str = "recite.project.toml";
const SCHEMA: &str = "schema.json";
/// Where translations go, relative to the project.
const CATALOGS: &str = "locales";
const GITIGNORE: &str = "/build/\n";

/// Writes the project into `root`, which must not exist. `default_block` starts its one scene,
/// unless the import has scenes of its own. `schema` is the schema file the import was checked
/// against, copied into the project.
pub(super) fn write(
    root: &Path,
    report: &ImportReport,
    default_block: &str,
    schema: Option<(&Path, &ProjectSchema)>,
) -> Result<(), CliError> {
    // create_dir is exclusive, so an existing folder, file or symlink is never written into.
    fs::create_dir(root).map_err(|source| CliError::Write {
        path: root.to_owned(),
        source,
    })?;
    let written = write_files(root, report, default_block, schema);
    if written.is_err() {
        // This run made the folder, and leaving it would stop another try. The first error is the
        // one to report.
        let _ = fs::remove_dir_all(root);
    }
    written
}

fn write_files(
    root: &Path,
    report: &ImportReport,
    default_block: &str,
    schema: Option<(&Path, &ProjectSchema)>,
) -> Result<(), CliError> {
    for file in &report.files {
        write_new(&root.join(&file.path), file.source.as_bytes())?;
    }
    let originals = OriginalNames::from(report);
    if !originals.is_empty() {
        write_new(
            &root.join(OriginalNames::FILE_NAME),
            originals.to_toml_string().as_bytes(),
        )?;
    }
    let own_schema = own_schema(report)?;
    if let Some((manifest, _)) = &own_schema {
        write_new(&root.join(SCHEMA), manifest.as_bytes())?;
    } else if let Some((path, _)) = schema {
        let bytes = fs::read(path).map_err(|source| CliError::Read {
            path: path.to_owned(),
            source,
        })?;
        write_new(&root.join(SCHEMA), &bytes)?;
    }
    let schema = own_schema
        .as_ref()
        .map(|(_, schema)| schema)
        .or(schema.map(|(_, schema)| schema));
    let catalogs = report
        .project
        .as_ref()
        .map_or(&[][..], |project| &project.catalogs);
    let mut names = FileNames::new(catalogs.len());
    for catalog in catalogs {
        let name = names.take(&catalog.language);
        let path = root.join(CATALOGS).join(format!("{name}.po"));
        write_new(&path, catalog.contents.as_bytes())?;
    }
    write_new(&root.join(".gitignore"), GITIGNORE.as_bytes())?;
    let scenes = scenes(report, default_block, schema);
    let manifest = manifest(&scenes, report.project.as_ref(), schema.is_some());
    write_new(&root.join(MANIFEST), manifest.as_bytes())?;
    build(root, report, &scenes, schema)
}

/// The schema that came with the import, or that it worked out.
fn own_schema(report: &ImportReport) -> Result<Option<(&str, ProjectSchema)>, CliError> {
    let project = report.project.as_ref();
    let manifest = project
        .and_then(|project| project.schema.as_deref())
        .or(report.schema.as_deref());
    manifest
        .map(|manifest| {
            load_schema_manifest_str(SCHEMA, manifest)
                .into_result()
                .map(|(schema, _)| (manifest, schema))
                .map_err(|_| CliError::Diagnostics)
        })
        .transpose()
}

/// Names for files that are each called after something in the import.
struct FileNames {
    taken: BTreeSet<String>,
    /// How many digits a number has, so that files sort in the order they were named.
    digits: usize,
}

impl FileNames {
    /// Leaves room for a number and an extension in what file systems allow.
    const LONGEST: usize = 60;

    /// For `count` files.
    fn new(count: usize) -> Self {
        Self {
            taken: BTreeSet::new(),
            digits: count.to_string().len(),
        }
    }

    /// `name` as a file name that hasn't been taken, whatever its case.
    fn take(&mut self, name: &str) -> String {
        let safe = name
            .chars()
            .take(Self::LONGEST)
            .map(|character| match character {
                '-' | '_' => character,
                _ if character.is_alphanumeric() => character,
                _ => '_',
            })
            .collect::<String>();
        let digits = self.digits;
        std::iter::once(safe.clone())
            .chain((2..).map(|number: u32| format!("{safe}_{number:0digits$}")))
            .find(|name| self.taken.insert(name.to_lowercase()))
            .unwrap_or(safe)
    }
}

/// Builds each scene's asset as `recite compile` would, so the project validates as written. A
/// speaker the schema doesn't declare stops the build; the import's review items name it.
fn build(
    root: &Path,
    report: &ImportReport,
    scenes: &[Scene<'_>],
    schema: Option<&ProjectSchema>,
) -> Result<(), CliError> {
    let paths = report
        .files
        .iter()
        .map(|file| root.join(&file.path))
        .collect::<Vec<PathBuf>>();
    for scene in scenes {
        let asset = root.join(&scene.asset);
        let sources = SourceSet::read(&paths, LooseKeys::OutputRoot(&asset))?;
        let options = compile_options(sources.asset_id(&asset), schema)?;
        let compiled =
            CompileRequest::new(sources.named_inputs(), options, schema).messagepack()?;
        if let Some(bytes) = compiled.messagepack {
            write_staged_asset(&asset, &bytes)?;
        }
    }
    Ok(())
}
