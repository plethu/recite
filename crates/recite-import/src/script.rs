//! Converts scripts from other dialogue tools, once each is read by a parser of its own.
mod branches;
pub(crate) mod expression;
mod groups;
mod labels;
mod lower;
mod schema;
mod speakers;
mod speech;
mod state;
mod statement;
pub(crate) mod syntax;
pub(crate) mod text;
mod todo;
mod tool;
pub(crate) mod unconverted;
mod values;
pub(crate) mod variables;
pub(crate) mod wording;

use std::borrow::Cow;
use std::collections::BTreeSet;

use recite_core::schema::{ProjectSchema, export_schema_manifest_json};
use recite_core::{SourcePosition, SourceSpan};

use crate::diagnostics::{ImportIssue, item};
use crate::dialogue::{BlockRecord, File, source};
use crate::ids::ImportedIds;
use crate::names::{BlockNames, FileIndex};
use crate::{
    ExportError, ImportError, ImportItem, ImportReport, ImportRequest, Location, Provenance,
    validate,
};
use groups::Groups;
use lower::{Lowered, Place};
use schema::Known;
use speakers::Speakers;
use state::State;
use syntax::{Node, Problem, Script, SourceLine, Statement, StatementKind};
use text::Tags;
pub(crate) use tool::{Spoken, Tool};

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
    tool: &'static Tool,
    schema: Option<&'a ProjectSchema>,
    /// The schema that says what type each value has.
    types: Option<&'a ProjectSchema>,
    writes_game_code: bool,
    state: State,
    blocks: BlockNames,
    speakers: Speakers,
    ids: ImportedIds,
    /// The scripts' own IDs so far.
    line_ids: BTreeSet<String>,
}

pub(crate) fn read(
    request: &ImportRequest<'_>,
    tool: &'static Tool,
) -> Result<ImportReport, ImportError> {
    if let Some(schema) = request.schema {
        return dialogue(request, tool, Known::Given(schema))?.report(request, Some(schema));
    }
    let problem = match schema::infer(&dialogue(request, tool, Known::Nothing)?) {
        Ok(schema) => {
            // Now that each value's type is known, it can be read as that type.
            let dialogue = dialogue(request, tool, Known::Inferred(&schema))?;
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
        Err(conflict) => schema::conflict(request, tool, &conflict)?,
    };
    // The dialogue can still be fine without a schema.
    let mut plain = dialogue(request, tool, Known::Nothing)?.report(request, None)?;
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
    tool: &'static Tool,
    known: Known<'r>,
) -> Result<Dialogue<'r>, ImportError> {
    let scripts = (tool.parse)(request.files, &Tags::new(known.given()));
    let targets = targets(&scripts);
    let is_block = |node: &Node<'_>| !node.only_declares() || targets.contains(&node.title);
    let titles = scripts
        .iter()
        .map(|script| {
            let mut titles = Vec::with_capacity(script.nodes.len());
            for node in script.nodes.iter().filter(|node| is_block(node)) {
                titles.push(node.title.to_string());
                Statement::visit(&node.body, &mut |statement| {
                    if let StatementKind::Label(title) = &statement.kind {
                        titles.push(title.to_string());
                    }
                });
            }
            titles
        })
        .collect::<Vec<_>>();
    let mut importer = Importer {
        request,
        project: Project {
            tool,
            schema: known.given(),
            types: known.any(),
            writes_game_code: request.writes_game_code && known.any().is_some(),
            state: State::new(tool, &scripts),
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
    let Importer { project, items, .. } = importer;
    mark_default(&mut files, start(&scripts, &project.blocks).as_deref());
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
        let family = self.project.tool.family;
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
            return validate::nothing(family, self.items);
        };
        first.items = self.items;
        let mut report = validate::report(family, schema, generated)?;
        report.variables = self.project.state.variables(&self.files);
        Ok(report)
    }
}

/// Every title that a node jumps to.
fn targets<'a>(scripts: &[Script<'a>]) -> BTreeSet<Cow<'a, str>> {
    let mut targets = BTreeSet::new();
    for node in scripts.iter().flat_map(|script| &script.nodes) {
        Statement::visit(&node.body, &mut |statement| {
            if let StatementKind::Jump(target) = &statement.kind {
                targets.insert(target.clone());
            }
        });
    }
    targets
}

use crate::{MigrationFinding, MigrationFindingKind};

struct Importer<'r, 'a> {
    request: &'r ImportRequest<'a>,
    project: Project<'r>,
    targets: BTreeSet<Cow<'r, str>>,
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
            problem.advice.detail.clone(),
        )?);
        Ok(())
    }

    fn migration_finding(
        &mut self,
        file: FileIndex,
        kind: MigrationFindingKind,
        problem: &Problem<'_>,
    ) -> Result<(), ImportError> {
        let mut finding = item(
            ImportIssue::Unsupported,
            provenance(self.place(file).source_id, &[problem.at])?,
            kind.construct(),
            problem.advice.detail.clone(),
        )?;
        finding.migration_finding = Some(MigrationFinding {
            kind,
            remedy: problem.advice.remedy,
            choice_remedy: problem.choice_remedy,
        });
        self.items.push(finding);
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
        for loss in &script.losses {
            self.report(ImportIssue::Loss, index, "node", loss)?;
        }
        let mut blocks = Vec::with_capacity(script.nodes.len());
        let mut titles = BTreeSet::new();
        let mut groups = Groups::new(script);
        for node in &script.nodes {
            let detail = if node.title.is_empty() {
                format!("This {}'s title is empty.", self.project.tool.node)
            } else if groups.has(node) {
                let place = self.place(index);
                groups.add(self, place, node, &mut blocks)?;
                continue;
            } else if titles.insert(&node.title) {
                let id = self.project.blocks.local(index, &node.title);
                blocks.extend(self.node(index, id, node)?);
                continue;
            } else {
                format!(
                    "Another {} is called `{}`.",
                    self.project.tool.node, node.title
                )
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
                self.migration_finding(file, MigrationFindingKind::Unread, problem)?;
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
            self.migration_finding(file, MigrationFindingKind::HeldBack, &problem)?;
        }
        for loss in losses {
            self.report(ImportIssue::Loss, file, "node", &loss)?;
        }
        for change in changes {
            if self.reported.insert(change.advice.detail.clone()) {
                self.report(ImportIssue::Loss, file, "node", &change)?;
            }
        }
        let is_left_out = node.only_declares() && !self.targets.contains(&node.title);
        Ok(if is_left_out { Vec::new() } else { blocks })
    }
}

/// The block that a script says the project starts at.
fn start(scripts: &[Script<'_>], blocks: &BlockNames) -> Option<String> {
    let (index, title) = scripts
        .iter()
        .enumerate()
        .find_map(|(index, script)| Some((index, script.start.as_ref()?)))?;
    blocks.resolve(FileIndex::new(index), title).ok()?
}

/// Marks the block that the project starts at: `start`, or the first.
fn mark_default(files: &mut [File<'_>], start: Option<&str>) {
    let blocks = || files.iter().map(|file| file.blocks.iter());
    let is_start = |block: &BlockRecord<'_>| Some(&*block.id) == start;
    let known = blocks().flatten().position(is_start).unwrap_or_default();
    let mut blocks = files.iter_mut().flat_map(|file| &mut file.blocks);
    if let Some(block) = blocks.nth(known) {
        block.default = true;
    }
}
