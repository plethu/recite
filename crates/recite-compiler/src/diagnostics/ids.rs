use recite_core::diagnostic_contracts::arguments;
use recite_core::diagnostic_contracts::compiler::ids as ids_contracts;
use recite_core::{
    ChoiceId, Diagnostic, LineId, SourceId, SourceSpan,
    ast::{Choice, Line},
};

pub(crate) fn missing_line_id(line: &Line) -> Diagnostic {
    ids_contracts::MISSING_LINE
        .error(
            "line header must include a stable line id",
            line.span.clone(),
            (),
        )
        .with_help_presentation(ids_contracts::MISSING_LINE_HELP.presentation(()))
}

pub(crate) fn missing_choice_id(choice: &Choice) -> Diagnostic {
    ids_contracts::MISSING_CHOICE
        .error(
            "choice header must include a stable choice id",
            choice.span.clone(),
            (),
        )
        .with_help_presentation(ids_contracts::MISSING_CHOICE_HELP.presentation(()))
}

pub(crate) fn malformed_line_id(line: &Line, source_id: &SourceId) -> Diagnostic {
    ids_contracts::MALFORMED_LINE
        .error(
            format!(
                "line header has malformed source id `{}`",
                source_id.display_text().unwrap_or_default()
            ),
            line.span.clone(),
            arguments::Id {
                id: source_id.display_text().unwrap_or_default(),
            },
        )
        .with_help_presentation(ids_contracts::MALFORMED_LINE_HELP.presentation(()))
}

pub(crate) fn malformed_choice_id(choice: &Choice, source_id: &SourceId) -> Diagnostic {
    ids_contracts::MALFORMED_CHOICE
        .error(
            format!(
                "choice header has malformed source id `{}`",
                source_id.display_text().unwrap_or_default()
            ),
            choice.span.clone(),
            arguments::Id {
                id: source_id.display_text().unwrap_or_default(),
            },
        )
        .with_help_presentation(ids_contracts::MALFORMED_CHOICE_HELP.presentation(()))
}

pub(crate) fn duplicate_line_id(
    span: SourceSpan,
    id: &LineId,
    first_span: SourceSpan,
) -> Diagnostic {
    ids_contracts::DUPLICATE_LINE
        .error(
            format!("duplicate localisable id `{id}` on line"),
            span,
            arguments::Id { id: id.to_string() },
        )
        .with_related_presentations([ids_contracts::DUPLICATE_LINE_RELATED.related(first_span, ())])
        .with_help_presentation(ids_contracts::DUPLICATE_LINE_HELP.presentation(()))
}

pub(crate) fn duplicate_choice_id(
    span: SourceSpan,
    id: &ChoiceId,
    first_span: SourceSpan,
) -> Diagnostic {
    ids_contracts::DUPLICATE_CHOICE
        .error(
            format!("duplicate localisable id `{id}` on choice"),
            span,
            arguments::Id { id: id.to_string() },
        )
        .with_related_presentations([
            ids_contracts::DUPLICATE_CHOICE_RELATED.related(first_span, ())
        ])
        .with_help_presentation(ids_contracts::DUPLICATE_CHOICE_HELP.presentation(()))
}
