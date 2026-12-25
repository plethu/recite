//! Writes an import as a new project that `recite play` can open straight away.
use std::fs;
use std::path::{Path, PathBuf};

use recite_compiler::compile::CompileRequest;
use recite_core::schema::ProjectSchema;
use recite_import::{ImportReport, OriginalNames};
use toml_edit::{Array, ArrayOfTables, DocumentMut, Item, Table, value};

use crate::error::CliError;
use crate::fs::{LooseKeys, SourceSet, compile_options, write_new, write_staged_asset};

const MANIFEST: &str = "recite.project.toml";
const SCHEMA: &str = "schema.json";
const ORIGINAL_NAMES: &str = "original-names.toml";
const SCENE_ID: &str = "main";
const ASSET: &str = "build/main.recitec";
const GITIGNORE: &str = "/build/\n";
/// A scene names at least one participant, and narration has no speaker to name.
const NARRATOR: &str = "narrator";

/// Writes the project into `root`, which must not exist. `default_block` starts its one scene;
/// `schema` is the schema file the import was checked against, copied into the project.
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
    for file in &report.files {
        write_new(&root.join(&file.path), file.source.as_bytes())?;
    }
    let originals = OriginalNames::from(report);
    if !originals.is_empty() {
        write_new(
            &root.join(ORIGINAL_NAMES),
            originals.to_toml_string().as_bytes(),
        )?;
    }
    if let Some((path, _)) = schema {
        let bytes = fs::read(path).map_err(|source| CliError::Read {
            path: path.to_owned(),
            source,
        })?;
        write_new(&root.join(SCHEMA), &bytes)?;
    }
    write_new(&root.join(".gitignore"), GITIGNORE.as_bytes())?;
    let schema = schema.map(|(_, schema)| schema);
    let manifest = manifest(
        default_block,
        &participants(report, schema),
        schema.is_some(),
    );
    write_new(&root.join(MANIFEST), manifest.as_bytes())?;
    build(root, report, schema)
}

/// Builds the scene's asset as `recite compile` would, so the project validates as written. A
/// speaker the schema doesn't declare stops the build; the import's review items name it.
fn build(
    root: &Path,
    report: &ImportReport,
    schema: Option<&ProjectSchema>,
) -> Result<(), CliError> {
    let paths = report
        .files
        .iter()
        .map(|file| root.join(&file.path))
        .collect::<Vec<PathBuf>>();
    let asset = root.join(ASSET);
    let sources = SourceSet::read(&paths, LooseKeys::OutputRoot(&asset))?;
    let options = compile_options(sources.asset_id(&asset), schema)?;
    let compiled = CompileRequest::new(sources.named_inputs(), options, schema).messagepack()?;
    match compiled.messagepack {
        Some(bytes) => write_staged_asset(&asset, &bytes),
        None => Ok(()),
    }
}

fn manifest(default_block: &str, participants: &[&str], schema: bool) -> String {
    let mut document = DocumentMut::new();
    document["format_version"] = value(1);
    if schema {
        let mut project = Table::new();
        project["schema"] = value(SCHEMA);
        document["project"] = Item::Table(project);
    }
    let mut scene = Table::new();
    scene["id"] = value(SCENE_ID);
    scene["asset"] = value(ASSET);
    scene["block"] = value(default_block);
    scene["participants"] = value(participants.iter().copied().collect::<Array>());
    let mut scenes = ArrayOfTables::new();
    scenes.push(scene);
    document["scenes"] = Item::ArrayOfTables(scenes);
    document.to_string()
}

/// The speakers the dialogue names; without any, the schema's first speaker or a narrator.
fn participants<'a>(report: &'a ImportReport, schema: Option<&'a ProjectSchema>) -> Vec<&'a str> {
    if !report.speakers.is_empty() {
        return report.speakers.iter().map(String::as_str).collect();
    }
    let declared = schema.and_then(|schema| schema.speakers.keys().next());
    vec![declared.map_or(NARRATOR, |speaker| speaker.as_str())]
}

#[cfg(test)]
mod tests;
