//! Reads Yarn Spinner's `.yarn` files.
mod branches;
mod expression;
mod layout;
mod lower;
mod reader;
mod scan;
mod speakers;
mod speech;
mod syntax;
mod tags;
mod text;
mod units;
mod values;
mod variables;

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use recite_core::ast::InterpolationType;
use recite_core::schema::ProjectSchema;
use recite_core::{SourcePosition, SourceSpan};

use crate::diagnostics::{ImportIssue, item};
use crate::dialogue::{BlockRecord, File, Origin, source};
use crate::ids::ImportedIds;
use crate::names::{BlockNames, FileIndex};
use crate::{
    ImportError, ImportItem, ImportReport, ImportRequest, Location, Provenance, SourceFamily,
    validate,
};
use lower::{Lowered, Place};
use speakers::Speakers;
use syntax::{Node, Script, SourceLine, Statement, StatementKind};
use text::Tags;
use variables::Names;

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

fn provenance(source_id: &str, at: SourceLine<'_>) -> Result<Provenance, ImportError> {
    let line = u32::try_from(at.line_number).map_err(|_| ImportError::PositionOverflow)?;
    let end =
        u32::try_from(at.text.chars().count() + 1).map_err(|_| ImportError::PositionOverflow)?;
    Ok(Provenance {
        file: source_id.to_owned(),
        location: Location::Text {
            span: SourceSpan::new(
                source_id,
                SourcePosition::new(line, 1)?,
                Some(SourcePosition::new(line, end)?),
            ),
        },
        record_key: line.to_string(),
    })
}

/// What the nodes of a project share.
struct Project<'a> {
    schema: Option<&'a ProjectSchema>,
    tags: Tags<'a>,
    /// The type of each variable that isn't text.
    variable_types: BTreeMap<String, InterpolationType>,
    variables: Names,
    blocks: BlockNames,
    speakers: Speakers,
    ids: ImportedIds,
    /// The `#line:` IDs so far.
    line_ids: BTreeSet<String>,
}

pub(crate) fn read(request: &ImportRequest<'_>) -> Result<ImportReport, ImportError> {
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
    let mut importer = Importer {
        request,
        project: Project {
            schema: request.schema,
            tags: Tags::new(request.schema),
            variable_types: variables::types(&scripts),
            variables: Names::default(),
            blocks: BlockNames::new(request.files, &titles),
            speakers: Speakers::default(),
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
            Provenance {
                file: request
                    .files
                    .first()
                    .map_or("", |file| file.source_id)
                    .to_owned(),
                location: Location::Document,
                record_key: "mapping".to_owned(),
            },
            "mapping",
            "Field mappings apply only to JSON/CSV.",
        )?);
    }
    let mut files = Vec::with_capacity(scripts.len());
    for (index, script) in scripts.iter().enumerate() {
        files.push(importer.file(FileIndex::new(index), script)?);
    }
    mark_default(&mut files);
    let homes = source::homes(&files);
    let mut generated = files
        .iter()
        .zip(request.files)
        // A file that only declares variables has nothing to say in Recite.
        .filter(|(file, _)| files.len() == 1 || !file.blocks.is_empty())
        .map(|(file, input)| {
            source::Writer::new(
                input.source_id,
                request.indent,
                &homes,
                request.schema.is_some(),
            )
            .file(file, "")
        })
        .collect::<Vec<_>>();
    match generated.first_mut() {
        Some(first) => first.items = importer.items,
        None => return validate::nothing(SourceFamily::Yarn, importer.items),
    }
    validate::report(SourceFamily::Yarn, request.schema, generated)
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

impl Importer<'_, '_> {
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
            provenance(source_id, problem.at)?,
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
        for node in &script.nodes {
            if node.title.is_empty() || !titles.insert(node.title) {
                let detail = if node.title.is_empty() {
                    "This node's title is empty.".to_owned()
                } else {
                    format!("Another node is called `{}`.", node.title)
                };
                let problem = Problem::new(node.at, detail);
                self.report(ImportIssue::Invalid, index, "block", &problem)?;
                continue;
            }
            blocks.extend(self.node(index, node)?);
        }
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
        node: &Node<'_>,
    ) -> Result<Vec<BlockRecord<'static>>, ImportError> {
        let place = Place {
            file,
            source_id: self.request.files[file.get()].source_id,
        };
        let Lowered {
            blocks,
            problems,
            losses,
            changes,
        } = lower::node(&mut self.project, place, node)?;
        let mut problems = node.problems.iter().chain(&problems).collect::<Vec<_>>();
        if problems.is_empty() {
            for loss in losses {
                self.report(ImportIssue::Loss, file, "node", &loss)?;
            }
            for change in changes {
                if self.reported.insert(change.detail.clone()) {
                    self.report(ImportIssue::Loss, file, "node", &change)?;
                }
            }
            let is_left_out = node.only_declares() && !self.targets.contains(node.title);
            return Ok(if is_left_out { Vec::new() } else { blocks });
        }
        let is_needed = node.title == START || self.targets.contains(node.title);
        let mut detail = format!(
            "`{}` isn't imported, because part of it can't be written in Recite.",
            node.title
        );
        if is_needed {
            detail.push_str(" Its block is empty for now.");
        }
        let whole = Problem::new(node.at, detail);
        self.report(ImportIssue::Unsupported, file, "block", &whole)?;
        problems.sort_by_key(|problem| problem.at.line_number);
        for problem in problems {
            self.report(ImportIssue::Unsupported, file, "held_back", problem)?;
        }
        if !is_needed {
            return Ok(Vec::new());
        }
        let id = self.project.blocks.local(file, node.title);
        Ok(vec![lower::empty(id, place, node)?])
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
