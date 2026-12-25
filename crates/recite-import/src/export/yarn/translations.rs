//! Translations as Yarn Spinner's string tables, one CSV file for each language.
use std::collections::BTreeMap;

use recite_core::SourceSpan;
use recite_core::po::speaker_context;
use serde::Serialize;
use sha2::{Digest, Sha256};

use super::plurals::{Categories, Doubt};
use super::table_text;
use super::text::{self, Place, Project};
use crate::export::languages::{Language, languages};
use crate::export::{ExportError, ExportIssue, ExportRequest, ExportedFile, Finding};

/// Every language's table, filled as the lines are written.
pub(super) struct Translations<'a> {
    tables: Vec<Table<'a>>,
}

struct Table<'a> {
    language: Language<'a>,
    /// How each of the language's catalogues picks a plural's text, by its path.
    categories: BTreeMap<&'a str, Categories>,
    /// For a line without a translation, which plays as written.
    source: Categories,
    /// Each is reported once.
    reported: Vec<Doubt>,
    rows: Vec<Row>,
}

/// The columns Yarn Spinner's own tables have.
#[derive(Serialize)]
struct Row {
    language: String,
    id: String,
    text: String,
    file: String,
    node: String,
    #[serde(rename = "lineNumber")]
    line_number: usize,
    lock: String,
    comment: &'static str,
}

#[derive(Clone, Copy)]
pub(super) struct Speaker<'a> {
    pub(super) id: &'a str,
    pub(super) display_name: Option<&'a str>,
}

impl Speaker<'_> {
    pub(super) fn prefix(self) -> String {
        text::speaker(self.display_name.unwrap_or(self.id))
    }
}

impl Table<'_> {
    /// What goes before a line by `speaker` in this language.
    fn prefix(&self, speaker: Speaker<'_>) -> String {
        let translated = speaker.display_name.and_then(|name| {
            let context = speaker_context(speaker.id);
            self.language
                .catalogs
                .iter()
                .find_map(|catalog| catalog.playable.get(&context, [name]))
                .and_then(|translation| translation.forms().first().copied())
        });
        translated.map_or_else(|| speaker.prefix(), text::speaker)
    }
}

/// A line or option as it was exported.
pub(super) struct Said<'a> {
    /// Its ID in Recite and in Yarn.
    pub(super) id: &'a str,
    pub(super) yarn_id: &'a str,
    pub(super) node: &'a str,
    /// Counted from the start of the file.
    pub(super) line_number: usize,
    pub(super) speaker: Option<Speaker<'a>>,
    pub(super) place: Place,
    /// The text and any plural text, as Recite has them.
    pub(super) source: &'a [&'a str],
    /// What a plural counts.
    pub(super) count: Option<&'a str>,
    /// The text as Yarn's source has it.
    pub(super) written: &'a str,
}

impl<'a> Translations<'a> {
    pub(super) fn new(request: &ExportRequest<'a>, findings: &mut Vec<Finding>) -> Self {
        let tables = languages(request, findings)
            .into_iter()
            .map(|language| Table {
                source: Categories::of_source(&language.tag),
                categories: language
                    .catalogs
                    .iter()
                    .map(|catalog| {
                        let categories = match &catalog.rule {
                            Some(rule) => Categories::new(&language.tag, rule),
                            None => Categories::of_source(&language.tag),
                        };
                        (catalog.path, categories)
                    })
                    .collect(),
                language,
                reported: Vec::new(),
                rows: Vec::new(),
            })
            .collect();
        Self { tables }
    }

    /// Adds a line to every table, as written where it has no translation.
    pub(super) fn add(
        &mut self,
        said: &Said<'_>,
        span: &SourceSpan,
        project: &mut impl Project,
        findings: &mut Vec<Finding>,
    ) {
        if self.tables.is_empty() {
            return;
        }
        let expressions = table_text::expressions(said.written);
        let mut next = 0..;
        let original = table_text::in_table(said.written, |_| next.next()).unwrap_or_default();
        let lock = lock(&original);
        let number = |expression: &str| expressions.iter().position(|known| *known == expression);
        for table in &mut self.tables {
            let prefix = said
                .speaker
                .map_or_else(String::new, |speaker| table.prefix(speaker));
            let mut translations = table.language.translations(said.id, said.source);
            let translated = translations.find_map(|translation| {
                let categories = &table.categories[translation.catalog.path];
                let (written, losses) = write(said, translation.forms, categories, &mut *project);
                let written = format!("{prefix}{written}");
                let mut report = |issue, detail| {
                    findings.push(Finding {
                        issue,
                        span: translation.span.clone(),
                        detail,
                    });
                };
                for loss in losses {
                    report(ExportIssue::Changed, loss.kind.detail().to_owned());
                }
                if said.count.is_some()
                    && let Some(doubt) = categories.doubt
                    && !table.reported.contains(&doubt)
                {
                    table.reported.push(doubt);
                    report(ExportIssue::Changed, doubt.detail(&table.language.tag));
                }
                if let Some(detail) = table_text::mistaken_number(&written, expressions.len()) {
                    report(ExportIssue::Changed, detail);
                }
                let text = table_text::in_table(&written, number);
                if text.is_none() {
                    report(
                        ExportIssue::LeftOut,
                        "This translation has a placeholder its line doesn't.".to_owned(),
                    );
                }
                text
            });
            let text = translated.unwrap_or_else(|| {
                if said.count.is_some()
                    && let Some(doubt) = table.source.doubt
                    && !table.reported.contains(&doubt)
                {
                    table.reported.push(doubt);
                    findings.push(Finding {
                        issue: ExportIssue::Changed,
                        span: span.clone(),
                        detail: doubt.detail(&table.language.tag),
                    });
                }
                let (written, _) = write(said, said.source, &table.source, &mut *project);
                table_text::in_table(&format!("{prefix}{written}"), number)
                    .unwrap_or_else(|| original.clone())
            });
            table.rows.push(Row {
                language: table.language.tag.clone(),
                id: format!("line:{}", said.yarn_id),
                text,
                file: String::new(),
                node: said.node.to_owned(),
                line_number: said.line_number,
                lock: lock.clone(),
                comment: "",
            });
        }
    }

    /// Names the file that the lines added since the last call are in.
    pub(super) fn finish_file(&mut self, path: &str) {
        for table in &mut self.tables {
            for row in table.rows.iter_mut().rev() {
                if !row.file.is_empty() {
                    break;
                }
                path.clone_into(&mut row.file);
            }
        }
    }

    /// The tables' files, and each one's path by language.
    pub(super) fn finish(
        self,
    ) -> Result<(Vec<ExportedFile>, BTreeMap<String, String>), ExportError> {
        let mut files = Vec::new();
        let mut paths = BTreeMap::new();
        for table in self.tables {
            let Some(catalog) = table.language.catalogs.first() else {
                continue;
            };
            let path = format!("{}.csv", catalog.path.trim_suffix(".po"));
            let mut writer = csv::Writer::from_writer(Vec::new());
            for row in &table.rows {
                writer.serialize(row)?;
            }
            let contents = writer
                .into_inner()
                .map_err(|error| ExportError::Table(error.into_error().into()))?;
            paths.insert(table.language.tag, path.clone());
            files.push(ExportedFile::generated(
                path,
                String::from_utf8_lossy(&contents).into_owned(),
            ));
        }
        Ok((files, paths))
    }
}

/// The start of a line's hash, which tells Yarn Spinner's editor tools when a translation is out of
/// date.
fn lock(text: &str) -> String {
    let [a, b, c, d, ..] = Sha256::digest(text).0;
    format!("{:08x}", u32::from_be_bytes([a, b, c, d]))
}

/// A line's texts as Yarn's source would have them, without the speaker.
fn write(
    said: &Said<'_>,
    forms: &[&str],
    categories: &Categories,
    project: &mut impl Project,
) -> (String, Vec<text::Loss>) {
    match said.count {
        Some(count) => {
            let plural = text::plural(count, forms, categories, said.place, project);
            (plural.text, plural.losses.into_iter().flatten().collect())
        }
        None => {
            let written = text::line(forms.first().unwrap_or(&""), said.place, project);
            (written.text, written.losses)
        }
    }
}
