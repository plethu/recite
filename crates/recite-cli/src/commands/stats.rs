//! `recite stats`: words per speaker, reading time, and the longest stretches without a choice.

use std::io::Write;

use recite_compiler::authoring::{ScriptStats, WordCount};
use serde_json::{Value, json};

use crate::args::{ReportFormat, StatsArgs};
use crate::error::CliError;
use crate::i18n::{Messages, MsgId};
use recite_ui::UiArg;

use super::script_project::ProjectScript;

pub(super) fn run(
    args: &StatsArgs,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    let project = ProjectScript::load(&args.selection, stderr, messages)?;
    let stats = project.script.stats(args.longest);
    match args.format {
        ReportFormat::Text => write_text(stdout, messages, &project.title, &stats, args.pace)?,
        ReportFormat::Json => {
            serde_json::to_writer_pretty(&mut *stdout, &json_document(&project, &stats, args.pace))
                .map_err(|error| CliError::Io(error.into()))?;
            writeln!(stdout)?;
        }
    }
    Ok(())
}

fn write_text(
    out: &mut dyn Write,
    messages: &Messages,
    title: &str,
    stats: &ScriptStats,
    pace: u32,
) -> Result<(), CliError> {
    writeln!(out, "{title}")?;
    writeln!(
        out,
        "{}",
        messages.format(
            MsgId::CliStatsTotal,
            [
                ("words", UiArg::from(stats.total.words)),
                ("lines", UiArg::from(stats.total.lines)),
                ("time", UiArg::from(duration(messages, stats.total, pace))),
                ("pace", UiArg::from(pace)),
            ],
        )
    )?;
    writeln!(out, "\n{}", messages.text(MsgId::CliStatsSpeakersHeading))?;
    for tally in &stats.speakers {
        let speaker = tally.speaker.as_ref().map_or_else(
            || messages.text(MsgId::CliStatsNoSpeaker),
            |speaker| speaker.label().to_owned(),
        );
        writeln!(
            out,
            "{}",
            messages.format(
                MsgId::CliStatsSpeaker,
                [
                    ("speaker", UiArg::from(speaker)),
                    ("words", UiArg::from(tally.count.words)),
                    ("lines", UiArg::from(tally.count.lines)),
                    ("time", UiArg::from(duration(messages, tally.count, pace))),
                ],
            )
        )?;
    }
    writeln!(
        out,
        "{}",
        messages.format(
            MsgId::CliStatsChoices,
            [
                ("words", UiArg::from(stats.choices.words)),
                ("count", UiArg::from(stats.choices.lines)),
            ],
        )
    )?;
    writeln!(out, "\n{}", messages.text(MsgId::CliStatsStretchesHeading))?;
    if stats.stretches.is_empty() {
        writeln!(out, "{}", messages.text(MsgId::CliStatsNoStretches))?;
    }
    for stretch in &stats.stretches {
        writeln!(
            out,
            "{}",
            messages.format(
                MsgId::CliStatsStretch,
                [
                    ("first", UiArg::from(stretch.first.as_str())),
                    ("last", UiArg::from(stretch.last.as_str())),
                    ("block", UiArg::from(stretch.block.as_str())),
                    ("lines", UiArg::from(stretch.count.lines)),
                    ("words", UiArg::from(stretch.count.words)),
                    ("time", UiArg::from(duration(messages, stretch.count, pace))),
                ],
            )
        )?;
    }
    Ok(())
}

/// Reading time as minutes and seconds, or seconds alone under a minute.
fn duration(messages: &Messages, count: WordCount, pace: u32) -> String {
    let seconds = count.seconds_at(pace);
    if seconds < 60 {
        messages.format(MsgId::CliStatsSeconds, [("seconds", UiArg::from(seconds))])
    } else {
        messages.format(
            MsgId::CliStatsMinutes,
            [
                ("minutes", UiArg::from(seconds / 60)),
                ("seconds", UiArg::from(seconds % 60)),
            ],
        )
    }
}

fn json_document(project: &ProjectScript, stats: &ScriptStats, pace: u32) -> Value {
    let count = |count: WordCount| {
        json!({
            "lines": count.lines,
            "words": count.words,
            "seconds": count.seconds_at(pace),
        })
    };
    json!({
        "format_version": 1,
        "locale": project.locale,
        "words_per_minute": pace,
        "total": count(stats.total),
        "speakers": stats.speakers.iter().map(|tally| json!({
            "id": tally.speaker.as_ref().map(|speaker| &speaker.id),
            "name": tally.speaker.as_ref().and_then(|speaker| speaker.name.as_ref()),
            "count": count(tally.count),
        })).collect::<Vec<_>>(),
        "choices": count(stats.choices),
        "stretches": stats.stretches.iter().map(|stretch| json!({
            "block": stretch.block,
            "first": stretch.first,
            "last": stretch.last,
            "count": count(stretch.count),
        })).collect::<Vec<_>>(),
    })
}
