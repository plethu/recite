//! Source-level AST for Recite dialogue files.
//!
//! These types model parsed source structure before semantic validation. They
//! intentionally allow states such as missing line IDs, unknown block targets,
//! duplicate match arms, or schema-unknown functions because parser output must
//! preserve source faithfully for compiler, CLI, and LSP diagnostics.

mod condition;
mod effect;
mod source;

pub use condition::{
    Argument, ArgumentName, CallArgument, ConditionCall, ConditionExpression, ConditionGroup,
    ConditionUnary,
};
pub use effect::{Effect, EffectMode};
pub use source::{
    Block, BlockReference, Choice, ChoiceAvailabilityReasonOverride, ChoiceAvailabilityRequirement,
    ChoiceEcho, ChoiceInterpolation, ChoiceTarget, ChoiceVisibility, Comment, Divert, DivertTarget,
    END_DIVERT_TARGET, IfBranch, InterpolationBinding, InterpolationType, Line, LineInterpolation,
    MatchArm, MatchBranch, MatchPattern, PLURAL_COUNT_BINDING, PluralInput, SourceFile,
    SourceMetadata, SourceMetadataEntry, SourceMetadataScalar, SourceMetadataValue, SourceText,
    Statement, StatementKind, input_bindings,
};
