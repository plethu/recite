//! Reads the translations in Yarn Spinner's string tables.
mod language;
mod lines;

use recite_core::schema::{ProjectSchema, export_schema_manifest_json, load_schema_manifest_str};
use recite_core::{SourcePosition, SourceSpan};
use serde::Deserialize;

use crate::diagnostics::{ImportIssue, item};
use crate::{
    DEFAULT_LANGUAGE, ExportError, ImportError, ImportItem, ImportReport, ImportRequest,
    ImportStatus, ImportedProject, ImportedSource, Location, Provenance, TranslationTable,
    catalogs, validate,
};
use language::Language;
use lines::{Lines, Row};

/// The columns that say what a translation is.
#[derive(Deserialize)]
struct Record {
    id: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    lock: String,
}

/// Adds the request's translations to `report`, which came from importing its files.
pub(super) fn read(
    request: &ImportRequest<'_>,
    report: &mut ImportReport,
) -> Result<(), ImportError> {
    let has_none = request.language.is_none() && request.translations.is_empty();
    if has_none || report.status == ImportStatus::Invalid || report.files.is_empty() {
        return Ok(());
    }
    let written_in = request.language.unwrap_or(DEFAULT_LANGUAGE);
    let mut inferred = report.schema.as_deref().and_then(|manifest| {
        let loaded = load_schema_manifest_str("schema.json", manifest).into_result();
        loaded.ok().map(|(schema, _)| schema)
    });
    let mut items = Vec::new();
    let languages = languages(request, written_in, &report.files, &mut items)?;
    for language in &languages {
        language.name_speakers(request.schema, inferred.as_mut(), &mut items)?;
    }
    if let Some(schema) = &inferred {
        let manifest = export_schema_manifest_json(schema).map_err(|_| ExportError::Schema)?;
        report.schema = Some(manifest);
    }
    let schema = request.schema.or(inferred.as_ref());
    let translated = match catalogs::template(schema, &report.files) {
        Some(template) => languages
            .iter()
            .map(|language| language.catalog(&template, schema, &mut items))
            .collect::<Result<_, _>>()?,
        None => Vec::new(),
    };
    report.project = Some(ImportedProject {
        language: written_in.to_owned(),
        scenes: Vec::new(),
        schema: None,
        catalogs: translated,
        original_names: None,
    });
    items.sort_by(|left, right| {
        let place = |item: &ImportItem| (item.provenance.file.clone(), item.diagnostic.span.start);
        place(left).cmp(&place(right))
    });
    report.items.append(&mut items);
    report.status = validate::status(true, &report.items);
    Ok(())
}

/// The translations in the request's tables, apart from any for the language `written_in`, which
/// Yarn reads from the scripts.
fn languages<'a>(
    request: &ImportRequest<'a>,
    written_in: &str,
    files: &[ImportedSource],
    items: &mut Vec<ImportItem>,
) -> Result<Vec<Language<'a>>, ImportError> {
    let lines = Lines::new(request, files);
    let mut languages = Vec::<Language<'a>>::new();
    for table in request.translations {
        if table.language.eq_ignore_ascii_case(written_in) {
            continue;
        }
        let known = languages
            .iter()
            .position(|language| language.tag.eq_ignore_ascii_case(table.language));
        let index = known.unwrap_or_else(|| {
            languages.push(Language::new(table.language));
            languages.len() - 1
        });
        read_table(table, &lines, &mut languages[index], items)?;
    }
    Ok(languages)
}

fn read_table<'a>(
    table: &TranslationTable<'a>,
    lines: &Lines<'_>,
    language: &mut Language<'a>,
    items: &mut Vec<ImportItem>,
) -> Result<(), ImportError> {
    let whole = Place::new(table.source_id, 1)?;
    let mut reader = csv::Reader::from_reader(table.source.as_bytes());
    let mut record = csv::StringRecord::new();
    let headers = match reader.headers() {
        Ok(headers) => headers.clone(),
        Err(error) => return whole.report(ImportIssue::Unsupported, unreadable(&error), items),
    };
    let mut unknown: usize = 0;
    let mut outdated: usize = 0;
    loop {
        let read = reader.read_record(&mut record);
        let place = record.position().map_or(1, csv::Position::line);
        let place = Place::new(table.source_id, place)?;
        let record = match read {
            Ok(false) => break,
            Ok(true) => record.deserialize::<Record>(Some(&headers)),
            Err(error) => Err(error),
        };
        let record = match record {
            Ok(record) => record,
            Err(error) => return place.report(ImportIssue::Unsupported, unreadable(&error), items),
        };
        match lines.row(&record.id, &record.text, &record.lock) {
            Row::Untranslated => {}
            Row::Unknown => unknown += 1,
            Row::Unconverted => place.report(
                ImportIssue::Unsupported,
                "This translation's line isn't converted yet. Convert the line, then add the \
                 translation to the catalogue."
                    .to_owned(),
                items,
            )?,
            Row::Line(line) => {
                outdated += usize::from(line.is_outdated);
                language.add(&line, place, items)?;
            }
        }
    }
    if outdated > 0 {
        let detail = format!(
            "Translations marked `fuzzy`: {outdated}. Their lines changed after they were \
             translated, and your game shows the original text. Check each one in the catalogue, \
             then remove the mark."
        );
        whole.report(ImportIssue::Loss, detail, items)?;
    }
    if unknown > 0 {
        let detail =
            format!("Translations left out: {unknown}. Their lines aren't in the scripts.");
        whole.report(ImportIssue::Loss, detail, items)?;
    }
    Ok(())
}

fn unreadable(error: &csv::Error) -> String {
    format!(
        "Recite can't read the rest of this string table: {error}. Fix the table, then import the \
         story again."
    )
}

/// A row in a table.
#[derive(Clone)]
struct Place {
    provenance: Provenance,
}

impl Place {
    fn new(source_id: &str, line: u64) -> Result<Self, ImportError> {
        let line = u32::try_from(line).map_err(|_| ImportError::PositionOverflow)?;
        let span = SourceSpan::point(source_id, SourcePosition::new(line, 1)?);
        Ok(Self {
            provenance: Provenance {
                file: source_id.to_owned(),
                location: Location::Text { span },
                record_key: line.to_string(),
            },
        })
    }

    fn report(
        &self,
        issue: ImportIssue,
        detail: String,
        items: &mut Vec<ImportItem>,
    ) -> Result<(), ImportError> {
        items.push(item(issue, self.provenance.clone(), "translation", detail)?);
        Ok(())
    }
}

/// The ID and display name of the speaker that a script calls `name`.
fn speaker<'s>(schema: &'s ProjectSchema, name: &str) -> Option<(&'s str, Option<&'s str>)> {
    schema
        .speakers
        .iter()
        .map(|(id, speaker)| (id.as_str(), speaker.display_name.as_deref()))
        .find(|(id, display_name)| display_name.unwrap_or(id) == name)
}
