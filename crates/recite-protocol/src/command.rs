use crate::ErrorOperation;
use serde::{Deserialize, Serialize, Serializer};
use strum::IntoEnumIterator;

#[derive(Clone, Copy, Debug, Eq, PartialEq, strum::EnumIter, Deserialize)]
#[serde(try_from = "String")]
pub enum StructuredCommand {
    Validate,
    ProseCheck,
    Fmt,
    Compile,
    Extract,
    SchemaExport,
    Watch,
    Run,
    Trace,
    BlockRename,
    Import,
    Export,
}

impl StructuredCommand {
    /// The command path as typed, for example `schema export`.
    pub const fn wire_name(self) -> &'static str {
        match self {
            Self::Validate => "validate",
            Self::ProseCheck => "prose check",
            Self::Fmt => "fmt",
            Self::Compile => "compile",
            Self::Extract => "extract",
            Self::SchemaExport => "schema export",
            Self::Watch => "watch",
            Self::Run => "run",
            Self::Trace => "trace",
            Self::BlockRename => "block rename",
            Self::Import => "import",
            Self::Export => "export",
        }
    }

    /// The operation reported when the command itself fails before a more
    /// specific stage is known.
    pub const fn operation(self) -> ErrorOperation {
        match self {
            Self::Validate => ErrorOperation::Validate,
            Self::ProseCheck => ErrorOperation::CheckProse,
            Self::Fmt => ErrorOperation::Format,
            Self::Compile => ErrorOperation::Compile,
            Self::Extract => ErrorOperation::Extract,
            Self::SchemaExport => ErrorOperation::ExportSchema,
            Self::Watch => ErrorOperation::Watch,
            Self::Run => ErrorOperation::Run,
            Self::Trace => ErrorOperation::Trace,
            Self::BlockRename => ErrorOperation::RenameBlock,
            Self::Import => ErrorOperation::Import,
            Self::Export => ErrorOperation::Export,
        }
    }
}

impl Serialize for StructuredCommand {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.wire_name())
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct StructuredInvocation {
    pub command: StructuredCommand,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub invocation_id: Option<String>,
}

impl TryFrom<String> for StructuredCommand {
    type Error = &'static str;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        Self::iter()
            .find(|command| command.wire_name() == name)
            .ok_or("unknown Recite command")
    }
}
