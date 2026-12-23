//! A change report as readable text, as Markdown for a pull request comment, or as JSON.
//!
//! Text and Markdown share every message and differ only in markup, so the two read alike.

use std::borrow::Borrow;
use std::io::Write;

use recite_compiler::authoring::Changes;
use recite_ui::UiArg;
use serde_json::{Value, json};

use crate::error::CliError;
use crate::i18n::{Messages, MsgId};

use super::{ChangeReport, Changed};

/// IDs a list shows before it says how many more there are, so a large change still fits in one
/// pull request comment.
const LISTED_IDS: usize = 25;

pub(super) fn write_text(
    out: &mut dyn Write,
    messages: &Messages,
    since: &str,
    report: &ChangeReport,
) -> Result<(), CliError> {
    write(out, messages, since, report, Markup::Text)
}

pub(super) fn write_markdown(
    out: &mut dyn Write,
    messages: &Messages,
    since: &str,
    report: &ChangeReport,
) -> Result<(), CliError> {
    write(out, messages, since, report, Markup::Markdown)
}

#[derive(Clone, Copy)]
enum Markup {
    Text,
    Markdown,
}

impl Markup {
    fn code(self, text: &str) -> String {
        match self {
            Self::Text => text.to_owned(),
            Self::Markdown => format!("`{text}`"),
        }
    }

    /// A heading, followed by the blank line Markdown needs before a list.
    fn heading(self, out: &mut dyn Write, depth: usize, text: &str) -> std::io::Result<()> {
        match self {
            Self::Text => writeln!(out, "{text}"),
            Self::Markdown => writeln!(out, "{} {text}\n", "#".repeat(depth)),
        }
    }

    fn item(self, out: &mut dyn Write, text: &str) -> std::io::Result<()> {
        match self {
            Self::Text => writeln!(out, "  {text}"),
            Self::Markdown => writeln!(out, "- {text}"),
        }
    }

    /// `ids` as a list, cut short after [`LISTED_IDS`].
    fn ids<'a>(self, messages: &Messages, ids: impl ExactSizeIterator<Item = &'a str>) -> String {
        let total = ids.len();
        let listed = ids
            .take(LISTED_IDS)
            .map(|id| self.code(id))
            .collect::<Vec<_>>()
            .join(", ");
        if total <= LISTED_IDS {
            return listed;
        }
        messages.format(
            MsgId::CliReportMore,
            [
                ("ids", UiArg::from(listed)),
                ("count", UiArg::from(total - LISTED_IDS)),
            ],
        )
    }
}

fn write(
    out: &mut dyn Write,
    messages: &Messages,
    since: &str,
    report: &ChangeReport,
    markup: Markup,
) -> Result<(), CliError> {
    let heading = messages.format(MsgId::CliReportHeading, [("since", markup.code(since))]);
    markup.heading(out, 3, &heading)?;
    let changed = match report {
        ChangeReport::Unchanged => {
            let line = messages.text(MsgId::CliReportNoChanges);
            return Ok(markup.item(out, &line)?);
        }
        ChangeReport::Changed(changed) => changed,
    };
    for line in summary(messages, changed, markup) {
        markup.item(out, &line)?;
    }
    if !changed.has_fixtures {
        writeln!(out)?;
        writeln!(out, "{}", messages.text(MsgId::CliReportNoFixtures))?;
    }
    if !changed.translations.is_empty() {
        writeln!(out)?;
        markup.heading(out, 4, &messages.text(MsgId::CliReportTranslations))?;
        for work in &changed.translations {
            let line = messages.format(
                MsgId::CliReportCatalog,
                [
                    ("catalog", UiArg::from(markup.code(&work.catalog))),
                    ("count", UiArg::from(work.entries)),
                ],
            );
            markup.item(out, &line)?;
        }
    }
    Ok(())
}

/// One line for each part of the change there is something to say about.
fn summary(messages: &Messages, changed: &Changed, markup: Markup) -> Vec<String> {
    let changes = &changed.changes;
    let mut lines = Vec::new();
    for (message, counts) in [
        (MsgId::CliReportLines, counts(&changes.lines)),
        (MsgId::CliReportChoices, counts(&changes.choices)),
    ] {
        if let Some([added, revised, removed]) = counts {
            lines.push(messages.format(
                message,
                [("added", added), ("revised", revised), ("removed", removed)],
            ));
        }
    }
    let removed = changes
        .lines
        .removed
        .iter()
        .map(|id| id.as_str())
        .chain(changes.choices.removed.iter().map(|id| id.as_str()))
        .collect::<Vec<_>>();
    if !removed.is_empty() {
        lines.push(messages.format(
            MsgId::CliReportRemovedIds,
            [("ids", markup.ids(messages, removed.into_iter()))],
        ));
    }
    if let Some(saves) = changed.saves.as_ref().filter(|saves| saves.total > 0) {
        lines.push(messages.format(
            MsgId::CliReportSaves,
            [("resumed", saves.resumed_points), ("total", saves.total)],
        ));
        if !saves.fallback_blocks.is_empty() {
            let blocks = saves.fallback_blocks.iter().map(String::as_str);
            lines.push(messages.format(
                MsgId::CliReportFallbacks,
                [("blocks", markup.ids(messages, blocks))],
            ));
        }
    }
    if let Some(reach) = &changed.reach {
        if !reach.unreached.is_empty() {
            let ids = reach.unreached.iter().map(String::as_str);
            lines.push(messages.format(
                MsgId::CliReportUnreached,
                [("ids", markup.ids(messages, ids))],
            ));
        }
        if reach.arms_total > 0 {
            lines.push(messages.format(
                MsgId::CliReportArms,
                [("taken", reach.arms_taken), ("total", reach.arms_total)],
            ));
        }
    }
    lines
}

/// Added, revised and removed counts, or none when nothing changed.
fn counts<Id>(changes: &Changes<Id>) -> Option<[usize; 3]> {
    (!changes.is_empty()).then_some([
        changes.added.len(),
        changes.revised.len(),
        changes.removed.len(),
    ])
}

pub(super) fn write_json(
    out: &mut dyn Write,
    since: &str,
    report: &ChangeReport,
) -> Result<(), CliError> {
    let changes = match report {
        ChangeReport::Unchanged => Value::Null,
        ChangeReport::Changed(changed) => changed_json(changed),
    };
    let document = json!({ "format_version": 1, "since": since, "changes": changes });
    serde_json::to_writer_pretty(&mut *out, &document)
        .map_err(|error| CliError::Io(error.into()))?;
    writeln!(out)?;
    Ok(())
}

fn changed_json(changed: &Changed) -> Value {
    json!({
        "lines": changes_json(&changed.changes.lines),
        "choices": changes_json(&changed.changes.choices),
        "saves": changed.saves.as_ref().map(|saves| json!({
            "total": saves.total,
            "resumed": saves.resumed_points,
            "fallback_blocks": saves.fallback_blocks,
        })),
        "reach": changed.reach.as_ref().map(|reach| json!({
            "unreached": reach.unreached,
            "arms_taken": reach.arms_taken,
            "arms_total": reach.arms_total,
        })),
        "translations": changed
            .translations
            .iter()
            .map(|work| json!({ "catalog": work.catalog, "entries": work.entries }))
            .collect::<Vec<_>>(),
    })
}

fn changes_json<Id: Borrow<str>>(changes: &Changes<Id>) -> Value {
    let ids = |ids: &[Id]| {
        ids.iter()
            .map(|id| id.borrow().to_owned())
            .collect::<Vec<_>>()
    };
    json!({
        "added": ids(&changes.added),
        "revised": ids(&changes.revised),
        "removed": ids(&changes.removed),
    })
}
