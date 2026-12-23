use crate::DocumentVersion;
mod catalogue;
mod setup;
pub use setup::PreviewSetup;
mod provenance;
mod recorded;
pub use provenance::{CatalogueRevision, PreviewCatalogue, PreviewProvenance};
pub use recorded::RecordedRun;

use recite_compiler::compile::{CompileError, CompileInput, CompileOptions, CompileRequest};
use recite_core::{
    ChoiceId,
    compiled::{
        CompiledAssetId, CompiledDialogue, CompilerVersion, SchemaFingerprint, SourceMapId,
        validate_compiled_dialogue,
    },
    schema::ProjectSchema,
};
use recite_runtime::{
    ConditionValue, DialogueChoice, EffectAck, EffectMode,
    preview::{
        PreviewCommand, PreviewConditionRequest, PreviewConditionResult, PreviewEvent,
        PreviewInputs, PreviewSession,
    },
};

use crate::Document;

#[derive(Debug, thiserror::Error)]
pub enum PreviewError {
    #[error(transparent)]
    Value(#[from] recite_core::compiled::CompiledValueError),
    #[error(transparent)]
    Compile(#[from] recite_compiler::compile::CompileError),
    #[error(transparent)]
    Runtime(#[from] recite_runtime::DialogueError),
    #[error(transparent)]
    Preview(#[from] recite_runtime::preview::PreviewError),
    #[error(transparent)]
    Locale(#[from] recite_runtime::localisation::LocaleError),
    #[error("Repair the scene diagnostics before starting a new preview.")]
    InvalidSource,
    #[error("Preview needs condition input before it can continue.")]
    UnsupportedRequest,
}

#[derive(Clone, Debug, Default)]
pub struct PreviewPage {
    pub text: String,
    /// Who speaks the text, as the script names them; none for a speakerless line or a stand-in.
    pub speaker: Option<String>,
    pub choices: Vec<DialogueChoice>,
    pub ended: bool,
    pub effects: Vec<recite_runtime::DialogueEffectRequest>,
    pub condition: Option<PreviewConditionRequest>,
    pub waiting_effect: Option<recite_core::EffectId>,
    /// The text is Writer's own reply prompt, standing in for a prompt with no line, not a line
    /// of the script.
    pub prompt: bool,
}

/// A choice a preview page offers, by its place there.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OfferedChoice(usize);

impl OfferedChoice {
    #[must_use]
    pub const fn new(index: usize) -> Self {
        Self(index)
    }

    pub const fn index(self) -> usize {
        self.0
    }
}

/// What a page offering replies says when its prompt has no line of its own.
pub const REPLY_PROMPT: &str = "Choose a reply";

/// A page a preview has moved past: the lines it showed and the reply chosen after them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewTurn {
    pub text: String,
    pub speaker: Option<String>,
    pub reply: Option<String>,
}

/// The compiled asset remains fixed until an explicit new preview is started.
pub struct Preview {
    session: OwnedPreview,
    block: Option<String>,
    revision: DocumentVersion,
    catalogues: catalogue::TrialCatalogues,
    values: recite_runtime::localisation::InterpolationValues,
    provenance: Option<PreviewProvenance>,
}

self_cell::self_cell! {
    struct OwnedPreview {
        owner: CompiledDialogue,
        #[covariant]
        dependent: PreviewSession,
    }
}

/// Compiles the project as the request captured it, with the dialogue's source catalogue.
pub(crate) fn compile_snapshot(
    request: &crate::PreviewRequest,
) -> Result<(CompiledDialogue, recite_core::po::PotDocument), PreviewError> {
    let snapshot = request.kernel.snapshot();
    let inputs = snapshot
        .documents()
        .iter()
        .map(|input| CompileInput::new(input.key().as_str(), input.source_text()));
    let options = CompileOptions::new(
        CompilerVersion::new("0.1.0")?,
        CompiledAssetId::new("workbench/preview.recitec")?,
        SourceMapId::new("workbench/preview.map")?,
        request.project.schema().map_or(
            SchemaFingerprint::NoSchema,
            ProjectSchema::canonical_fingerprint,
        ),
    );
    let report =
        CompileRequest::new(inputs, options, request.project.schema()).catalogued_model()?;
    let output = report.output.ok_or(PreviewError::InvalidSource)?;
    validate_compiled_dialogue(&output.dialogue)
        .map_err(|error| CompileError::Serialization(error.to_string()))?;
    Ok((output.dialogue, output.catalogue))
}

impl Preview {
    pub fn new(document: &Document) -> Result<Self, PreviewError> {
        Self::at_block(document, None)
    }

    pub fn at_block(document: &Document, block: Option<&str>) -> Result<Self, PreviewError> {
        Self::configured(document, block, PreviewSetup::default())
    }

    pub fn configured(
        document: &Document,
        block: Option<&str>,
        setup: PreviewSetup,
    ) -> Result<Self, PreviewError> {
        crate::PreviewRequest::capture(document, block.map(str::to_owned)).compile(setup)
    }

    pub(crate) fn from_request(
        request: &crate::PreviewRequest,
        block: Option<&str>,
        revision: DocumentVersion,
        setup: PreviewSetup,
    ) -> Result<Self, PreviewError> {
        let trial_options = setup.options();
        let (asset, catalogue) = compile_snapshot(request)?;
        let catalogues =
            catalogue::TrialCatalogues::new(setup.catalogues, &setup.policy, &catalogue)?;
        Ok(Self {
            session: OwnedPreview::try_new(asset, |asset| {
                PreviewSession::new(asset, block, trial_options)
            })?,
            block: block.map(str::to_owned),
            revision,
            catalogues,
            values: setup.values,
            provenance: setup.provenance,
        })
    }

    pub fn trace(&self) -> &recite_runtime::preview::PreviewTrace {
        self.session.borrow_dependent().trace()
    }

    pub fn provenance(&self) -> Option<&PreviewProvenance> {
        self.provenance.as_ref()
    }

    pub fn events(&self) -> &[PreviewEvent] {
        self.session.borrow_dependent().trace().events()
    }

    pub const fn revision(&self) -> DocumentVersion {
        self.revision
    }

    pub fn advance(&mut self, choice: Option<ChoiceId>) -> Result<PreviewPage, PreviewError> {
        self.dispatch(choice.map_or(PreviewCommand::Advance, |choice_id| {
            PreviewCommand::Choose { choice_id }
        }))
    }

    pub fn resolve(
        &mut self,
        request: &PreviewConditionRequest,
        value: ConditionValue,
    ) -> Result<PreviewPage, PreviewError> {
        self.dispatch(PreviewCommand::Resolve {
            request_id: request.id(),
            result: PreviewConditionResult::Value(value),
        })
    }

    pub fn acknowledge(
        &mut self,
        id: recite_core::EffectId,
        ack: EffectAck,
    ) -> Result<PreviewPage, PreviewError> {
        self.dispatch(PreviewCommand::Acknowledge { effect_id: id, ack })
    }

    fn dispatch(&mut self, command: PreviewCommand) -> Result<PreviewPage, PreviewError> {
        let inputs = PreviewInputs::new()
            .with_locale_provider(&self.catalogues)
            .with_interpolation_values(&self.values);
        let output = self
            .session
            .with_dependent_mut(|_, session| session.dispatch(command, inputs));
        let mut page = PreviewPage::default();
        for event in output.events() {
            match event {
                PreviewEvent::Line(line) => {
                    page.text.clone_from(&line.text);
                    page.speaker = line.speaker.as_ref().map(|id| id.as_str().to_owned());
                }
                PreviewEvent::Prompt(prompt) => {
                    page.prompt = prompt.line().is_none();
                    page.speaker = prompt
                        .line()
                        .and_then(|line| line.speaker.as_ref())
                        .map(|id| id.as_str().to_owned());
                    page.text = prompt
                        .line()
                        .map_or_else(|| REPLY_PROMPT.to_owned(), |line| line.text.clone());
                    page.choices = prompt.choices().to_vec();
                }
                PreviewEvent::End { deferred_effects } => {
                    page.effects.clone_from(deferred_effects);
                    "End conversation".clone_into(&mut page.text);
                    page.ended = true;
                }
                PreviewEvent::ChoiceSelected { .. }
                | PreviewEvent::ChoiceAccepted { .. }
                | PreviewEvent::ConditionResult { .. }
                | PreviewEvent::EffectAcknowledged { .. } => {}
                PreviewEvent::ConditionRequested(request) => {
                    page.condition = Some(request.clone());
                }
                PreviewEvent::EffectRequested(effect)
                | PreviewEvent::DeferredEffectScheduled(effect) => {
                    page.text = "Effect requested".into();
                    page.effects.push(effect.clone());
                    if effect.mode == EffectMode::Blocking {
                        page.waiting_effect = Some(effect.id.clone());
                    }
                }
                PreviewEvent::Error(error) => return Err(error.clone().into()),
                _ => return Err(PreviewError::UnsupportedRequest),
            }
        }
        Ok(page)
    }
}
