//! Moves dialogue an author typed on a line or choice header into that statement's body.
use recite_core::{DocumentKey, Indent, SourcePosition, indentation, source_lines};

use super::helpers::{document, make_plan, no_symbol};
use super::{AuthoringEditError, AuthoringEditOperation, AuthoringEditPlan, SourceEdit};
use crate::authoring::{AuthoringQuery, SourceRange};

/// The parser's code for dialogue written on a header (`RECITE_PARSE019`).
const HEADER_PROSE: &str = "RECITE_PARSE019";
/// The only whitespace the parser reads as layout.
const LAYOUT: [char; 2] = [' ', '\t'];

/// Plans the move for the header-prose diagnostic a range touches: the words leave the header,
/// which keeps its fields and `@id`, and become the first body line under it. They take the
/// body's indentation, or one `indent` deeper than the header when it has no body yet.
pub(super) fn plan_move_header_prose_in_range(
    snapshot: &AuthoringQuery<'_>,
    key: &DocumentKey,
    range: SourceRange,
    indent: Indent,
) -> Result<AuthoringEditPlan, AuthoringEditError> {
    snapshot.checkpoint()?;
    let target = document(snapshot, key)?;
    let span = header_prose_span(target.diagnostics(), key, range)
        .cloned()
        .ok_or_else(|| no_symbol(key, range.start()))?;
    let end = span.end.ok_or_else(|| no_symbol(key, range.start()))?;
    let source = target.source_text();
    let line_number = span.start.line();
    let mut lines = source_lines(source).map(|(content, _)| content).skip(
        usize::try_from(line_number)
            .unwrap_or(usize::MAX)
            .saturating_sub(1),
    );
    let content = lines.next().ok_or_else(|| no_symbol(key, range.start()))?;
    let characters = content.chars().collect::<Vec<_>>();
    let first = column_index(span.start.column());
    let last = column_index(end.column());
    if first > last || last >= characters.len() {
        return Err(no_symbol(key, range.start()));
    }
    let prose = characters[first..=last].iter().collect::<String>();
    // Keep the header's fields separated by one space once the words leave it.
    let before = characters[..first].iter().collect::<String>();
    let after = characters[last + 1..].iter().collect::<String>();
    let header = format!(
        "{} {}",
        before.trim_end_matches(LAYOUT),
        after.trim_start_matches(LAYOUT)
    );
    let header = header.trim_end_matches(LAYOUT);
    let header_indent = indentation(content);
    let body_indent = lines
        .find(|line| !line.trim_matches(LAYOUT).is_empty())
        .map(indentation)
        .filter(|body| body.len() > header_indent.len())
        .map_or_else(
            || format!("{header_indent}{}", indent.unit()),
            ToOwned::to_owned,
        );
    let newline = if source.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let replacement = format!("{header}{newline}{body_indent}{prose}");
    let line_start = position(key, line_number, 1)?;
    let line_end = position(key, line_number, characters.len() + 1)?;
    make_plan(
        snapshot,
        [key.clone()],
        vec![SourceEdit::new(
            key.clone(),
            SourceRange::new(line_start, line_end),
            replacement,
        )],
        AuthoringEditOperation::MoveHeaderProse {
            document: key.clone(),
            line: line_number,
        },
    )
}

/// The header-prose diagnostic's span in `key` that `range` touches, if there is one.
fn header_prose_span<'a>(
    diagnostics: &'a [recite_core::Diagnostic],
    key: &DocumentKey,
    range: SourceRange,
) -> Option<&'a recite_core::SourceSpan> {
    diagnostics
        .iter()
        .find(|diagnostic| {
            diagnostic.code.as_str() == HEADER_PROSE
                && diagnostic.span.file == key.as_str()
                && touches(&diagnostic.span, range)
        })
        .map(|diagnostic| &diagnostic.span)
}

impl AuthoringQuery<'_> {
    /// Whether `range` touches dialogue written on a header, which
    /// [`Self::plan_move_header_prose_in_range`] can move. Lets a caller skip finding the
    /// project's indent when there is nothing to move.
    #[must_use]
    pub fn has_header_prose_in_range(&self, key: &DocumentKey, range: SourceRange) -> bool {
        self.document(key)
            .is_some_and(|target| header_prose_span(target.diagnostics(), key, range).is_some())
    }

    /// Plans moving header dialogue into the body for the diagnostic a range touches.
    pub fn plan_move_header_prose_in_range(
        &self,
        key: &DocumentKey,
        range: SourceRange,
        indent: Indent,
    ) -> Result<AuthoringEditPlan, AuthoringEditError> {
        plan_move_header_prose_in_range(self, key, range, indent)
    }
}

fn touches(span: &recite_core::SourceSpan, range: SourceRange) -> bool {
    let end = span.end.unwrap_or(span.start);
    range.start().line() <= end.line() && range.end().line() >= span.start.line()
}

fn column_index(column: u32) -> usize {
    usize::try_from(column)
        .unwrap_or(usize::MAX)
        .saturating_sub(1)
}

fn position(
    key: &DocumentKey,
    line: u32,
    column: usize,
) -> Result<SourcePosition, AuthoringEditError> {
    SourcePosition::new(line, u32::try_from(column).unwrap_or(u32::MAX)).map_err(|_| {
        AuthoringEditError::UnmappableRange {
            document: key.clone(),
        }
    })
}
