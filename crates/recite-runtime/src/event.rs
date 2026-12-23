use recite_core::{
    AvailabilityReasonId, ChoiceId, EffectId, LineId, MetadataEntry, ScalarValue, SourceSpan,
    SpeakerId, compiled::CompiledArgument,
};

use crate::locale::{LocaleMatch, PluralResolutionAttempt};

/// The runtime reports the language's own effect mode; it has no copy.
pub use recite_core::ast::EffectMode;

/// Structured output emitted by runtime traversal.
///
/// Exhaustive on purpose: each kind decides what the host does next, so a host that skipped an
/// unknown kind would drop content or stall traversal. Adding a kind is a breaking change.
#[derive(Clone, Debug, PartialEq)]
// ast-grep-ignore: rust-public-enum-growth -- hosts must handle every event kind.
pub enum DialogueEvent {
    Line(DialogueLine),
    Prompt {
        line: Option<DialogueLine>,
        choices: Vec<DialogueChoice>,
    },
    Effect(DialogueEffectRequest),
    End {
        deferred_effects: Vec<DialogueEffectRequest>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct DialogueLine {
    pub id: LineId,
    pub source_text: String,
    pub text: String,
    pub speaker: Option<SpeakerId>,
    pub metadata: Vec<MetadataEntry>,
    pub plural: Option<DialoguePlural>,
}

/// Structured plural provenance attached to a delivered line.
///
/// This contains source forms and resolution metadata only. Localized
/// templates remain available through [`crate::DialogueTrace`].
#[derive(Clone, Debug, PartialEq)]
pub struct DialoguePlural {
    pub singular_source_text: String,
    pub plural_source_text: String,
    pub count: i64,
    // ast-grep-ignore: rust-usize-identity, rust-numeric-identities — compatibility: a published signature
    pub selected_arm: usize,
    pub resolution: DialoguePluralResolution,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DialoguePluralResolution {
    pub attempts: Vec<PluralResolutionAttempt>,
    pub outcome: DialoguePluralResolutionOutcome,
}

impl DialoguePluralResolution {
    /// The catalogue entry that supplied a translation, when reported.
    #[must_use]
    pub const fn matched(&self) -> Option<&LocaleMatch> {
        self.outcome.matched()
    }
}

/// How the delivered plural arm ([`DialoguePlural::selected_arm`]) was chosen.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DialoguePluralResolutionOutcome {
    /// A catalogue translation supplied the arm. `matched` names its entry
    /// when the provider reports one.
    Translated { matched: Option<LocaleMatch> },
    /// No translation matched, so English's binary rule chose a source form.
    EnglishSourceFallback,
}

/// Projections onto the flat record that saved and host-facing formats keep:
/// the selected arm appears as exactly one of the matched or source-fallback
/// arm, beside the outcome's snake-case name.
impl DialoguePluralResolutionOutcome {
    /// The catalogue entry that supplied a translation, when reported.
    #[must_use]
    pub const fn matched(&self) -> Option<&LocaleMatch> {
        match self {
            Self::Translated { matched } => matched.as_ref(),
            Self::EnglishSourceFallback => None,
        }
    }

    #[must_use]
    // ast-grep-ignore: rust-usize-identity, rust-numeric-identities — compatibility: a published signature
    pub const fn matched_arm(&self, selected_arm: usize) -> Option<usize> {
        match self {
            Self::Translated { .. } => Some(selected_arm),
            Self::EnglishSourceFallback => None,
        }
    }

    #[must_use]
    // ast-grep-ignore: rust-usize-identity, rust-numeric-identities — compatibility: a published signature
    pub const fn source_fallback_arm(&self, selected_arm: usize) -> Option<usize> {
        match self {
            Self::Translated { .. } => None,
            Self::EnglishSourceFallback => Some(selected_arm),
        }
    }

    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Translated { .. } => "translated",
            Self::EnglishSourceFallback => "english_source_fallback",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DialogueChoice {
    pub id: ChoiceId,
    pub source_text: String,
    pub text: String,
    pub metadata: Vec<MetadataEntry>,
    pub availability: ChoiceAvailability,
    pub echo: ChoiceEchoMode,
}

/// Whether a choice may be selected, with the reasons it may not.
#[derive(Clone, Debug, PartialEq)]
pub enum ChoiceAvailability {
    Available,
    Unavailable(Box<ChoiceUnavailability>),
}

/// Why a choice is unavailable. Either reason may be absent when the
/// requirement names no reason.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChoiceUnavailability {
    pub primary_reason: Option<ChoiceAvailabilityReason>,
    pub reason_tree: Option<ChoiceAvailabilityReasonTree>,
}

impl ChoiceAvailability {
    #[must_use]
    pub fn unavailable(
        primary_reason: Option<ChoiceAvailabilityReason>,
        reason_tree: Option<ChoiceAvailabilityReasonTree>,
    ) -> Self {
        Self::Unavailable(Box::new(ChoiceUnavailability {
            primary_reason,
            reason_tree,
        }))
    }

    #[must_use]
    pub const fn is_available(&self) -> bool {
        matches!(self, Self::Available)
    }

    #[must_use]
    pub fn primary_reason(&self) -> Option<&ChoiceAvailabilityReason> {
        match self {
            Self::Available => None,
            Self::Unavailable(reasons) => reasons.primary_reason.as_ref(),
        }
    }

    #[must_use]
    pub fn reason_tree(&self) -> Option<&ChoiceAvailabilityReasonTree> {
        match self {
            Self::Available => None,
            Self::Unavailable(reasons) => reasons.reason_tree.as_ref(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChoiceAvailabilityReason {
    pub id: AvailabilityReasonId,
    pub source_text: String,
    pub text: String,
    pub origin: Option<ChoiceAvailabilityReasonOrigin>,
    pub args: Vec<ChoiceAvailabilityReasonArg>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ChoiceAvailabilityReasonOrigin {
    ConditionCall {
        function: String,
        args: Vec<DialogueArgument>,
    },
    RequirementExpression {
        source_text: String,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChoiceAvailabilityReasonArg {
    pub name: String,
    pub value: DialogueArgument,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ChoiceAvailabilityReasonTree {
    All(Vec<ChoiceAvailabilityReasonTree>),
    Any(Vec<ChoiceAvailabilityReasonTree>),
    Reason(ChoiceAvailabilityReason),
    RequirementSourceText(String),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ChoiceEchoMode {
    None,
    SelectedText,
    ExplicitLine(LineId),
}

#[derive(Clone, Debug, PartialEq)]
pub struct DialogueEffectRequest {
    pub id: EffectId,
    pub mode: EffectMode,
    pub function: String,
    pub args: Vec<DialogueArgument>,
    pub source_span: SourceSpan,
}

/// An owned argument value passed to a host: an effect argument, an
/// unavailable-choice reason argument or a preview condition argument.
///
/// [`ConditionArgument`](crate::ConditionArgument) is the borrowed view of the
/// same shape.
#[derive(Clone, Debug, PartialEq)]
pub enum DialogueArgument {
    Identifier(String),
    String(String),
    Integer(i64),
    Float(f64),
    Boolean(bool),
}

impl From<&ScalarValue> for DialogueArgument {
    fn from(value: &ScalarValue) -> Self {
        match value {
            ScalarValue::String(value) => Self::String(value.clone()),
            ScalarValue::Integer(value) => Self::Integer(*value),
            ScalarValue::Float(value) => Self::Float(*value),
            ScalarValue::Boolean(value) => Self::Boolean(*value),
        }
    }
}

impl From<&CompiledArgument> for DialogueArgument {
    fn from(argument: &CompiledArgument) -> Self {
        match argument {
            CompiledArgument::Identifier(value) => Self::Identifier(value.clone()),
            CompiledArgument::Value(value) => value.into(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EffectAck {
    Completed,
    Failed { reason: String },
}
