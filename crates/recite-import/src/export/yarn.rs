//! Writes a Yarn Spinner 3 project: a `.yarn` file for each source, the project file, and the
//! functions, commands and variables the game has to supply.
mod definitions;
mod expression;
mod metadata;
mod names;
mod nodes;
mod plurals;
mod table_text;
mod tags;
mod text;
mod translations;
mod vocabulary;

use std::collections::BTreeMap;

use recite_core::ast::SourceFile;
use serde::Serialize;

use super::walk::walk;
use super::{
    ExportError, ExportRequest, Exported, ExportedFile, exported_path, free_path,
    has_source_folder, origin,
};
pub(crate) use names::{COMMANDS, FUNCTIONS, is_node_name};
use nodes::Yarn;
pub(crate) use translations::lock;

const PROJECT_FILE_VERSION: u32 = 3;
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProjectFile<'a> {
    project_file_version: u32,
    source_files: [&'static str; 1],
    exclude_files: [&'static str; 0],
    base_language: &'a str,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    localisation: BTreeMap<&'a str, Localisation<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    definitions: Option<&'a str>,
}

#[derive(Serialize)]
struct Localisation<'a> {
    strings: &'a str,
}

pub(super) fn write(
    request: &ExportRequest<'_>,
    sources: &[SourceFile],
) -> Result<Exported, ExportError> {
    let mut yarn = Yarn::new(request, sources);
    let mut files = Vec::with_capacity(sources.len() + 3);
    let strip = has_source_folder(sources);
    for (source, text) in sources.iter().zip(request.sources) {
        walk(source, text.source, request.schema, &mut yarn)?;
        let path = exported_path(&source.path, strip, ".yarn");
        files.push(ExportedFile {
            contents: yarn.finish_file(&path),
            path,
            origins: vec![origin(source)],
        });
    }
    let vocabulary = &mut yarn.vocabulary;
    let nodes = &mut vocabulary.nodes;
    if let Some(contents) =
        definitions::variables_node(&vocabulary.supplied, || nodes.take("Variables"))
    {
        let path = free_path("Variables", ".yarn", &files);
        files.push(ExportedFile::generated(path, contents));
    }
    let definitions = vocabulary.definitions.to_json().map(|contents| {
        let path = format!("{}.ysls.json", request.name);
        files.push(ExportedFile::generated(path.clone(), contents));
        path
    });
    let (tables, table_paths) = yarn.translations.finish()?;
    files.extend(tables);
    let project = super::json(&ProjectFile {
        project_file_version: PROJECT_FILE_VERSION,
        source_files: ["**/*.yarn"],
        exclude_files: [],
        base_language: request.language,
        localisation: table_paths
            .iter()
            .map(|(language, strings)| (language.as_str(), Localisation { strings }))
            .collect(),
        definitions: definitions.as_deref(),
    });
    files.push(ExportedFile::generated(
        format!("{}.yarnproject", request.name),
        project,
    ));
    Ok(Exported {
        files,
        starts: request
            .starts()
            .iter()
            .map(|block| yarn.vocabulary.nodes.of(block))
            .collect(),
        supplied: yarn.vocabulary.supplied,
        findings: yarn.vocabulary.findings,
    })
}
