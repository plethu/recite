//! Reads Yarn Spinner's `.yarn` files.
mod body;
mod branches;
mod content;
mod expression;
mod groups;
mod layout;
mod lower;
mod reader;
mod scan;
mod schema;
mod speakers;
mod speech;
mod state;
mod statement;
mod syntax;
mod tags;
mod text;
mod todo;
mod token;
pub(crate) mod unconverted;
mod units;
mod values;
mod variables;

use std::borrow::Cow;
use std::collections::BTreeSet;

use recite_core::schema::{ProjectSchema, export_schema_manifest_json};
use recite_core::{SourcePosition, SourceSpan};

use crate::diagnostics::{ImportIssue, item};
use crate::dialogue::{BlockRecord, File, Origin, source};
use crate::ids::ImportedIds;
use crate::names::{BlockNames, FileIndex};
use crate::{
    ExportError, ImportError, ImportItem, ImportReport, ImportRequest, Location, Provenance,
    SourceFamily, validate,
};
use groups::Groups;
use lower::{Lowered, Place};
use schema::Known;
use speakers::Speakers;
use state::State;
use syntax::{Node, Script, SourceLine, Statement, StatementKind};
use text::Tags;

/// How deep options, branches and conditions can go. Recite's own parser follows them with the
/// stack.
const MAX_NESTING: usize = 64;

/// The node Yarn Spinner starts at unless told otherwise.
const START: &str = "Start";

/// Something to report about a line.
#[derive(Debug)]
struct Problem<'a> {
    at: SourceLine<'a>,
    detail: Cow<'static, str>,
}

impl<'a> Problem<'a> {
    fn new(at: SourceLine<'a>, detail: impl Into<Cow<'static, str>>) -> Self {
        Self {
            at,
            detail: detail.into(),
        }
    }
}

/// Where `lines` are, which follow each other.
fn provenance(source_id: &str, lines: &[SourceLine<'_>]) -> Result<Provenance, ImportError> {
    let (Some(first), Some(last)) = (lines.first(), lines.last()) else {
        return Err(ImportError::PositionOverflow);
    };
    let position = |line: &SourceLine<'_>, column: usize| {
        let line = u32::try_from(line.line_number).map_err(|_| ImportError::PositionOverflow)?;
        let column = u32::try_from(column).map_err(|_| ImportError::PositionOverflow)?;
        Ok::<_, ImportError>(SourcePosition::new(line, column)?)
    };
    let end = position(last, last.text.chars().count() + 1)?;
    let span = SourceSpan::new(source_id, position(first, 1)?, Some(end));
    Ok(Provenance {
        file: source_id.to_owned(),
        location: Location::Text { span },
        record_key: first.line_number.to_string(),
    })
}

/// What the nodes of a project share.
struct Project<'a> {
    schema: Option<&'a ProjectSchema>,
    /// The schema that says what type each value has.
    types: Option<&'a ProjectSchema>,
    writes_game_code: bool,
    tags: Tags<'a>,
    state: State,
    blocks: BlockNames,
    speakers: Speakers,
    ids: ImportedIds,
    /// The `#line:` IDs so far.
    line_ids: BTreeSet<String>,
}

pub(crate) fn read(request: &ImportRequest<'_>) -> Result<ImportReport, ImportError> {
    if let Some(schema) = request.schema {
        return dialogue(request, Known::Given(schema))?.report(request, Some(schema));
    }
    let problem = match schema::infer(&dialogue(request, Known::Nothing)?) {
        Ok(schema) => {
            // Now that each value's type is known, it can be read as that type.
            let dialogue = dialogue(request, Known::Inferred(&schema))?;
            let mut report = dialogue.report(request, Some(&schema))?;
            if report.files.is_empty() {
                return Ok(report);
            }
            let Some(problem) = report.native_diagnostics.first() else {
                let manifest = export_schema_manifest_json(&schema);
                report.schema = Some(manifest.map_err(|_| ExportError::Schema)?);
                return Ok(report);
            };
            let reason = problem.compatibility_message().unwrap_or_default();
            let detail = format!("The project has no schema. {reason}");
            item(
                ImportIssue::Loss,
                whole(request, "schema"),
                "schema",
                detail,
            )?
        }
        Err(conflict) => schema::conflict(request, &conflict)?,
    };
    // The dialogue can still be fine without a schema.
    let mut plain = dialogue(request, Known::Nothing)?.report(request, None)?;
    if plain.native_diagnostics.is_empty() {
        plain.items.push(problem);
        plain.status = validate::status(!plain.files.is_empty(), &plain.items);
    }
    Ok(plain)
}

/// The first file, for what isn't about one line.
fn whole(request: &ImportRequest<'_>, record_key: &str) -> Provenance {
    let first = request.files.first();
    Provenance {
        file: first.map_or("", |file| file.source_id).to_owned(),
        location: Location::Document,
        record_key: record_key.to_owned(),
    }
}

/// A project's scripts as Recite dialogue.
struct Dialogue<'a> {
    project: Project<'a>,
    files: Vec<File<'static>>,
    items: Vec<ImportItem>,
}

fn dialogue<'r>(
    request: &'r ImportRequest<'_>,
    known: Known<'r>,
) -> Result<Dialogue<'r>, ImportError> {
    let scripts = request
        .files
        .iter()
        .map(|file| reader::parse(file.source))
        .collect::<Vec<_>>();
    let targets = targets(&scripts);
    let is_block = |node: &Node<'_>| !node.only_declares() || targets.contains(node.title);
    let titles = scripts
        .iter()
        .map(|script| {
            script
                .nodes
                .iter()
                .filter(|node| is_block(node))
                .map(|node| node.title.to_owned())
                .collect()
        })
        .collect::<Vec<_>>();
    let tags = Tags::new(known.given());
    let mut importer = Importer {
        request,
        project: Project {
            schema: known.given(),
            types: known.any(),
            writes_game_code: request.writes_game_code && known.any().is_some(),
            state: State::new(&scripts, &tags),
            tags,
            blocks: BlockNames::new(request.files, &titles),
            speakers: Speakers::new(matches!(known, Known::Inferred(_))),
            ids: ImportedIds::default(),
            line_ids: BTreeSet::new(),
        },
        targets,
        items: Vec::new(),
        reported: BTreeSet::new(),
    };
    if request.mapping.is_some() {
        importer.items.push(item(
            ImportIssue::Invalid,
            whole(request, "mapping"),
            "mapping",
            "Field mappings apply only to JSON/CSV.",
        )?);
    }
    let mut files = Vec::with_capacity(scripts.len());
    for (index, script) in scripts.iter().enumerate() {
        files.push(importer.file(FileIndex::new(index), script)?);
    }
    mark_default(&mut files);
    let Importer { project, items, .. } = importer;
    Ok(Dialogue {
        project,
        files,
        items,
    })
}

impl Dialogue<'_> {
    fn report(
        mut self,
        request: &ImportRequest<'_>,
        schema: Option<&ProjectSchema>,
    ) -> Result<ImportReport, ImportError> {
        let homes = source::homes(&self.files);
        let mut generated = self
            .files
            .iter()
            .zip(request.files)
            // A file that only declares variables has nothing to say in Recite.
            .filter(|(file, _)| self.files.len() == 1 || !file.blocks.is_empty())
            .map(|(file, input)| {
                source::Writer::new(input.source_id, request.indent, &homes, schema.is_some())
                    .file(file, "")
            })
            .collect::<Vec<_>>();
        let Some(first) = generated.first_mut() else {
            return validate::nothing(SourceFamily::Yarn, self.items);
        };
        first.items = self.items;
        let mut report = validate::report(SourceFamily::Yarn, schema, generated)?;
        report.variables = self.project.state.variables(&self.files);
        Ok(report)
    }
}

/// Every title that a node jumps to.
fn targets<'a>(scripts: &[Script<'a>]) -> BTreeSet<&'a str> {
    let mut targets = BTreeSet::new();
    for node in scripts.iter().flat_map(|script| &script.nodes) {
        Statement::visit(&node.body, &mut |statement| {
            if let StatementKind::Jump(target) = statement.kind {
                targets.insert(target);
            }
        });
    }
    targets
}

struct Importer<'r, 'a> {
    request: &'r ImportRequest<'a>,
    project: Project<'r>,
    targets: BTreeSet<&'r str>,
    items: Vec<ImportItem>,
    /// Changes of name, which are only reported once.
    reported: BTreeSet<Cow<'static, str>>,
}

impl<'r> Importer<'r, '_> {
    fn place(&self, file: FileIndex) -> Place<'r> {
        Place {
            file,
            source_id: self.request.files[file.get()].source_id,
        }
    }

    fn report(
        &mut self,
        issue: ImportIssue,
        file: FileIndex,
        construct: &str,
        problem: &Problem<'_>,
    ) -> Result<(), ImportError> {
        let source_id = self.request.files[file.get()].source_id;
        self.items.push(item(
            issue,
            provenance(source_id, &[problem.at])?,
            construct,
            problem.detail.clone(),
        )?);
        Ok(())
    }

    fn file(
        &mut self,
        index: FileIndex,
        script: &Script<'_>,
    ) -> Result<File<'static>, ImportError> {
        for problem in &script.broken {
            self.report(ImportIssue::Invalid, index, "node", problem)?;
        }
        let mut blocks = Vec::with_capacity(script.nodes.len());
        let mut titles = BTreeSet::new();
        let mut groups = Groups::new(script);
        for node in &script.nodes {
            let detail = if node.title.is_empty() {
                "This node's title is empty.".to_owned()
            } else if groups.has(node) {
                let place = self.place(index);
                groups.add(self, place, node, &mut blocks)?;
                continue;
            } else if titles.insert(node.title) {
                let id = self.project.blocks.local(index, node.title);
                blocks.extend(self.node(index, id, node)?);
                continue;
            } else {
                format!("Another node is called `{}`.", node.title)
            };
            let problem = Problem::new(node.at, detail);
            self.report(ImportIssue::Invalid, index, "block", &problem)?;
        }
        groups.finish(&mut blocks);
        Ok(File {
            path: self.request.files[index.get()]
                .recite_path
                .to_owned()
                .into(),
            comments: script
                .comments
                .iter()
                .map(|comment| Cow::Owned((*comment).to_owned()))
                .collect(),
            blocks,
        })
    }

    fn node(
        &mut self,
        file: FileIndex,
        id: String,
        node: &Node<'_>,
    ) -> Result<Vec<BlockRecord<'static>>, ImportError> {
        let place = self.place(file);
        if !node.problems.is_empty() {
            for problem in &node.problems {
                self.report(ImportIssue::Unsupported, file, "unread", problem)?;
            }
            return Ok(vec![lower::unread(id, place, node)?]);
        }
        let Lowered {
            blocks,
            mut problems,
            losses,
            changes,
        } = lower::node(&mut self.project, place, id, node)?;
        problems.sort_by_key(|problem| problem.at.line_number);
        for problem in problems {
            self.report(ImportIssue::Unsupported, file, "held_back", &problem)?;
        }
        for loss in losses {
            self.report(ImportIssue::Loss, file, "node", &loss)?;
        }
        for change in changes {
            if self.reported.insert(change.detail.clone()) {
                self.report(ImportIssue::Loss, file, "node", &change)?;
            }
        }
        let is_left_out = node.only_declares() && !self.targets.contains(node.title);
        Ok(if is_left_out { Vec::new() } else { blocks })
    }
}

/// Marks the block that the project starts at: the first file's [`START`], or its first.
fn mark_default(files: &mut [File<'_>]) {
    let is_start = |origin: &Origin| matches!(origin, Origin::Text { original_id: Some(title), .. } if title == START);
    let Some(file) = files.iter_mut().find(|file| !file.blocks.is_empty()) else {
        return;
    };
    let start = file
        .blocks
        .iter()
        .position(|block| is_start(&block.origin))
        .unwrap_or_default();
    file.blocks[start].default = true;
}
