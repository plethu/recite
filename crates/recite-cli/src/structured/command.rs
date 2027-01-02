use crate::args::{
    BlockCommand, Command, IdCommand, OutputFormat, ProjectCommand, ProseCommand, SchemaCommand,
};
pub(crate) use recite_protocol::{StructuredCommand, StructuredInvocation};

impl Command {
    /// `Some` when the caller asked for structured output.
    ///
    /// No wildcard arms: adding a command or subcommand forces a decision here.
    /// Giving `id` or `project` commands structured output means adding a
    /// [`StructuredCommand`] variant, which in turn requires an
    /// [`recite_protocol::ErrorOperation`].
    pub(crate) fn structured_invocation(&self) -> Option<StructuredInvocation> {
        let (command, output_format, invocation_id) = match self {
            Self::Validate(args) => (
                StructuredCommand::Validate,
                args.format,
                &args.invocation_id,
            ),
            Self::Prose(ProseCommand::Check(args)) => (
                StructuredCommand::ProseCheck,
                args.format,
                &args.invocation_id,
            ),
            Self::Fmt(args) => (StructuredCommand::Fmt, args.format, &args.invocation_id),
            Self::Compile(args) => (StructuredCommand::Compile, args.format, &args.invocation_id),
            Self::Extract(args) => (StructuredCommand::Extract, args.format, &args.invocation_id),
            Self::Schema(SchemaCommand::Export(args)) => (
                StructuredCommand::SchemaExport,
                args.format,
                &args.invocation_id,
            ),
            Self::Watch(args) => (StructuredCommand::Watch, args.format, &args.invocation_id),
            Self::Run(args) => (StructuredCommand::Run, args.format, &args.invocation_id),
            Self::Trace(args) => (
                StructuredCommand::Trace,
                args.runtime.format,
                &args.runtime.invocation_id,
            ),
            Self::Block(BlockCommand::Rename(args)) => (
                StructuredCommand::BlockRename,
                args.format,
                &args.invocation_id,
            ),
            Self::Import(args) => (StructuredCommand::Import, args.format, &args.invocation_id),
            Self::Export(args) => (StructuredCommand::Export, args.format, &args.invocation_id),
            Self::Id(
                IdCommand::Check(_)
                | IdCommand::Assign(_)
                | IdCommand::Rename(_)
                | IdCommand::Reassign(_),
            )
            | Self::Catalog(_)
            | Self::Coverage(_)
            | Self::Report(_)
            | Self::Stats(_)
            | Self::Recording(_)
            | Self::Schema(
                SchemaCommand::Inspect(_) | SchemaCommand::Check(_) | SchemaCommand::Bindings(_),
            )
            | Self::Project(ProjectCommand::Validate(_) | ProjectCommand::Upgrade(_))
            | Self::Upgrade(_)
            | Self::Save(_)
            | Self::New(_)
            | Self::Explain(_)
            | Self::Play(_)
            | Self::Bench(_)
            | Self::Lsp { .. }
            | Self::Completions(_)
            | Self::PublishConversion(_) => return None,
        };

        (output_format == OutputFormat::Structured).then(|| StructuredInvocation {
            command,
            invocation_id: invocation_id.clone(),
        })
    }
}
