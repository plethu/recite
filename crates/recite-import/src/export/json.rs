//! Writes the whole project as one JSON document, for tools with no exporter of their own.
mod statements;
mod values;

use std::borrow::Cow;
use std::collections::BTreeMap;

use recite_compiler::compile::CompileInput;
use recite_compiler::pot::{extract_pot, extract_pot_with_schema};
use recite_core::ast::{Block, SourceFile};
use recite_core::po::{PlayableTranslation, PotDocument};
use recite_core::project::ProjectScene;
use recite_core::schema::export_schema_manifest_json;
use serde_json::Value;

use super::languages::{Catalog, languages};
use super::supplied::Supplied;
use super::walk::opening_comments;
use super::{ExportError, ExportRequest, Exported, ExportedFile, json, origin};
use crate::dialogue::{
    BlockRecord, Document, FORMAT, FORMAT_VERSION, File, Origin, Scene, Translations,
};
use statements::Writer;
use values::metadata;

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
                path: source.path.as_str().into(),
                comments: opening_comments(text.source)
                    .map(|comment| comment.trim().into())
                    .collect(),
                blocks: source
                    .blocks
                    .iter()
                    .map(|block| block_record(request, block))
                    .collect::<Result<_, _>>()?,
            })
        })
        .collect::<Result<_, ExportError>>()?;
    let document = Document {
        format: FORMAT.into(),
        format_version: FORMAT_VERSION,
        name: request.name.into(),
        language: request.language.into(),
        scenes: request.scenes.iter().map(scene).collect(),
        files,
        translations,
        schema: request.schema.map(schema).transpose()?,
        original_names: request
            .originals
            .filter(|names| !names.is_empty())
            .map(Cow::Borrowed),
    };
    document.validate_original_names()?;
    Ok(Exported {
        files: vec![ExportedFile {
            path: format!("{}.json", request.name),
            contents: json(&document),
            origins: sources.iter().map(origin).collect(),
        }],
        starts: request.starts().into_iter().map(str::to_owned).collect(),
        supplied: Supplied::default(),
        findings,
    })
}

fn scene(scene: &ProjectScene) -> Scene<'_> {
    Scene {
        id: scene.id.as_str().into(),
        title: scene.title.as_deref().map(Into::into),
        block: scene.block.as_str().into(),
        participants: scene
            .participants
            .iter()
            .map(|speaker| speaker.as_str().into())
            .collect(),
        presentation: scene.presentation.as_deref().map(Into::into),
        cinematic_scene: scene.cinematic_scene.as_deref().map(Into::into),
    }
}

fn block_record<'a>(
    request: &ExportRequest<'a>,
    block: &'a Block,
) -> Result<BlockRecord<'a>, ExportError> {
    let speaker = block.default_speaker.as_ref().map(|id| id.as_str());
    Ok(BlockRecord {
        id: block.id.as_str().into(),
        default: block.is_default,
        speaker: speaker.map(Into::into),
        metadata: metadata(&block.metadata),
        statements: Writer {
            schema: request.schema,
            speaker,
        }
        .statements(&block.statements)?,
        origin: Origin::Document,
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
            let forms = translation.forms().iter().map(|&form| form.into());
            Some((translation.entry().context()?.into(), forms.collect()))
        })
        .collect();
    Translations {
        language: tag.to_owned().into(),
        plural_forms: catalog.plural_forms.map(Into::into),
        texts,
    }
}
