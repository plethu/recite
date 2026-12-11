//! `prose check --fix`: applying the spelling fixes that leave the writer nothing to choose.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use recite_core::Diagnostic;
use recite_prose::{ProseEdit, ProseFinding, ProseFindingKind};

use super::ProseReport;
use crate::error::CliError;
use crate::fs::{display_path, write_staged};
use crate::i18n::{Messages, MsgId};

/// A spelling finding with exactly one suggestion. Prose edits cover only bytes inside one
/// verbatim prose piece, so applying one never touches an `@id` or markup.
pub(crate) struct SpellingFix {
    /// The finding's diagnostic, which the report drops once the fix is made.
    pub(crate) diagnostic: Diagnostic,
    pub(crate) file: PathBuf,
    /// The source text the edit replaces, as it was when checked.
    pub(crate) original: String,
    pub(crate) edit: ProseEdit,
}

impl SpellingFix {
    /// The fix for `finding` when it is a spelling slip with exactly one suggestion.
    pub(super) fn of(finding: &ProseFinding, file: &Path, source: &str) -> Option<Self> {
        if finding.kind != ProseFindingKind::Spelling {
            return None;
        }
        let [edit] = finding.fixes.as_slice() else {
            return None;
        };
        Some(Self {
            diagnostic: finding.diagnostic.clone(),
            file: file.to_owned(),
            original: source.get(edit.range.clone())?.to_owned(),
            edit: edit.clone(),
        })
    }
}

/// Whether `--fix` writes its edits or only lists them.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum FixMode {
    Apply,
    DryRun,
}

/// Applies (or with `DryRun`, lists) the report's unambiguous fixes, one staged write per file,
/// and returns the report without the findings they fix.
pub(super) fn apply(
    mut report: ProseReport,
    mode: FixMode,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<ProseReport, CliError> {
    let mut by_file = BTreeMap::<PathBuf, Vec<SpellingFix>>::new();
    for fix in std::mem::take(&mut report.unambiguous) {
        by_file.entry(fix.file.clone()).or_default().push(fix);
    }
    let message = match mode {
        FixMode::Apply => MsgId::CliProseFixed,
        FixMode::DryRun => MsgId::CliProseWouldFix,
    };
    let mut fixed = Vec::new();
    for (file, fixes) in by_file {
        let mut source = std::fs::read_to_string(&file).map_err(|source| CliError::Read {
            path: file.clone(),
            source,
        })?;
        let fixes = applicable(fixes, &source);
        for fix in &fixes {
            let line = source[..fix.edit.range.start].matches('\n').count() + 1;
            let text = messages.format(
                message,
                [
                    ("location", format!("{}:{line}", display_path(&file))),
                    ("from", fix.original.clone()),
                    ("to", fix.edit.replacement.clone()),
                ],
            );
            writeln!(stderr, "{text}")?;
            fixed.push(fix.diagnostic.clone());
        }
        if mode == FixMode::Apply && !fixes.is_empty() {
            for fix in fixes.iter().rev() {
                source.replace_range(fix.edit.range.clone(), &fix.edit.replacement);
            }
            write_staged(&file, source.as_bytes())?;
        }
    }
    report
        .diagnostics
        .retain(|diagnostic| !fixed.contains(diagnostic));
    // The offered fixes are numbered by the diagnostics as they were; readable output, the only
    // kind `--fix` writes, doesn't list them.
    report.fixes.clear();
    Ok(report)
}

/// The fixes still matching `source`, in source order, without any that overlap an earlier one.
/// A file changed since it was checked keeps those findings rather than taking a stale edit.
fn applicable(mut fixes: Vec<SpellingFix>, source: &str) -> Vec<SpellingFix> {
    fixes.retain(|fix| source.get(fix.edit.range.clone()) == Some(fix.original.as_str()));
    fixes.sort_by_key(|fix| fix.edit.range.start);
    let mut end = 0;
    fixes.retain(|fix| {
        let clear = fix.edit.range.start >= end;
        if clear {
            end = fix.edit.range.end;
        }
        clear
    });
    fixes
}
