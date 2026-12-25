//! Writes the whole project as one JSON document, for tools with no exporter of their own.
//! `schemas/recite-dialogue-v1.schema.json` describes it.
mod statements;
mod values;

use std::collections::BTreeMap;

use recite_compiler::compile::CompileInput;
use recite_compiler::pot::{extract_pot, extract_pot_with_schema};
use recite_core::ast::{Block, SourceFile};
use recite_core::po::{PlayableTranslation, PotDocument};
use recite_core::project::ProjectScene;
use recite_core::schema::export_schema_manifest_json;
use serde::Serialize;
use serde_json::Value;

use super::languages::{Catalog, languages};
use super::walk::opening_comments;
use super::{ExportError, ExportRequest, Exported, ExportedFile, json, origin};
use statements::{Statement, Writer};
use values::{Metadata, metadata};

const FORMAT: &str = "recite-dialogue";
const FORMAT_VERSION: u32 = 1;

#[derive(Serialize)]
struct Document<'a> {
    format: &'static str,
    format_version: u32,
    name: &'a str,
    language: &'a str,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    scenes: Vec<Scene<'a>>,
    files: Vec<File<'a>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    translations: Vec<Translations<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    schema: Option<Value>,
}

#[derive(Serialize)]
struct Scene<'a> {
    id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<&'a str>,
    block: &'a str,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    participants: &'a [String],
    #[serde(skip_serializing_if = "Option::is_none")]
    presentation: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cinematic_scene: Option<&'a str>,
}

#[derive(Serialize)]
struct File<'a> {
    path: &'a str,
    /// The comments before its first block.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    comments: Vec<&'a str>,
    blocks: Vec<BlockRecord<'a>>,
}

#[derive(Serialize)]
struct BlockRecord<'a> {
    id: &'a str,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    default: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    speaker: Option<&'a str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    metadata: Metadata<'a>,
    statements: Vec<Statement<'a>>,
}

/// One catalogue. The first with a translation decides it.
#[derive(Serialize)]
struct Translations<'a> {
    language: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    plural_forms: Option<&'a str>,
    /// By PO context, which for lines and choices is the ID.
    texts: BTreeMap<&'a str, Vec<&'a str>>,
}

pub(super) fn write(
    request: &ExportRequest<'_>,
    sources: &[SourceFile],
) -> Result<Exported, ExportError> {
    let mut findings = Vec::new();
    let languages = languages(request, &mut findings);
    let texts = translatable(request)?;
    let translations = languages
        .iter()
        .flat_map(|language| {
            let texts = &texts;
            language
                .catalogs
                .iter()
                .map(move |catalog| translations(&language.tag, catalog, texts))
        })
        .collect();
    let files = sources
        .iter()
        .zip(request.sources)
        .map(|(source, text)| {
            Ok(File {
                path: &source.path,
                comments: opening_comments(text.source).map(str::trim).collect(),
                blocks: source
                    .blocks
                    .iter()
                    .map(|block| block_record(request, block))
                    .collect::<Result<_, _>>()?,
            })
        })
        .collect::<Result<_, ExportError>>()?;
    let document = Document {
        format: FORMAT,
        format_version: FORMAT_VERSION,
        name: request.name,
        language: request.language,
        scenes: request.scenes.iter().map(scene).collect(),
        files,
        translations,
        schema: request.schema.map(schema).transpose()?,
    };
    Ok(Exported {
        files: vec![ExportedFile {
            path: format!("{}.json", request.name),
            contents: json(&document),
            origins: sources.iter().map(origin).collect(),
        }],
        starts: request.starts().into_iter().map(str::to_owned).collect(),
        findings,
    })
}

fn scene(scene: &ProjectScene) -> Scene<'_> {
    Scene {
        id: &scene.id,
        title: scene.title.as_deref(),
        block: &scene.block,
        participants: &scene.participants,
        presentation: scene.presentation.as_deref(),
        cinematic_scene: scene.cinematic_scene.as_deref(),
    }
}

fn block_record<'a>(
    request: &ExportRequest<'a>,
    block: &'a Block,
) -> Result<BlockRecord<'a>, ExportError> {
    let speaker = block.default_speaker.as_ref().map(|id| id.as_str());
    Ok(BlockRecord {
        id: block.id.as_str(),
        default: block.is_default,
        speaker,
        metadata: metadata(&block.metadata),
        statements: Writer {
            schema: request.schema,
            speaker,
        }
        .statements(&block.statements)?,
    })
}

fn schema(schema: &recite_core::schema::ProjectSchema) -> Result<Value, ExportError> {
    let manifest = export_schema_manifest_json(schema).map_err(|_| ExportError::Schema)?;
    serde_json::from_str(&manifest).map_err(|_| ExportError::Schema)
}

/// Every text a catalogue can translate.
fn translatable(request: &ExportRequest<'_>) -> Result<PotDocument, ExportError> {
    let inputs = request
        .sources
        .iter()
        .map(|source| CompileInput::new(source.path, source.source));
    let report = match request.schema {
        Some(schema) => extract_pot_with_schema(inputs, schema),
        None => extract_pot(inputs),
    };
    report.catalog.ok_or(ExportError::Invalid)
}

fn translations<'a>(tag: &str, catalog: &Catalog<'a>, texts: &PotDocument) -> Translations<'a> {
    let sources = texts
        .entries
        .iter()
        .map(|entry| (entry.context.as_str(), entry))
        .collect::<BTreeMap<_, _>>();
    let is_current = |base: &str, translation: &PlayableTranslation<'_>| {
        sources.get(base).is_some_and(|entry| {
            let source = std::iter::once(&entry.source_text).chain(&entry.plural_source_text);
            translation.is_of(source.map(String::as_str))
        })
    };
    let texts = catalog
        .playable
        .iter()
        .filter(|(base, translation)| is_current(base, translation))
        .filter_map(|(_, translation)| {
            Some((translation.entry().context()?, translation.forms().to_vec()))
        })
        .collect();
    Translations {
        language: tag.to_owned(),
        plural_forms: catalog.plural_forms,
        texts,
    }
}
