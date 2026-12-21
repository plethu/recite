use ratatui::text::{Line, Span, Text};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::i18n::{Messages, MsgId};
use crate::tui::TuiPalette;

use super::super::state::{TuiTranscriptEntry, TuiTranscriptKind};

pub(super) fn render_transcript<'a>(
    entries: impl DoubleEndedIterator<Item = &'a TuiTranscriptEntry>,
    width: u16,
    height: u16,
    messages: &'a Messages,
    palette: TuiPalette,
) -> Text<'a> {
    if height == 0 {
        return Text::from(Vec::<Line<'a>>::new());
    }
    let mut entries = entries.rev().peekable();
    let mut lines = Vec::new();
    // Whether the entry below the current one is spoken, and whether it continues this speech.
    let mut below: Option<(bool, bool)> = None;
    while let Some(entry) = entries.next() {
        let continues = entries
            .peek()
            .is_some_and(|previous| continues_speech(previous, entry));
        // Speeches are separated like paragraphs; events between them, and one speaker's run of
        // lines, stay together.
        if let Some((below_spoken, below_continues)) = below
            && !below_continues
            && (below_spoken || is_spoken(entry.kind))
        {
            lines.push(Line::from(""));
        }
        let rendered = if continues {
            spoken_rows(
                entry.text.as_str(),
                entry.id.as_deref(),
                width as usize,
                palette,
            )
        } else {
            render_transcript_entry(entry, width as usize, messages, palette)
        };
        lines.extend(rendered.into_iter().rev());
        below = Some((is_spoken(entry.kind), continues));
        if lines.len() >= usize::from(height) {
            break;
        }
    }
    lines.truncate(usize::from(height));
    // A paragraph gap cut off at the top would only push the transcript down.
    while lines.last().is_some_and(|line| line.width() == 0) {
        lines.pop();
    }
    lines.reverse();
    Text::from(lines)
}

/// A line by the speaker of the line before it reads as the same speech, without a new heading.
fn continues_speech(previous: &TuiTranscriptEntry, entry: &TuiTranscriptEntry) -> bool {
    entry.kind == TuiTranscriptKind::Line
        && is_spoken(previous.kind)
        && entry.speaker.is_some()
        && entry.speaker == previous.speaker
}

fn is_spoken(kind: TuiTranscriptKind) -> bool {
    matches!(kind, TuiTranscriptKind::Line | TuiTranscriptKind::Prompt)
}

fn render_transcript_entry<'a>(
    entry: &'a TuiTranscriptEntry,
    width: usize,
    messages: &'a Messages,
    palette: TuiPalette,
) -> Vec<Line<'a>> {
    let mut spans = vec![match entry.speaker.as_deref() {
        Some(speaker) if is_spoken(entry.kind) => speaker_span(speaker, palette),
        _ => transcript_label_span(entry.kind, messages, palette),
    }];
    match entry.kind {
        // The runtime's effect IDs belong to the acknowledgement panel and `recite trace`;
        // the transcript says what was asked and what happened.
        TuiTranscriptKind::Effect | TuiTranscriptKind::Deferred | TuiTranscriptKind::Ack => {
            if !entry.text.is_empty() {
                spans.push(Span::raw(" "));
                spans.push(Span::raw(entry.text.as_str()));
            }
            fit(spans, width)
        }
        TuiTranscriptKind::Choice if !entry.text.is_empty() => {
            choice_rows(spans, &entry.text, entry.id.as_deref(), width, palette)
        }
        TuiTranscriptKind::Condition | TuiTranscriptKind::Choice => {
            if let Some(id) = entry.id.as_deref() {
                spans.push(Span::raw(" "));
                // A condition's query is what was asked; a bare choice ID is a reference.
                let style = if entry.kind == TuiTranscriptKind::Condition {
                    palette.plain()
                } else {
                    palette.navy()
                };
                spans.push(Span::styled(id.to_owned(), style));
            }
            if !entry.text.is_empty() {
                spans.push(Span::raw(" -> "));
                spans.push(Span::styled(entry.text.as_str(), palette.mint()));
            }
            fit(spans, width)
        }
        TuiTranscriptKind::End => {
            if !entry.text.is_empty() {
                spans.push(Span::raw(" "));
                spans.push(Span::raw(entry.text.as_str()));
            }
            fit(spans, width)
        }
        TuiTranscriptKind::Line | TuiTranscriptKind::Prompt => {
            // The ID sits at the right of the words, as it does for every line and choice.
            let mut lines = vec![Line::from(spans)];
            lines.extend(spoken_rows(
                entry.text.as_str(),
                entry.id.as_deref(),
                width,
                palette,
            ));
            lines
        }
    }
}

/// `spans` as rows no wider than `width`, broken between words and indented under the text after
/// the label, since the transcript counts one row for each line it keeps.
fn fit<'a>(spans: Vec<Span<'a>>, width: usize) -> Vec<Line<'a>> {
    let line = Line::from(spans);
    if line.width() <= width {
        return vec![line];
    }
    let indent = line.spans.first().map_or(0, |label| label.width() + 1);
    let indent = if indent * 2 > width { 0 } else { indent };
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut used = 0;
    let mut spaces = 0;
    for span in &line.spans {
        for (index, word) in span.content.split(' ').enumerate() {
            spaces += usize::from(index > 0);
            if word.is_empty() {
                continue;
            }
            let wanted = word.width();
            if used > indent && used + spaces + wanted > width {
                rows.push(Line::from(std::mem::take(&mut row)));
                row.push(Span::raw(" ".repeat(indent)));
                used = indent;
                spaces = 0;
            }
            if used > 0 && spaces > 0 {
                row.push(Span::raw(" ".repeat(spaces)));
                used += spaces;
            }
            row.push(Span::styled(word.to_owned(), span.style));
            used += wanted;
            spaces = 0;
        }
    }
    rows.push(Line::from(row));
    rows
}

/// A chosen reply after its label, with its ID after the words, or at the right of the first row
/// when the words wrap.
fn choice_rows<'a>(
    mut label: Vec<Span<'a>>,
    text: &'a str,
    id: Option<&str>,
    width: usize,
    palette: TuiPalette,
) -> Vec<Line<'a>> {
    let indent = label.iter().map(Span::width).sum::<usize>() + 1;
    let id_room = id.map_or(0, |id| id.width() + 2);
    let measure = width.saturating_sub(indent + id_room).max(8);
    let mut wrapped = wrap_display(text, measure).into_iter();
    let first = wrapped.next().unwrap_or_default();
    let fill = if wrapped.len() == 0 {
        2
    } else {
        (measure + 2).saturating_sub(first.width())
    };
    label.extend([Span::raw(" "), Span::raw(first)]);
    if let Some(id) = id {
        label.push(Span::raw(" ".repeat(fill)));
        label.push(Span::styled(id.to_owned(), palette.navy()));
    }
    let hanging = wrapped.map(|row| Line::from(format!("{}{row}", " ".repeat(indent))));
    std::iter::once(Line::from(label)).chain(hanging).collect()
}

/// A speech's words under a plum gutter, with the line's ID at the right of the first row, as a
/// choice's is.
pub(super) fn spoken_rows<'a>(
    text: &str,
    id: Option<&str>,
    width: usize,
    palette: TuiPalette,
) -> Vec<Line<'a>> {
    let id_room = id.map_or(0, |id| id.width() + 2);
    let measure = width.saturating_sub(GUTTER.width() + id_room).max(8);
    let mut rows: Vec<Line<'a>> = wrap_display(text, measure)
        .into_iter()
        .map(|row| Line::from(vec![Span::styled(GUTTER, palette.plum()), Span::raw(row)]))
        .collect();
    if let (Some(id), Some(first)) = (id, rows.first_mut()) {
        let fill = (GUTTER.width() + measure + 2).saturating_sub(first.width());
        first.spans.push(Span::raw(" ".repeat(fill)));
        first
            .spans
            .push(Span::styled(id.to_owned(), palette.navy()));
    }
    rows
}

const GUTTER: &str = "  \u{2502} ";

/// Wrap by terminal display width: CJK and other wide characters take two columns, and a run
/// with no spaces (as in Chinese or Japanese) breaks between characters.
pub(super) fn wrap_display(text: &str, available: usize) -> Vec<String> {
    let mut rows = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        let separator = usize::from(!current.is_empty());
        if current.width() + separator + word.width() <= available {
            if separator == 1 {
                current.push(' ');
            }
            current.push_str(word);
            continue;
        }
        if !current.is_empty() && word.width() <= available {
            rows.push(std::mem::take(&mut current));
            current.push_str(word);
            continue;
        }
        if separator == 1 && current.width() + 1 < available {
            current.push(' ');
        }
        for ch in word.chars() {
            if current.width() + ch.width().unwrap_or(0) > available {
                rows.push(std::mem::take(&mut current));
            }
            current.push(ch);
        }
    }
    if !current.is_empty() {
        rows.push(current);
    }
    rows
}

fn transcript_label_span(
    kind: TuiTranscriptKind,
    messages: &Messages,
    palette: TuiPalette,
) -> Span<'static> {
    let (label, style) = transcript_label(kind, messages, palette);
    Span::styled(label, style)
}

pub(super) fn transcript_label(
    kind: TuiTranscriptKind,
    messages: &Messages,
    palette: TuiPalette,
) -> (String, ratatui::style::Style) {
    let label = match kind {
        TuiTranscriptKind::Line => messages.text(MsgId::TuiTranscriptLine),
        TuiTranscriptKind::Prompt => messages.text(MsgId::TuiTranscriptPrompt),
        TuiTranscriptKind::Choice => messages.text(MsgId::TuiTranscriptChoice),
        TuiTranscriptKind::Condition => messages.text(MsgId::TuiTranscriptCondition),
        TuiTranscriptKind::Effect => messages.text(MsgId::TuiTranscriptEffect),
        TuiTranscriptKind::Ack => messages.text(MsgId::TuiTranscriptAck),
        TuiTranscriptKind::Deferred => messages.text(MsgId::TuiTranscriptDeferred),
        TuiTranscriptKind::End => messages.text(MsgId::TuiTranscriptEnd),
    };
    let style = match kind {
        TuiTranscriptKind::Line => palette.line_label(),
        TuiTranscriptKind::Prompt => palette.prompt_label(),
        TuiTranscriptKind::Choice => palette.choice_label(),
        TuiTranscriptKind::Condition => palette.condition_label(),
        TuiTranscriptKind::Effect | TuiTranscriptKind::Ack | TuiTranscriptKind::Deferred => {
            palette.effect_label()
        }
        TuiTranscriptKind::End => palette.teal(),
    };
    (label, style)
}

/// A speaker's name in capitals, as Writer's margin labels set it.
fn speaker_span(speaker: &str, palette: TuiPalette) -> Span<'static> {
    Span::styled(speaker.to_uppercase(), palette.speaker())
}

pub(super) fn prompt_header_line<'a>(
    kind: TuiTranscriptKind,
    id: Option<&'a str>,
    speaker: Option<&str>,
    messages: &Messages,
    palette: TuiPalette,
) -> Line<'a> {
    let mut spans = vec![match speaker {
        Some(speaker) => speaker_span(speaker, palette),
        None => transcript_label_span(kind, messages, palette),
    }];
    if let Some(id) = id {
        spans.push(Span::raw(" "));
        // A condition prompt's header carries its query, which is read, not referenced.
        let style = if kind == TuiTranscriptKind::Condition {
            palette.plain()
        } else {
            palette.navy()
        };
        spans.push(Span::styled(id.to_owned(), style));
    }
    Line::from(spans)
}

#[cfg(test)]
mod tests;
