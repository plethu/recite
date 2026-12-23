use std::io;
#[derive(Debug, thiserror::Error)]
pub enum FileError {
    #[error("Open a project to use this file action. Example changes are temporary.")]
    ProjectRequired,
    #[error(
        "A project action owns the editor. Wait for its result or finish its recovery before editing."
    )]
    ProjectActionPending,
    #[error("A save is still finishing. Keep editing, or wait for it before changing files.")]
    SavePending,
    #[error("Saves can't be compared with `{release}`. {reason}")]
    SavesRelease { release: String, reason: String },
    #[error("Could not save {path}: {error}")]
    Saving {
        path: std::path::PathBuf,
        error: Box<FileError>,
    },
    #[error("Project opening was cancelled.")]
    Interrupted(#[from] recite_compiler::authoring::Interrupted),
    #[error(transparent)]
    Discovery(#[from] recite_config::ProjectDiscoveryError),
    #[error(transparent)]
    Schema(#[from] recite_config::ProjectSchemaError),
    #[error(
        "Project discovery is incomplete. Repair the project's discovery diagnostics before opening it here."
    )]
    Incomplete,
    #[error(
        "The project's root changed on disk. Restore its manifest or reopen the intended project; current edits remain open."
    )]
    ProjectRootChanged,
    #[error("Project validation failed: {}", crate::context::diagnostic_messages(.0))]
    Validation(Vec<recite_core::Diagnostic>),
    #[error(
        "This document is already open in another writer. Close it there before opening it here."
    )]
    RecoveryInUse,
    #[error("The recovery snapshot uses an unsupported version; it has been left untouched.")]
    RecoveryVersion,
    #[error("Recovery snapshot could not be read or written: {0}")]
    Recovery(#[from] serde_json::Error),
    #[error(transparent)]
    Workbench(#[from] recite_writer_model::WorkbenchError),
    #[error("The project has no Recite source files.")]
    Empty,
    #[error(
        "A document changed after rename review. Review the rename again, or undo subsequent edits first."
    )]
    StaleRename,
    #[error(
        "Recovered changes in {0} differ from the rename review. Inspect and resolve them before reviewing the rename again."
    )]
    RecoveredRenameInput(std::path::PathBuf),
    #[error(
        "The grouped project recovery checkpoint does not match the live documents. Close with recovery and reopen the project before editing further."
    )]
    ProjectEditRecoveryRestart,
    #[error(
        "Grouped project recovery is incomplete. Retry project edit recovery or close with recovery before editing, navigating or saving."
    )]
    ProjectEditRecoveryPending,
    #[error(
        "This project has no schema. Configure its generated schema in recite.project.toml first."
    )]
    NoSchema,
    #[error(
        "Choose a standalone TOML source with the same producer identity as this generated schema."
    )]
    SchemaOwnership,
    #[error(
        "Save or discard declaration changes and wait for active declaration work before changing project settings or schema."
    )]
    SchemaSessionActive,
    #[error(
        "Declarations changed while this action was preparing. Your current work remains open."
    )]
    DeclarationChanged,
    #[error("Declaration action cancelled. Your current source remains open.")]
    DeclarationActionCancelled,
    #[error(transparent)]
    ProjectSettings(#[from] recite_config::ProjectSettingsError),
    #[error(
        "Project settings changed on disk. Your reviewed draft was not applied. Inspect the saved manifest and choose Reload saved settings before another Apply."
    )]
    SettingsConflict,
    #[error("Project settings changed during this action. Current work remains open.")]
    SettingsChanged,
    #[error("Project settings action cancelled. Current project settings remain unchanged.")]
    SettingsCancelled,
    #[error(
        "Project settings changed. Refresh project context before navigating between documents."
    )]
    SettingsRefreshRequired,
    #[error(
        "The saved project settings are unconfirmed. Reload saved settings before another Apply."
    )]
    SettingsReloadRequired,
    #[error("Import a separate project settings draft before applying it.")]
    SettingsSource,
    #[error("Save or undo the pending project rename before applying project settings.")]
    ProjectEditPending,
    #[error("Save this document before closing it. Your draft remains open.")]
    UnsavedDocument,
    #[error(
        "The manifest excludes a retained document: {0}. Restore its project inclusion before refreshing; its edits remain open."
    )]
    SessionExcluded(std::path::PathBuf),
    #[error("The selected file is no longer in this project.")]
    Selection,
    #[error(
        "This file changed on disk. Your edits remain open. Compare the versions before saving."
    )]
    Conflict,
    #[error("Refusing to replace a symbolic link or a non-regular file.")]
    FileKind,
    #[error("Another editor is saving this file, or its save lock could not be opened: {0}")]
    Locked(io::Error),
    #[error(
        "Replacement could not be confirmed: {0}. Keep your draft and reload the disk version through the recovery-copy action before retrying."
    )]
    Commit(io::Error),
    #[error("Background recovery failed: {0}")]
    BackgroundRecovery(String),
    #[error("File operation failed: {0}")]
    Io(#[from] io::Error),
}

impl<T> From<recite_config::Incomplete<T>> for FileError {
    fn from(_: recite_config::Incomplete<T>) -> Self {
        Self::Incomplete
    }
}
