use recite_core::diagnostic_contracts::arguments;
use recite_core::diagnostic_contracts::compiler::project as project_contracts;
use recite_core::{
    BlockId, SourceSpan,
    ast::{Block, BlockReference, SourceFile},
};

pub(crate) fn missing_default_block(span: SourceSpan) -> recite_core::Diagnostic {
    project_contracts::MISSING_DEFAULT
        .error("project must declare exactly one default block", span, ())
        .with_help_presentation(project_contracts::MISSING_DEFAULT_HELP.presentation(()))
}

pub(crate) fn ambiguous_default_block(block: &Block, first: &Block) -> recite_core::Diagnostic {
    project_contracts::AMBIGUOUS_DEFAULT
        .error(
            format!("block `{}` is another default block", block.id),
            block.span.clone(),
            arguments::BlockId {
                block_id: block.id.to_string(),
            },
        )
        .with_related_presentations([
            project_contracts::AMBIGUOUS_DEFAULT_RELATED.related(first.span.clone(), ())
        ])
        .with_help_presentation(project_contracts::AMBIGUOUS_DEFAULT_HELP.presentation(()))
}

pub(crate) fn unknown_block_reference(
    reference: &BlockReference,
    span: SourceSpan,
    suggestion: Option<&str>,
) -> recite_core::Diagnostic {
    let diagnostic = project_contracts::UNKNOWN_REFERENCE.error(
        format!("unknown block reference `{}`", display_reference(reference)),
        span,
        arguments::Reference {
            reference: display_reference(reference),
        },
    );
    match suggestion {
        Some(block) => {
            let suggested = match &reference.file {
                Some(file) => format!("{file}::{block}"),
                None => block.to_owned(),
            };
            diagnostic.with_help_presentation(
                project_contracts::UNKNOWN_REFERENCE_SUGGESTION.presentation(
                    arguments::Suggestion {
                        suggestion: suggested,
                    },
                ),
            )
        }
        None => diagnostic,
    }
}

/// A `speaker=` value the schema's speaker registry does not declare.
pub(crate) fn unknown_speaker(
    speaker: &str,
    span: SourceSpan,
    suggestion: Option<&str>,
) -> recite_core::Diagnostic {
    let diagnostic = project_contracts::UNKNOWN_SPEAKER.error(
        format!("unknown speaker `{speaker}`"),
        span,
        arguments::Speaker {
            speaker: speaker.to_owned(),
        },
    );
    diagnostic.with_help_presentation(match suggestion {
        Some(suggestion) => {
            project_contracts::UNKNOWN_SPEAKER_SUGGESTION.presentation(arguments::Suggestion {
                suggestion: suggestion.to_owned(),
            })
        }
        None => project_contracts::UNKNOWN_SPEAKER_HELP.presentation(()),
    })
}

pub(crate) fn duplicate_block_id(
    block_id: &BlockId,
    span: SourceSpan,
    first_span: SourceSpan,
) -> recite_core::Diagnostic {
    project_contracts::DUPLICATE_BLOCK
        .error(
            format!("duplicate block id `{block_id}`"),
            span,
            arguments::BlockId {
                block_id: block_id.to_string(),
            },
        )
        .with_related_presentations([
            project_contracts::DUPLICATE_BLOCK_RELATED.related(first_span, ())
        ])
        .with_help_presentation(project_contracts::DUPLICATE_BLOCK_HELP.presentation(()))
}

pub(crate) fn duplicate_source_path(
    source_file: &SourceFile,
    first_span: SourceSpan,
) -> recite_core::Diagnostic {
    project_contracts::DUPLICATE_PATH
        .error(
            format!("duplicate source path `{}`", source_file.path),
            first_span_for(source_file),
            arguments::Path {
                path: source_file.path.clone(),
            },
        )
        .with_related_presentations([
            project_contracts::DUPLICATE_PATH_RELATED.related(first_span, ())
        ])
        .with_help_presentation(project_contracts::DUPLICATE_PATH_HELP.presentation(()))
}

pub(crate) fn ambiguous_compiled_block_id(
    block_id: &BlockId,
    span: SourceSpan,
    first_span: SourceSpan,
) -> recite_core::Diagnostic {
    project_contracts::AMBIGUOUS_COMPILED_BLOCK
        .error(
            format!("compiled block id `{block_id}` must be globally unique"),
            span,
            arguments::BlockId {
                block_id: block_id.to_string(),
            },
        )
        .with_related_presentations([
            project_contracts::AMBIGUOUS_COMPILED_RELATED.related(first_span, ())
        ])
        .with_help_presentation(project_contracts::AMBIGUOUS_COMPILED_HELP.presentation(()))
}

fn display_reference(reference: &BlockReference) -> String {
    match &reference.file {
        Some(file) => format!("{file}::{}", reference.block_id),
        None => reference.block_id.to_string(),
    }
}

// Invariant: 1:1 is a valid fallback source position for source files without blocks.
#[allow(
    clippy::expect_used,
    reason = "source files without blocks use the canonical 1:1 diagnostic span"
)]
fn first_span_for(source_file: &SourceFile) -> SourceSpan {
    source_file.blocks.first().map_or_else(
        || {
            SourceSpan::point(
                source_file.path.clone(),
                recite_core::SourcePosition::new(1, 1).expect("1:1 is a valid source position"),
            )
        },
        |block| block.span.clone(),
    )
}
