//! Where options' bodies and groups end, which Yarn works out from indentation.
use crate::script::syntax::SourceLine;

#[derive(Clone, Copy, Debug)]
pub(super) enum Layout<'a> {
    Line(SourceLine<'a>),
    /// The start of an option's body.
    Indent,
    Dedent,
    /// A blank line after an option, which ends its group.
    GroupEnd,
}

/// Follows Yarn Spinner's own lexer, where only the line after an option can start a body, and a
/// blank line has the indentation of the spaces on it. So a line with nothing on it ends every
/// open option.
pub(super) fn layout<'a>(body: &[SourceLine<'a>]) -> Vec<Layout<'a>> {
    let mut layout = Vec::with_capacity(body.len());
    let mut bodies = Vec::new();
    let mut indentation = body.first().map_or(0, |line| indent(line.text));
    // The line that would end a group if it's blank.
    let mut group_ends_at = None;
    for (index, line) in body.iter().enumerate() {
        let text = line.text.trim();
        if !text.is_empty() {
            layout.push(Layout::Line(*line));
        } else if group_ends_at.take() == Some(index) {
            layout.push(Layout::GroupEnd);
        }
        let following = index + 1;
        let next = body.get(following).map_or(0, |line| indent(line.text));
        if text.starts_with("->") || text.starts_with("=>") {
            if next > indentation {
                bodies.push(next);
                layout.push(Layout::Indent);
            }
            group_ends_at = Some(following);
        }
        while bodies.last().is_some_and(|body| next < *body) {
            bodies.pop();
            layout.push(Layout::Dedent);
            if bodies.is_empty() {
                group_ends_at = Some(following);
            }
        }
        indentation = next;
    }
    layout
}

/// Yarn Spinner counts a tab as eight spaces.
fn indent(text: &str) -> usize {
    text.bytes()
        .map_while(|byte| match byte {
            b' ' => Some(1),
            b'\t' => Some(8),
            _ => None,
        })
        .sum()
}
