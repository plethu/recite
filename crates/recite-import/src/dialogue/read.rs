//! Reads a project that `recite export --to json` wrote.
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use recite_core::po::{NewTranslation, PoDocument};
use recite_core::schema::{ProjectSchema, load_schema_manifest_str};
use serde::Deserialize;
use serde_json::Value;

use super::check;
use super::compare::{Change, Difference, differences};
use super::findings::Findings;
use super::{Document, FORMAT, FORMAT_VERSION, Scene, source};
use crate::diagnostics::ImportIssue;
use crate::export::{ExportCatalog, ExportFamily, ExportRequest, ExportSource, export};
use crate::{
    Action, ImportError, ImportFile, ImportItem, ImportReport, ImportRequest, ImportStatus,
    ImportedCatalog, ImportedProject, ImportedScene, ImportedSource, SourceFamily, catalogs,
    validate,
};

/// Whether `source` says it's a project that Recite exported as JSON.
#[must_use]
pub fn is_exported_project(source: &str) -> bool {
    #[derive(Deserialize)]
    struct Marker {
        format: String,
    }
    serde_json::from_str::<Marker>(source).is_ok_and(|marker| marker.format == FORMAT)
}

/// Reads the first of the request's files that isn't a list of records.
pub(crate) fn read(
    request: &ImportRequest<'_>,
    file: &ImportFile<'_>,
) -> Result<ImportReport, ImportError> {
    let mut findings = Findings {
        file: file.source_id,
        items: Vec::new(),
    };
    let Some(input) = Input::parse(request, file, &mut findings)? else {
        return Ok(rejected(findings.items));
    };
    let schema = input.schema.as_ref().or(request.schema);
    let homes = source::homes(&input.document.files);
    let sources = input
        .document
        .files
        .iter()
        .enumerate()
        .map(|(index, dialogue)| {
            source::Writer::new(file.source_id, request.indent, &homes, schema.is_some())
                .file(dialogue, &format!("/files/{index}"))
        })
        .collect::<Vec<_>>();
    let mut report = validate::report(SourceFamily::Json, schema, sources)?;
    let is_valid = report.status != ImportStatus::Invalid;
    if is_valid {
        let open = schema.and_then(|schema| without_unresolved(schema, &report));
        let schema = open.as_ref().or(schema);
        let catalogs = catalogs(&input.document, schema, &report.files);
        input.check(schema, &report.files, &catalogs, &mut findings)?;
        report.project = Some(ImportedProject {
            language: input.document.language.clone().into_owned(),
            scenes: input.document.scenes.iter().map(scene).collect(),
            schema: input.document.schema.as_ref().map(pretty),
            catalogs,
            original_names: input.document.original_names.map(Cow::into_owned),
        });
    }
    report.items.extend(findings.items);
    report.status = validate::status(is_valid, &report.items);
    Ok(report)
}

struct Input {
    value: Value,
    document: Document<'static>,
    /// The document's own.
    schema: Option<ProjectSchema>,
}

impl Input {
    /// `None` when there's nothing to go on with, which `findings` explains.
    fn parse(
        request: &ImportRequest<'_>,
        file: &ImportFile<'_>,
        findings: &mut Findings<'_>,
    ) -> Result<Option<Self>, ImportError> {
        if request.files.len() > 1 {
            findings.invalid("", "Import an exported project on its own.")?;
        }
        if request.mapping.is_some() {
            findings.invalid("", "An exported project doesn't need a field mapping.")?;
        }
        let value = match serde_json::from_str::<Value>(file.source) {
            Ok(value) => value,
            Err(error) => {
                findings.malformed(&error)?;
                return Ok(None);
            }
        };
        if value["format"] != FORMAT {
            findings.invalid(
                "",
                "This is neither a list of records nor a project from `recite export --to json`.",
            )?;
            return Ok(None);
        }
        let version = &value["format_version"];
        if *version != FORMAT_VERSION {
            findings.invalid(
                "/format_version",
                &format!("This version of Recite reads {FORMAT_VERSION}, not {version}."),
            )?;
            return Ok(None);
        }
        // Serde also accepts structs as positional arrays. Provenance is a named map.
        if value
            .get("original_names")
            .is_some_and(|names| !names.is_object())
        {
            findings.invalid("/original_names", "Expected an object of original names.")?;
            return Ok(None);
        }
        let document = match serde_json::from_str::<Document<'static>>(file.source) {
            Ok(document) => document,
            Err(error) => {
                findings.malformed(&error)?;
                return Ok(None);
            }
        };
        if document.schema.is_some() && request.schema.is_some() {
            findings.invalid("/schema", "The project already has a schema.")?;
        }
        let schema = match &document.schema {
            Some(manifest) => {
                let report = load_schema_manifest_str(file.source_id, &pretty(manifest));
                match report.into_result() {
                    Ok((schema, _)) => Some(schema),
                    Err(diagnostics) => {
                        for diagnostic in diagnostics {
                            findings.invalid("/schema", &diagnostic.message)?;
                        }
                        None
                    }
                }
            }
            None => None,
        };
        check::paths(&document, findings)?;
        check::scenes(&document, schema.as_ref().or(request.schema), findings)?;
        if let Err(error) = document.validate_original_names() {
            findings.invalid("/original_names", &error.to_string())?;
        }
        Ok(findings.items.is_empty().then_some(Self {
            value,
            document,
            schema,
        }))
    }

    /// Exports the imported project and reports anything that isn't as it was.
    fn check(
        &self,
        schema: Option<&ProjectSchema>,
        sources: &[ImportedSource],
        catalogs: &[ImportedCatalog],
        findings: &mut Findings<'_>,
    ) -> Result<(), ImportError> {
        let read = serde_json::to_value(&self.document)?;
        let mut unknown = BTreeSet::new();
        for Difference { pointer, .. } in differences(&self.value, &read) {
            let name = pointer.rsplit('/').next().unwrap_or_default();
            if unknown.insert(name.to_owned()) {
                let detail = format!("`{name}` isn't part of the format, so it's left out.");
                findings.add(ImportIssue::Unsupported, &pointer, &detail)?;
            }
        }
        let sources = sources
            .iter()
            .map(|source| ExportSource::new(&source.path, &source.source))
            .collect::<Vec<_>>();
        let mut documents = Vec::with_capacity(catalogs.len());
        for (index, catalog) in catalogs.iter().enumerate() {
            match PoDocument::parse(catalog.contents.as_str()) {
                Ok(document) => documents.push(document),
                Err(error) => {
                    findings.invalid(&format!("/translations/{index}"), &error.to_string())?;
                }
            }
        }
        if documents.len() < catalogs.len() {
            return Ok(());
        }
        let catalogs = documents
            .iter()
            .map(|document| ExportCatalog::new(findings.file, document))
            .collect::<Vec<_>>();
        let mut request = ExportRequest::new(ExportFamily::Json, &self.document.name, &sources);
        request.schema = schema;
        request.language = &self.document.language;
        request.catalogs = &catalogs;
        let exported = export(&request)?;
        let exported = exported
            .files
            .first()
            .map(|file| serde_json::from_str::<Value>(&file.contents))
            .transpose()?
            .unwrap_or_default();
        for property in ["files", "translations"] {
            for Difference { pointer, change } in differences(&read[property], &exported[property])
            {
                let pointer = format!("/{property}{pointer}");
                let (issue, detail) = match change {
                    // What the schema says about placeholders and arguments can be added.
                    Change::Added(value) if pointer.ends_with("/speaker") => (
                        ImportIssue::Loss,
                        format!("This line gets its block's speaker, {}.", shown(value)),
                    ),
                    Change::Added(_) => continue,
                    Change::Spacing => (
                        ImportIssue::Loss,
                        "The spaces or line breaks in this text change.".to_owned(),
                    ),
                    Change::Lost if property == "translations" => (
                        ImportIssue::Unsupported,
                        "This translation is empty or has no line.".to_owned(),
                    ),
                    Change::Lost => (ImportIssue::Invalid, "This would be lost.".to_owned()),
                    Change::Other { before, after } => (
                        ImportIssue::Invalid,
                        format!("{} would become {}.", shown(before), shown(after)),
                    ),
                };
                findings.add(issue, &pointer, &detail)?;
            }
        }
        Ok(())
    }
}

/// A value short enough for a message.
fn shown(value: &Value) -> String {
    const LONGEST: usize = 60;
    let value = value.to_string();
    if value.chars().count() <= LONGEST {
        return format!("`{value}`");
    }
    let start = value.chars().take(LONGEST).collect::<String>();
    format!("`{start}…`")
}

fn scene(scene: &Scene<'_>) -> ImportedScene {
    ImportedScene {
        id: scene.id.to_string(),
        title: scene.title.as_deref().map(str::to_owned),
        block: scene.block.to_string(),
        participants: scene.participants.iter().map(ToString::to_string).collect(),
        presentation: scene.presentation.as_deref().map(str::to_owned),
        cinematic_scene: scene.cinematic_scene.as_deref().map(str::to_owned),
    }
}

/// One catalogue for each of the document's, which `findings` then checks nothing is missing from.
fn catalogs(
    document: &Document<'_>,
    schema: Option<&ProjectSchema>,
    sources: &[ImportedSource],
) -> Vec<ImportedCatalog> {
    let Some(template) = catalogs::template(schema, sources) else {
        return Vec::new();
    };
    document
        .translations
        .iter()
        .map(|translations| {
            let texts = translations
                .texts
                .iter()
                .map(|(context, forms)| {
                    let translation = NewTranslation {
                        forms: forms.iter().map(AsRef::as_ref).collect(),
                        is_fuzzy: false,
                    };
                    (context.as_ref(), translation)
                })
                .collect::<BTreeMap<_, _>>();
            let plural_forms = translations.plural_forms.as_deref();
            catalogs::catalog(&template, &translations.language, plural_forms, &texts)
        })
        .collect()
}

/// The schema without its speakers, if the dialogue has some that it doesn't declare. The report
/// already lists those.
fn without_unresolved(schema: &ProjectSchema, report: &ImportReport) -> Option<ProjectSchema> {
    report
        .items
        .iter()
        .any(|item| item.action == Action::Unresolved)
        .then(|| {
            let mut schema = schema.clone();
            schema.speakers.clear();
            schema
        })
}

fn pretty(value: &Value) -> String {
    format!("{value:#}\n")
}

fn rejected(items: Vec<ImportItem>) -> ImportReport {
    ImportReport {
        items,
        ..ImportReport::empty(SourceFamily::Json)
    }
}
