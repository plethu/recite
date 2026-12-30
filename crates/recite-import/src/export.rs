//! Writes a Recite project as a project for another tool.
mod expression;
mod ink;
mod json;
mod languages;
mod metadata;
mod names;
mod pieces;
mod sink;
mod supplied;
mod twee;
mod walk;
mod yarn;

use std::collections::BTreeSet;

use recite_core::ast::{SourceFile, StatementKind};
use recite_core::diagnostic_contracts::{arguments, export as export_contracts};
use recite_core::po::PoDocument;
use recite_core::project::ProjectScene;
use recite_core::schema::ProjectSchema;
use recite_core::{DiagnosticRecord, DiagnosticSeverity, SourceSpan};
use serde::{Deserialize, Serialize};

use crate::{OriginalNames, OriginalNamesError, SourceFamily};
pub(crate) use ink::RESERVED as INK_NAMES;
use supplied::Supplied;
pub use supplied::{CallKind, ExportedCall, ExportedValue};
pub(crate) use twee::CREATOR as TWEE_CREATOR;
pub(crate) use yarn::{
    COMMANDS as YARN_COMMANDS, FUNCTIONS as YARN_FUNCTIONS, is_node_name as is_yarn_node_name,
    lock as yarn_lock,
};

/// What dialogue is taken to be written in when its project doesn't say.
pub const DEFAULT_LANGUAGE: &str = "en";

/// A tool a project can be exported to.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ExportFamily {
    Ink,
    /// The whole project, for tools with no format of their own here.
    Json,
    Twee,
    Yarn,
}

/// One source of the project, which has to compile.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct ExportSource<'a> {
    /// The project-relative path, which decides the exported file's.
    pub path: &'a str,
    pub source: &'a str,
}

impl<'a> ExportSource<'a> {
    #[must_use]
    pub const fn new(path: &'a str, source: &'a str) -> Self {
        Self { path, source }
    }
}

/// A catalogue of translations. The first with a translation of a line decides it.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct ExportCatalog<'a> {
    /// The project-relative path, which decides the exported file's.
    pub path: &'a str,
    pub document: &'a PoDocument,
}

impl<'a> ExportCatalog<'a> {
    #[must_use]
    pub const fn new(path: &'a str, document: &'a PoDocument) -> Self {
        Self { path, document }
    }
}

#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct ExportRequest<'a> {
    pub family: ExportFamily,
    /// What the project's own files are named after.
    pub name: &'a str,
    pub sources: &'a [ExportSource<'a>],
    pub schema: Option<&'a ProjectSchema>,
    /// The original names from an import.
    pub originals: Option<&'a OriginalNames>,
    /// The language the sources are written in, as a BCP 47 tag.
    pub language: &'a str,
    /// Where conversations start, in the project's order.
    pub scenes: &'a [ProjectScene],
    pub catalogs: &'a [ExportCatalog<'a>],
}

impl<'a> ExportRequest<'a> {
    /// A request with no schema, original names or scenes, for sources in English.
    #[must_use]
    pub const fn new(family: ExportFamily, name: &'a str, sources: &'a [ExportSource<'a>]) -> Self {
        Self {
            family,
            name,
            sources,
            schema: None,
            originals: None,
            language: DEFAULT_LANGUAGE,
            scenes: &[],
            catalogs: &[],
        }
    }

    fn originals(&self) -> Option<&'a OriginalNames> {
        let family = match self.family {
            ExportFamily::Ink => SourceFamily::Ink,
            // Its IDs are the ones its translations have.
            ExportFamily::Json => return None,
            ExportFamily::Twee => SourceFamily::Twee,
            ExportFamily::Yarn => SourceFamily::Yarn,
        };
        self.originals
            .filter(|originals| originals.family() == family)
    }

    /// The blocks that scenes start at, once each.
    fn starts(&self) -> Vec<&'a str> {
        let mut seen = BTreeSet::new();
        self.scenes
            .iter()
            .map(|scene| scene.block.as_str())
            .filter(|block| seen.insert(*block))
            .collect()
    }

    /// The block the project opens with, for a game that doesn't choose one.
    fn start<'s>(&self, sources: &'s [SourceFile]) -> Option<&'s str>
    where
        'a: 's,
    {
        if let [scene, ..] = self.scenes {
            return Some(&scene.block);
        }
        let blocks = || sources.iter().flat_map(|source| &source.blocks);
        blocks()
            .find(|block| block.is_default)
            .or(blocks().next())
            .map(|block| block.id.as_str())
    }

    /// The name the block was imported with, or its own.
    fn original_block<'b>(&self, block: &'b str) -> &'b str
    where
        'a: 'b,
    {
        self.originals().map_or(block, |names| names.block(block))
    }

    /// The ID the line or choice was imported with, or its own.
    fn original_id<'b>(&self, id: &'b str) -> &'b str
    where
        'a: 'b,
    {
        self.originals().map_or(id, |names| names.id(id))
    }
}

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ExportError {
    #[error("{path} has syntax errors")]
    Syntax { path: String },
    #[error("a line or choice has no ID: {0:?}")]
    MissingId(SourceSpan),
    #[error("a choice has no target: {0:?}")]
    MissingTarget(SourceSpan),
    #[error("the project has errors")]
    Invalid,
    #[error("the project's schema can't be written as a manifest")]
    Schema,
    #[error("invalid original names: {0}")]
    OriginalNames(#[from] OriginalNamesError),
    #[error("a table of translations can't be written")]
    Table(#[from] csv::Error),
    #[error(transparent)]
    Presentation(#[from] recite_core::DiagnosticPresentationError),
    #[error(transparent)]
    Record(#[from] recite_core::DiagnosticRecordError),
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[non_exhaustive]
pub struct ExportReport {
    pub files: Vec<ExportedFile>,
    /// What the tool calls the blocks a conversation can start at.
    pub starts: Vec<String>,
    /// The effects and conditions the game handles, for tools that call the game.
    pub calls: Vec<ExportedCall>,
    /// The values the game sets, for tools with variables.
    pub values: Vec<ExportedValue>,
    /// What the tool can't hold as it was, by file and then position.
    pub items: Vec<ExportItem>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[non_exhaustive]
pub struct ExportedFile {
    /// Relative to the exported project.
    pub path: String,
    pub contents: String,
    /// The sources it was written from, or none when it isn't dialogue or is a translation.
    pub origins: Vec<ExportOrigin>,
}

/// A Recite source and how much of it there was to export.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
#[serde(deny_unknown_fields)]
pub struct ExportOrigin {
    pub path: String,
    pub blocks: usize,
    pub lines: usize,
    pub choices: usize,
}

impl ExportedFile {
    const fn generated(path: String, contents: String) -> Self {
        Self {
            path,
            contents,
            origins: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ExportIssue {
    /// Written in another way, which plays or reads differently.
    Changed,
    LeftOut,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
#[serde(deny_unknown_fields)]
pub struct ExportItem {
    pub diagnostic: DiagnosticRecord,
    pub issue: ExportIssue,
}

/// Writes the project in the tool's format, in memory.
pub fn export(request: &ExportRequest<'_>) -> Result<ExportReport, ExportError> {
    let sources = request
        .sources
        .iter()
        .map(|source| {
            let lowered = recite_parser::lower_source_file(source.path, source.source);
            if lowered
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.severity == DiagnosticSeverity::Error)
            {
                return Err(ExportError::Syntax {
                    path: source.path.to_owned(),
                });
            }
            Ok(lowered.source_file)
        })
        .collect::<Result<Vec<SourceFile>, _>>()?;
    let exported = match request.family {
        ExportFamily::Ink => ink::write(request, &sources)?,
        ExportFamily::Json => json::write(request, &sources)?,
        ExportFamily::Twee => twee::write(request, &sources)?,
        ExportFamily::Yarn => yarn::write(request, &sources)?,
    };
    let mut findings = exported.findings;
    findings.sort_by(|a, b| (&a.span.file, a.span.start).cmp(&(&b.span.file, b.span.start)));
    let mut seen = BTreeSet::new();
    findings.retain(|Finding { span, detail, .. }| {
        seen.insert((span.file.clone(), span.start, detail.clone()))
    });
    let (calls, values) = exported.supplied.into_parts();
    Ok(ExportReport {
        files: exported.files,
        starts: exported.starts,
        calls,
        values,
        items: findings.into_iter().map(item).collect::<Result<_, _>>()?,
    })
}

struct Exported {
    files: Vec<ExportedFile>,
    starts: Vec<String>,
    supplied: Supplied,
    findings: Vec<Finding>,
}

/// Something the tool can't hold as it was.
struct Finding {
    issue: ExportIssue,
    span: SourceSpan,
    detail: String,
}

fn item(finding: Finding) -> Result<ExportItem, ExportError> {
    let Finding {
        issue,
        span,
        detail,
    } = finding;
    let contract = match issue {
        ExportIssue::Changed => &export_contracts::CHANGED,
        ExportIssue::LeftOut => &export_contracts::LEFT_OUT,
    };
    let diagnostic = contract
        .diagnostic(
            DiagnosticSeverity::Warning,
            detail.clone(),
            span,
            arguments::Detail { detail },
        )
        .record()?;
    Ok(ExportItem { diagnostic, issue })
}

fn json(value: &impl Serialize) -> String {
    let mut json = serde_json::to_string_pretty(value)
        .unwrap_or_else(|error| unreachable!("text, numbers and lists serialize: {error}"));
    json.push('\n');
    json
}

fn origin(source: &SourceFile) -> ExportOrigin {
    let mut origin = ExportOrigin {
        path: source.path.clone(),
        blocks: source.blocks.len(),
        ..ExportOrigin::default()
    };
    source.visit_statements_depth_first(&mut |statement| match statement.kind() {
        StatementKind::Line => origin.lines += 1,
        StatementKind::Choice => origin.choices += 1,
        _ => {}
    });
    origin
}

const SOURCE_FOLDER: &str = "src/";

/// Whether every source is in the folder that exported paths leave out.
fn has_source_folder(sources: &[SourceFile]) -> bool {
    sources
        .iter()
        .all(|source| source.path.starts_with(SOURCE_FOLDER))
}

fn exported_path(path: &str, strip: bool, extension: &str) -> String {
    let path = if strip {
        path.trim_prefix(SOURCE_FOLDER)
    } else {
        path
    };
    format!("{}{extension}", path.trim_suffix(".recite"))
}

/// A path at the project's root that no exported file has, whatever its case.
fn free_path(stem: &str, extension: &str, files: &[ExportedFile]) -> String {
    let mut path = format!("{stem}{extension}");
    while files
        .iter()
        .any(|file| file.path.eq_ignore_ascii_case(&path))
    {
        path.insert(0, '_');
    }
    path
}
