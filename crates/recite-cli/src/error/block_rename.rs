use crate::i18n::{Messages, MsgId};

/// A refused `block rename` request.
#[derive(Debug, Clone, Eq, PartialEq)]
pub(crate) enum BlockRenameError {
    /// No file defines the named block.
    Unknown { block: String },
    /// Several files define the named block, and no `FILE::NAME` picked one.
    Ambiguous { block: String, files: Vec<String> },
    /// The new name is already a block in the file that would hold it.
    Taken { block: String, file: String },
    /// The new name isn't a block name the source format allows.
    Invalid { name: String },
    /// The block already has the new name.
    Unchanged { block: String },
    /// Several files define the block, and the manifest or fixtures name it without saying which.
    Shared { block: String, files: Vec<String> },
}

impl std::fmt::Display for BlockRenameError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unknown { block } => write!(formatter, "no file defines block `{block}`"),
            Self::Ambiguous { block, files } => write!(
                formatter,
                "block `{block}` is defined in {}; pick one as FILE::{block}",
                files.join(", ")
            ),
            Self::Taken { block, file } => {
                write!(formatter, "{file} already has a block named `{block}`")
            }
            Self::Invalid { name } => write!(formatter, "`{name}` is not a valid block name"),
            Self::Unchanged { block } => write!(formatter, "block `{block}` already has that name"),
            Self::Shared { block, files } => write!(
                formatter,
                "more than one file defines block `{block}`, and {} name it without saying which; rename it there by hand",
                files.join(", ")
            ),
        }
    }
}

impl BlockRenameError {
    pub(crate) fn to_user_message(&self, messages: &Messages) -> String {
        match self {
            Self::Unknown { block } => messages.format(
                MsgId::CliErrorBlockRenameUnknown,
                [("block", block.clone())],
            ),
            Self::Ambiguous { block, files } => messages.format(
                MsgId::CliErrorBlockRenameAmbiguous,
                [("block", block.clone()), ("files", files.join(", "))],
            ),
            Self::Taken { block, file } => messages.format(
                MsgId::CliErrorBlockRenameTaken,
                [("block", block.clone()), ("file", file.clone())],
            ),
            Self::Invalid { name } => {
                messages.format(MsgId::CliErrorBlockRenameInvalid, [("name", name.clone())])
            }
            Self::Unchanged { block } => messages.format(
                MsgId::CliErrorBlockRenameUnchanged,
                [("block", block.clone())],
            ),
            Self::Shared { block, files } => messages.format(
                MsgId::CliErrorBlockRenameShared,
                [("block", block.clone()), ("files", files.join(", "))],
            ),
        }
    }
}
