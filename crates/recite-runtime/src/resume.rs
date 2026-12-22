//! Resume saved sessions, including against patched compiled assets.
//!
//! A snapshot identifies its position twice: by table indices, valid only
//! for the exact compiled payload it was saved against, and by a resume
//! anchor built from authored block, line and choice IDs. When the payload
//! differs, the anchor relocates the position deterministically or the save
//! falls back with a structured reason. Resume never guesses between
//! ambiguous positions.

mod impact;
mod landmarks;
mod locate;
mod matching;
mod outcome;
mod reload;
mod relocate;

pub use impact::{
    SaveImpactReport, SaveImpactSummary, SavePointImpact, SavePointKind, SavePointOutcome,
    analyze_save_impact, analyze_save_impact_until,
};
pub use outcome::{
    PromptResume, ResumeFallback, ResumeFallbackReason, ResumeLandmark, ResumeLevel, ResumeOptions,
    ResumeReport, SessionResume,
};
pub use reload::reload_session;
pub use relocate::{resume_session, resume_session_messagepack};
