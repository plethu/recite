use recite_runtime::resume::{ResumeFallback, ResumeFallbackReason, ResumeLandmark, ResumeReport};
use serde::Serialize;

use super::HostEffect;
use crate::resume_names::{
    fallback_reason_landmark, fallback_reason_name, landmark_choices, landmark_kind, landmark_line,
    prompt_resume_name, resume_level_name,
};

/// How a restore went, as hosts receive it. Field names follow [`crate::resume_names`] and match
/// Godot's restore dictionary.
#[derive(Serialize)]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(rename = "RestoreReport")
)]
#[serde(tag = "outcome", rename_all = "snake_case")]
#[non_exhaustive]
pub enum HostRestoreReport<'a> {
    Resumed {
        report_format_version: u16,
        level: &'static str,
        block_id: &'a str,
        prompt: &'static str,
        schema_changed: bool,
        compiler_changed: bool,
    },
    Fallback(Box<HostRestoreFallback<'a>>),
}

/// Where a save that couldn't resume left off, so the game can restart sensibly.
#[derive(Serialize)]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(rename = "RestoreFallback")
)]
pub struct HostRestoreFallback<'a> {
    report_format_version: u16,
    reason: &'static str,
    required_level: Option<&'static str>,
    allowed_level: Option<&'static str>,
    reason_landmark: Option<HostLandmark<'a>>,
    block_id: &'a str,
    block_available: bool,
    landmark: Option<HostLandmark<'a>>,
    deferred_effects: Vec<HostEffect>,
    pending_effect: Option<HostEffect>,
    selected_choice_history: Vec<&'a str>,
    locale: Option<&'a str>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "Landmark"))]
struct HostLandmark<'a> {
    kind: &'static str,
    line: Option<&'a str>,
    choices: Vec<&'a str>,
}

impl<'a> HostRestoreReport<'a> {
    /// Bumped when a tag or field changes meaning.
    pub const FORMAT_VERSION: u16 = 0;

    #[must_use]
    pub fn resumed(report: &'a ResumeReport) -> Self {
        Self::Resumed {
            report_format_version: Self::FORMAT_VERSION,
            level: resume_level_name(report.level),
            block_id: report.block_id.as_str(),
            prompt: prompt_resume_name(report.prompt),
            schema_changed: report.schema_changed,
            compiler_changed: report.compiler_changed,
        }
    }

    #[must_use]
    pub fn fallback(fallback: &'a ResumeFallback) -> Self {
        let (required_level, allowed_level) = match &fallback.reason {
            ResumeFallbackReason::LevelRefused { required, allowed } => (
                Some(resume_level_name(*required)),
                Some(resume_level_name(*allowed)),
            ),
            _ => (None, None),
        };
        Self::Fallback(Box::new(HostRestoreFallback {
            report_format_version: Self::FORMAT_VERSION,
            reason: fallback_reason_name(&fallback.reason),
            required_level,
            allowed_level,
            reason_landmark: fallback_reason_landmark(&fallback.reason).map(HostLandmark::new),
            block_id: fallback.block_id.as_str(),
            block_available: fallback.block_available,
            landmark: fallback.landmark.as_ref().map(HostLandmark::new),
            deferred_effects: fallback
                .deferred_effects
                .iter()
                .cloned()
                .map(HostEffect::from)
                .collect(),
            pending_effect: fallback.pending_effect.clone().map(HostEffect::from),
            selected_choice_history: fallback
                .selected_choice_history
                .iter()
                .map(|choice| choice.as_str())
                .collect(),
            locale: fallback.locale.as_ref().map(|locale| locale.as_str()),
        }))
    }
}

impl<'a> HostLandmark<'a> {
    fn new(landmark: &'a ResumeLandmark) -> Self {
        Self {
            kind: landmark_kind(landmark),
            line: landmark_line(landmark),
            choices: landmark_choices(landmark),
        }
    }
}
