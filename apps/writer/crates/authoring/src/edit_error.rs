use recite_compiler::authoring::AuthoringError;
use recite_core::{CoreValueError, DocumentKey};

#[derive(Debug, thiserror::Error)]
pub enum EditError {
    #[error(transparent)]
    DocumentKey(#[from] recite_core::DocumentKeyError),
    #[error(transparent)]
    Value(#[from] CoreValueError),
    #[error(transparent)]
    Authoring(#[from] AuthoringError),
    #[error(transparent)]
    Plan(#[from] recite_compiler::authoring::AuthoringEditError),
    #[error(
        "This document changed after the editing field was opened. Reload the field before applying it."
    )]
    Stale,
    #[error("{argument} needs a valid {expected} value.")]
    InvalidRuleValue { argument: String, expected: String },
    #[error("Cannot apply this source change: {0}")]
    InvalidSourceChange(String),
    #[error("This content needs Source view: {0}")]
    SourceRequired(&'static str),
    #[error("The selected line no longer exists or has no unique frozen ID.")]
    MissingPassage,
    #[error("The source position cannot be mapped safely.")]
    Position,
    #[error("The document revision cannot advance further.")]
    RevisionExhausted,
    #[error(
        "The proposed text would introduce Recite syntax or lose whitespace. It was not applied; use Source view for this content."
    )]
    NotProse,
    #[error("Choose a section in this document or END.")]
    Destination,
    #[error(
        "Can't rename {block}: more than one file defines a block with that name, and Recite can't tell which one is used in {files}."
    )]
    SharedBlock { block: String, files: String },
    #[error("Can't rename the block to {block}: {file} already lists a choice under that name.")]
    TakenChoice { block: String, file: DocumentKey },
}
