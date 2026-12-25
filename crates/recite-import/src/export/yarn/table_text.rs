//! A line's text as Yarn Spinner's compiler puts it in a string table.

/// The expressions in `written`, the text of a line in Yarn's source.
pub(super) fn expressions(written: &str) -> Vec<&str> {
    pieces(written)
        .filter_map(|piece| match piece {
            Piece::Expression(expression) => Some(expression),
            Piece::Text(_) => None,
        })
        .collect()
}

/// `written` with a number for each expression, or `None` when `number` has none for one.
pub(super) fn in_table(
    written: &str,
    mut number: impl FnMut(&str) -> Option<usize>,
) -> Option<String> {
    let mut text = String::with_capacity(written.len());
    for piece in pieces(written) {
        match piece {
            Piece::Text(character) => text.push(character),
            Piece::Expression(expression) => match number(expression) {
                Some(number) => text.extend(["{", &number.to_string(), "}"]),
                None => text.push_str(expression.trim_prefix('"').strip_suffix('"')?),
            },
        }
    }
    Some(text)
}

/// What goes wrong when the text of `written` has a number in braces, as Yarn does for an
/// expression. `expressions` is how many the line has.
pub(super) fn mistaken_number(written: &str, expressions: usize) -> Option<String> {
    let text = pieces(written)
        .map(|piece| match piece {
            Piece::Text(character) => character,
            Piece::Expression(_) => '\0',
        })
        .collect::<String>();
    (0..expressions)
        .map(|number| format!("{{{number}}}"))
        .find(|number| text.contains(number))
        .map(|number| {
            format!("Yarn Spinner replaces `{number}` here with the value of a placeholder.")
        })
}

enum Piece<'a> {
    Text(char),
    Expression(&'a str),
}

fn pieces(written: &str) -> impl Iterator<Item = Piece<'_>> {
    let mut rest = written;
    std::iter::from_fn(move || {
        if let Some(expression) = rest.strip_prefix('{')
            && let Some((expression, after)) = expression.split_once('}')
        {
            rest = after;
            return Some(Piece::Expression(expression));
        }
        if let Some(after) = rest.strip_prefix('\\')
            && after.starts_with(is_source_escape)
        {
            rest = after;
        }
        let mut characters = rest.chars();
        let character = characters.next()?;
        rest = characters.as_str();
        Some(Piece::Text(character))
    })
}

/// Whether the compiler drops the backslash before `character`. It leaves the others for markup.
const fn is_source_escape(character: char) -> bool {
    matches!(character, '\\' | '<' | '>' | '{' | '}' | '#' | '/')
}
