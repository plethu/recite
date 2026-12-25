use recite_runtime::resume::ResumeReport;
use serde::Serialize;

use crate::resume_names::{fallback_reason_name, prompt_resume_name, resume_level_name};
use crate::{ReloadFallback, ReloadOutcome};

/// How a reload went, as hosts receive it.
#[derive(Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "ReloadReport"))]
#[serde(tag = "outcome", rename_all = "snake_case")]
#[non_exhaustive]
pub enum HostReloadReport<'a> {
    Unchanged {
        report_format_version: u16,
    },
    Reloaded {
        report_format_version: u16,
        level: &'static str,
        block_id: &'a str,
        prompt: &'static str,
    },
    Fallback {
        report_format_version: u16,
        reason: &'static str,
        block_id: &'a str,
        block_available: bool,
    },
}

impl<'a> HostReloadReport<'a> {
    /// Bumped when a tag or field changes meaning.
    pub const FORMAT_VERSION: u16 = 0;

    #[must_use]
    pub fn new<T>(outcome: &'a ReloadOutcome<T>) -> Self {
        match outcome {
            ReloadOutcome::Unchanged => Self::Unchanged {
                report_format_version: Self::FORMAT_VERSION,
            },
            ReloadOutcome::Reloaded { report, .. } => Self::reloaded(report),
            ReloadOutcome::Fallback(fallback) => Self::fallback(fallback),
        }
    }

    fn reloaded(report: &'a ResumeReport) -> Self {
        Self::Reloaded {
            report_format_version: Self::FORMAT_VERSION,
            level: resume_level_name(report.level),
            block_id: report.block_id.as_str(),
            prompt: prompt_resume_name(report.prompt),
        }
    }

    fn fallback(fallback: &'a ReloadFallback) -> Self {
        Self::Fallback {
            report_format_version: Self::FORMAT_VERSION,
            reason: fallback_reason_name(&fallback.reason),
            block_id: fallback.block_id.as_str(),
            block_available: fallback.block_available,
        }
    }
}
