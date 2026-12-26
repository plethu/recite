//! `block rename`: renaming a block, a beat of a scene, with every divert that reaches it.
//!
//! The authoring kernel plans the rename exactly as the language server's rename does, so the CLI
//! rewrites the header and the diverts, and refuses a name that's taken, without touching prose
//! that happens to contain the old name. It also renames the block where the project's manifest
//! and runtime fixtures name it.

use std::io::Write;
use std::path::{Path, PathBuf};

use recite_compiler::authoring::{
    AuthoringEditError, AuthoringKernel, AuthoringRequest, AuthoringSnapshot, BlockFile,
    BlockFileKind, BlockFileRefusal, CancellationToken, QueryResult, SymbolIdentity,
    SymbolLocation,
};
use recite_config::ProjectDiscoveryReport;
use recite_core::Diagnostic;

use crate::args::{BlockCommand, RenameBlockArgs};
use crate::commands::edit_project::EditProject;
use crate::diagnostics::report_diagnostics;
use crate::error::{BlockRenameError, CliError};
use crate::fs::write_staged;
use crate::i18n::{Messages, MsgId};
use recite_ui::UiArg;

/// A completed rename and the files it rewrote.
pub(crate) struct Renamed {
    pub(crate) from: String,
    pub(crate) to: String,
    pub(crate) edited: Vec<PathBuf>,
}

/// What a rename request came to: done, or refused over the project's own diagnostics, which an
/// author has to resolve first.
pub(crate) enum RenameOutcome {
    Renamed(Renamed),
    Diagnostics(Vec<Diagnostic>),
}

pub(crate) fn run(
    command: BlockCommand,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    let BlockCommand::Rename(args) = command;
    match rename(&args)? {
        RenameOutcome::Renamed(renamed) => {
            writeln!(
                stderr,
                "{}",
                messages.format(
                    MsgId::CliBlockRenamed,
                    [
                        ("from", UiArg::from(renamed.from)),
                        ("to", UiArg::from(renamed.to)),
                        ("count", UiArg::from(renamed.edited.len())),
                    ]
                )
            )?;
            Ok(())
        }
        RenameOutcome::Diagnostics(diagnostics) => {
            report_diagnostics(stderr, messages, diagnostics.iter())?;
            Err(CliError::Diagnostics)
        }
    }
}

/// Renames the block `args` names, writing every file the rename changes.
pub(crate) fn rename(args: &RenameBlockArgs) -> Result<RenameOutcome, CliError> {
    let project = EditProject::load(&args.paths, &[])?;
    let mut kernel = AuthoringKernel::with_unavailable_schema();
    let generation = kernel.snapshot().generation();
    kernel
        .apply(AuthoringRequest::new(
            generation,
            project.saved(&project.sources),
            [],
        ))
        .map_err(|_| CliError::Diagnostics)?;
    let snapshot = kernel.snapshot();
    let declaration = declaration(&project, snapshot, &args.block)?;
    let SymbolIdentity::Block(from) = declaration.identity() else {
        unreachable!("block declarations have block identities");
    };
    let plan = match snapshot.plan_rename_block(
        declaration.document(),
        declaration.span().start,
        &args.new_name,
    ) {
        Ok(plan) => plan,
        Err(error) => {
            return match refusal(&project, error, from.as_str()) {
                Some(refusal) => Err(CliError::BlockRename(refusal)),
                None => Ok(RenameOutcome::Diagnostics(
                    snapshot.diagnostics().iter().cloned().collect(),
                )),
            };
        }
    };
    let named_in = project
        .report
        .as_ref()
        .map_or(Ok(Vec::new()), block_files)?;
    let renames = plan
        .rename_in_block_files(&snapshot.query(&CancellationToken::new()), named_in)
        .map_err(|refusal| {
            CliError::BlockRename(match refusal {
                BlockFileRefusal::Shared { files } => BlockRenameError::Shared {
                    block: from.to_string(),
                    files: files
                        .iter()
                        .map(|path| crate::fs::display_path(path))
                        .collect(),
                },
                BlockFileRefusal::Taken { file } => BlockRenameError::Taken {
                    block: args.new_name.clone(),
                    file: crate::fs::display_path(&file),
                },
            })
        })?;
    let mut edited = Vec::new();
    for (key, text) in plan.apply(snapshot).map_err(|_| CliError::Diagnostics)? {
        if let Some(path) = project.path(&key) {
            write_staged(path, &text)?;
            edited.push(path.to_owned());
        }
    }
    for rename in renames {
        write_staged(&rename.file, &rename.renamed())?;
        edited.push(rename.file);
    }
    Ok(RenameOutcome::Renamed(Renamed {
        from: from.to_string(),
        to: args.new_name.clone(),
        edited,
    }))
}

/// The project's manifest and fixtures. Coverage requirement files passed with `--require` aren't
/// part of the project, so they aren't found.
fn block_files(report: &ProjectDiscoveryReport) -> Result<Vec<BlockFile<PathBuf>>, CliError> {
    let read = |path: &Path, kind| {
        recite_core::read_text(path)
            .map(|text| BlockFile {
                file: path.to_owned(),
                kind,
                text: text.into(),
            })
            .map_err(|source| CliError::Read {
                path: path.to_owned(),
                source,
            })
    };
    let manifest = report.manifest();
    let mut files = vec![read(manifest.manifest_path(), BlockFileKind::Manifest)?];
    for fixture in manifest.find_fixtures()? {
        files.push(read(fixture.path(), BlockFileKind::Fixture)?);
    }
    Ok(files)
}

/// The one declaration `spelled` names: `NAME`, or `FILE::NAME` to pick among files that each
/// define `NAME`, as a divert writes it.
fn declaration(
    project: &EditProject,
    snapshot: &AuthoringSnapshot,
    spelled: &str,
) -> Result<SymbolLocation, CliError> {
    let (file, name) = match spelled.rsplit_once("::") {
        Some((file, name)) => (Some(file), name),
        None => (None, spelled),
    };
    // The planner refuses an incomplete project itself, so recoverable declarations suffice here.
    let declarations = match snapshot.project_block_symbols() {
        QueryResult::Ready(declarations)
        | QueryResult::Partial {
            value: declarations,
            ..
        } => declarations,
        _ => Vec::new(),
    };
    let file = file.map(std::fs::canonicalize).transpose().ok().flatten();
    let mut matching = declarations
        .into_iter()
        .filter(|declaration| {
            matches!(declaration.identity(), SymbolIdentity::Block(id) if id.as_str() == name)
        })
        .filter(|declaration| {
            file.as_ref()
                .is_none_or(|file| project.path(declaration.document()) == Some(file.as_path()))
        })
        .collect::<Vec<_>>();
    match matching.len() {
        0 => Err(CliError::BlockRename(BlockRenameError::Unknown {
            block: spelled.to_owned(),
        })),
        1 => Ok(matching.remove(0)),
        _ => Err(CliError::BlockRename(BlockRenameError::Ambiguous {
            block: name.to_owned(),
            files: matching
                .iter()
                .map(|declaration| project.display(declaration.document()))
                .collect(),
        })),
    }
}

/// The refusal an author can act on, or `None` when the project's diagnostics explain it.
fn refusal(
    project: &EditProject,
    error: AuthoringEditError,
    from: &str,
) -> Option<BlockRenameError> {
    match error {
        AuthoringEditError::InvalidBlockName { name } => Some(BlockRenameError::Invalid { name }),
        AuthoringEditError::DestinationCollision { document, block } => {
            Some(BlockRenameError::Taken {
                block: block.to_string(),
                file: project.display(&document),
            })
        }
        AuthoringEditError::NoEdits => Some(BlockRenameError::Unchanged {
            block: from.to_owned(),
        }),
        _ => None,
    }
}
