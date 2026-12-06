use ratatui::style::Modifier;
use ratatui::text::{Line, Span};

use crate::i18n::{Messages, MsgId};
use crate::tui::{Keymap, TextBuffer, TuiPalette};

use unicode_width::UnicodeWidthStr;

use super::super::state::{
    TuiChoiceRow, TuiDeferredEffectRow, TuiDeferredQueueState, TuiPrompt, TuiState,
    TuiTranscriptKind,
};
use super::transcript::{prompt_header_line, spoken_rows};

pub(super) fn render_prompt<'a>(
    prompt: &'a TuiPrompt,
    repeat_line: bool,
    keymap: Keymap,
    width: u16,
    messages: &'a Messages,
    palette: TuiPalette,
) -> Vec<Line<'a>> {
    match prompt {
        TuiPrompt::None => vec![Line::from(Span::styled(
            messages.text(MsgId::TuiWaiting),
            palette.teal(),
        ))],
        TuiPrompt::Finished { .. } => vec![Line::from("")],
        TuiPrompt::Condition {
            query,
            interaction,
            selected,
            ..
        } => {
            vec![
                prompt_header_line(
                    TuiTranscriptKind::Condition,
                    Some(query.as_str()),
                    None,
                    messages,
                    palette,
                ),
                condition_row(*selected, true, keymap, messages, palette),
                condition_row(!*selected, false, keymap, messages, palette),
                command_line(interaction.command(), palette),
            ]
        }
        TuiPrompt::EnumCondition {
            query,
            variants,
            accepts_other_variants,
            input,
            interaction,
        } => {
            let hint = match (variants.is_empty(), *accepts_other_variants) {
                (true, _) => messages.text(MsgId::TuiEnumConditionHint),
                (false, open) => messages.format(
                    if open {
                        MsgId::TuiEnumConditionOpenHint
                    } else {
                        MsgId::TuiEnumConditionVariantsHint
                    },
                    [("variants", variants.join(", "))],
                ),
            };
            vec![
                prompt_header_line(
                    TuiTranscriptKind::Condition,
                    Some(query.as_str()),
                    None,
                    messages,
                    palette,
                ),
                Line::from(hint),
                input_line(
                    messages.text(MsgId::TuiInputEnumVariant),
                    input,
                    interaction.command(),
                    palette,
                ),
            ]
        }
        // The transcript's last line already names the effect and its mode.
        TuiPrompt::Effect {
            input, interaction, ..
        } => {
            vec![if interaction.command().is_empty() {
                Line::from(Span::styled(
                    messages.text(MsgId::TuiAckEnterHint),
                    palette.emphasis(),
                ))
            } else {
                input_line(
                    messages.text(MsgId::TuiInputAck),
                    input,
                    interaction.command(),
                    palette,
                )
            }]
        }
        TuiPrompt::Choice {
            line,
            choices,
            selected,
            interaction,
            ..
        } => {
            let mut lines = Vec::new();
            if let Some(line) = line {
                lines.push(prompt_header_line(
                    TuiTranscriptKind::Prompt,
                    None,
                    line.speaker.as_deref(),
                    messages,
                    palette,
                ));
                if repeat_line {
                    lines.extend(spoken_rows(
                        line.text.as_str(),
                        Some(line.id.as_str()),
                        width as usize,
                        palette,
                    ));
                }
            } else {
                lines.push(prompt_header_line(
                    TuiTranscriptKind::Prompt,
                    None,
                    None,
                    messages,
                    palette,
                ));
            }
            let selected_index = choices.get(*selected).map(|choice| choice.index);
            for choice in choices.iter().filter(|choice| choice.is_visible) {
                let style = if choice.is_available {
                    palette.plain()
                } else {
                    palette.disabled()
                };
                let is_selected = Some(choice.index) == selected_index;
                let marker = if is_selected { ">" } else { " " };
                let choice_chrome_style = palette.choice_chrome(is_selected, choice.is_available);
                let text_style = if is_selected {
                    style.add_modifier(Modifier::BOLD)
                } else {
                    style
                };
                let text = choice_text(choice, messages);
                let (rows, measure) = choice_text_rows(&text, &choice.id, width);
                for (row_index, row) in rows.into_iter().enumerate() {
                    if row_index == 0 {
                        let gap = measure.saturating_sub(row.width()) + 2;
                        lines.push(Line::from(vec![
                            Span::styled(marker, choice_chrome_style),
                            Span::raw(" "),
                            Span::styled(format!("{:>2}", choice.index), choice_chrome_style),
                            Span::raw("  "),
                            Span::styled(row, text_style),
                            Span::raw(" ".repeat(gap)),
                            Span::styled(
                                choice.id.clone(),
                                if choice.is_available {
                                    palette.navy()
                                } else {
                                    palette.disabled()
                                },
                            ),
                        ]));
                    } else {
                        lines.push(Line::from(vec![
                            Span::raw(" ".repeat(CHOICE_LEAD)),
                            Span::styled(row, text_style),
                        ]));
                    }
                }
            }
            lines.push(command_line(interaction.command(), palette));
            lines
        }
    }
}

/// Marker, number and their gaps before a choice's words.
const CHOICE_LEAD: usize = 6;
/// Wide terminals keep this measure so a choice's ID stays near its words.
const MAX_MEASURE: usize = 100;

/// A choice's words with any unavailable reason, as one wrappable sentence.
pub(super) fn choice_text(choice: &TuiChoiceRow, messages: &Messages) -> String {
    let suffix = choice
        .unavailable_reason
        .as_deref()
        .filter(|reason| !reason.is_empty())
        .map(|reason| {
            messages.format(
                MsgId::TuiChoiceUnavailableReason,
                [("reason", reason.to_owned())],
            )
        })
        .or_else(|| (!choice.is_available).then(|| messages.text(MsgId::TuiChoiceUnavailable)));
    // Fluent trims a message's leading space, so the separator lives here.
    match suffix {
        Some(suffix) => format!("{} {suffix}", choice.text),
        None => choice.text.clone(),
    }
}

/// The words wrapped under their own column, with the ID's column kept clear on the first row;
/// a narrow terminal wraps the words rather than dropping a choice or splitting its ID.
pub(super) fn choice_text_rows(text: &str, id: &str, width: u16) -> (Vec<String>, usize) {
    let width = usize::from(width).min(MAX_MEASURE);
    let measure = width.saturating_sub(CHOICE_LEAD + id.width() + 2).max(12);
    let rows = super::transcript::wrap_display(text, measure);
    if rows.is_empty() {
        (vec![String::new()], measure)
    } else {
        (rows, measure)
    }
}

pub(super) fn render_deferred_queue<'a>(
    state: &'a TuiState,
    messages: &'a Messages,
) -> Vec<Line<'a>> {
    let status = match state.deferred_queue_state {
        Some(TuiDeferredQueueState::Ready) => messages.text(MsgId::TuiDeferredQueueReadyAtEnd),
        Some(TuiDeferredQueueState::Scheduled) | None => {
            messages.text(MsgId::TuiDeferredQueueScheduled)
        }
    };
    let mut lines = vec![Line::from(vec![
        Span::styled(
            messages.text(MsgId::TuiDeferredQueueTitle),
            state.palette.emphasis(),
        ),
        Span::raw(" "),
        Span::styled(status, state.palette.teal()),
    ])];
    lines.extend(
        state
            .deferred_queue
            .iter()
            .map(|effect| deferred_queue_row(effect, state.palette))
            .take(5),
    );
    lines
}

fn deferred_queue_row(effect: &TuiDeferredEffectRow, palette: TuiPalette) -> Line<'_> {
    Line::from(vec![
        Span::styled("  ", palette.teal()),
        Span::styled(effect.id.as_str(), palette.teal()),
        Span::raw(" "),
        Span::raw(effect.function.as_str()),
        Span::raw(" "),
        Span::raw(effect.args.as_str()),
    ])
}

fn condition_row<'a>(
    is_selected: bool,
    value: bool,
    keymap: Keymap,
    messages: &'a Messages,
    palette: TuiPalette,
) -> Line<'a> {
    let marker_style = if is_selected {
        palette.selected_marker()
    } else {
        palette.teal()
    };
    let label = match (keymap, value) {
        (Keymap::Standard, true) => messages.text(MsgId::TuiConditionYesShortcutRow),
        (Keymap::Standard, false) => messages.text(MsgId::TuiConditionNoShortcutRow),
        (_, true) => messages.text(MsgId::TuiConditionYesRow),
        (_, false) => messages.text(MsgId::TuiConditionNoRow),
    };
    Line::from(vec![
        Span::styled(if is_selected { ">" } else { " " }, marker_style),
        Span::raw(" "),
        Span::raw(label),
    ])
}

fn command_line(command: &str, palette: TuiPalette) -> Line<'_> {
    if command.is_empty() {
        return Line::from("");
    }
    Line::from(vec![
        Span::styled(":", palette.teal()),
        Span::raw(command.to_owned()),
    ])
}

fn input_line<'a>(
    label: String,
    input: &'a TextBuffer,
    command: &str,
    palette: TuiPalette,
) -> Line<'a> {
    if !command.is_empty() {
        return Line::from(vec![
            Span::styled(":", palette.teal()),
            Span::raw(command.to_owned()),
        ]);
    }
    // The caret and a drawn cursor mark where typing goes; the terminal's own cursor is hidden.
    Line::from(vec![
        Span::styled(label, palette.teal()),
        Span::raw(" "),
        Span::styled(">", palette.emphasis()),
        Span::raw(" "),
        Span::raw(input.as_str()),
        Span::styled(" ", palette.plain().add_modifier(Modifier::REVERSED)),
    ])
}
