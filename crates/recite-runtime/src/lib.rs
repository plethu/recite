//! Deterministic Recite runtime with no engine dependencies.
//!
//! The runtime consumes compiled dialogue assets from `recite-compiler`, keeps
//! session state separate from game state, evaluates conditions through a
//! caller-provided context, and emits structured events for lines, prompts,
//! effects, and scene completion.
//!
//! Runtime traversal is deliberately side-effect free: effects are requests that
//! the host observes and handles, then acknowledges when required. Session
//! snapshots are structural save data and should be stored or authenticated by
//! the host save system.
//!
//! `recite-adapter` supplies host-independent session ownership and transactional
//! batches. Engine companions build on that crate while preserving the
//! host-agnostic contract in `docs/engine-adapter-contract.md`.
//! Game-developer workflow guides live in the [docs site][guides].
//!
//! [guides]: https://github.com/plethu/recite/tree/main/docs-site/src/content/docs
//!
//! # Example: Start A Session And Handle Events
//!
//! ```
//! # fn compile_asset() -> Result<recite_core::compiled::CompiledDialogue, Box<dyn std::error::Error>> {
//! #     use recite_compiler::{compile::CompileInput, compile::CompileOptions, compile::compile_inputs};
//! #     use recite_core::{
//! #         compiled::{CompiledAssetId, CompilerVersion, SchemaFingerprint, SourceMapId},
//! #     };
//! #     let source = concat!(
//! #         ":: start default\n",
//! #         "> @ycxgk0k\n",
//! #         "  Hello.\n",
//! #         "-> END\n",
//! #     );
//! #     let options = CompileOptions::new(
//! #         CompilerVersion::new("0.0.1")?,
//! #         CompiledAssetId::new("example-dialogue")?,
//! #         SourceMapId::new("example-source-map")?,
//! #         SchemaFingerprint::NoSchema,
//! #     );
//! #     let report = compile_inputs(
//! #         [CompileInput::new("dialogue/start.recite", source)],
//! #         options,
//! #     )?;
//! #     Ok(report.asset.expect("valid source emits an asset").dialogue)
//! # }
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! use recite_runtime::{
//!     DialogueEvent, EmptyDialogueContext, next, start_scene,
//! };
//!
//! let asset = compile_asset()?;
//! let mut session = start_scene(&asset, None)?;
//! let event = next(&asset, &mut session, &EmptyDialogueContext)?;
//!
//! match event {
//!     DialogueEvent::Line(line) => {
//!         assert_eq!(line.id.as_str(), "ycxgk0k");
//!         assert_eq!(line.text, "Hello.");
//!     }
//!     other => panic!("expected line event, got {other:?}"),
//! }
//! # Ok(())
//! # }
//! ```

mod anchor;
mod context;
mod error;
mod event;
mod locale;
pub mod localisation;
pub mod preview;
pub mod resume;
mod session;
mod session_serialization;
mod session_snapshot;
pub mod snapshot;
mod traversal;

pub use context::{
    ConditionArgument, ConditionArguments, ConditionEvaluationError, ConditionEvaluationErrorKind,
    ConditionExpectedType, ConditionQuery, ConditionValue, DialogueContext, EmptyDialogueContext,
};
pub use error::{AssetContentDifference, DialogueError};
pub use event::{
    ChoiceAvailability, ChoiceAvailabilityReason, ChoiceAvailabilityReasonArg,
    ChoiceAvailabilityReasonOrigin, ChoiceAvailabilityReasonTree, ChoiceAvailabilityReasonValue,
    ChoiceEchoMode, ChoiceUnavailability, DialogueChoice, DialogueEffectArgument,
    DialogueEffectMode, DialogueEffectRequest, DialogueEvent, DialogueLine, DialoguePlural,
    DialoguePluralResolution, DialoguePluralResolutionOutcome, EffectAck,
};
pub use session::{DialogueSession, DialogueSessionOptions, SessionTraversal};
pub use traversal::{
    DialogueTrace, LocaleResolution, LocalizedLookupTrace, PluralLineTrace, acknowledge_effect,
    choose, choose_with, next, next_with, start_scene, start_scene_with_options,
};

#[cfg(feature = "bench-support")]
#[doc(hidden)]
pub mod bench_support;
