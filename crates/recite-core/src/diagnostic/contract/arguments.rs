//! Typed argument signatures shared by first-party diagnostic contracts.
//!
//! Each struct is named after its fields in order. Its fields are the
//! presentation arguments, with the same names and types, so a contract typed
//! by one of these structs cannot be given a missing, extra or mistyped
//! argument.

use super::DiagnosticArgumentSpec;
use super::typed::{DiagnosticArgumentField, DiagnosticContractArguments};
use crate::diagnostic_presentation_record::DiagnosticArguments;

/// Strip the raw-identifier prefix from a stringified field name, so the field
/// `r#type` declares the argument `type`.
const fn argument_name(field: &'static str) -> &'static str {
    match field.as_bytes() {
        [b'r', b'#', ..] => field.split_at(2).1,
        _ => field,
    }
}

/// Declare argument structs whose presentation signature is their field list.
macro_rules! diagnostic_arguments {
    ($(
        $(#[$meta:meta])*
        pub struct $name:ident { $($field:ident: $type:ty),+ $(,)? }
    )*) => {$(
        $(#[$meta])*
        #[derive(Clone, Debug, Eq, PartialEq)]
        pub struct $name {
            $(pub $field: $type,)+
        }

        impl DiagnosticContractArguments for $name {
            const SPECS: &'static [DiagnosticArgumentSpec] = &[$(
                DiagnosticArgumentSpec::new(
                    argument_name(stringify!($field)),
                    <$type as DiagnosticArgumentField>::TYPE,
                )
            ),+];

            fn into_arguments(self) -> DiagnosticArguments {
                DiagnosticArguments::from([$((
                    argument_name(stringify!($field)).to_owned(),
                    self.$field.into_argument_value(),
                )),+])
            }
        }
    )*};
}

diagnostic_arguments! {
pub struct Actual { actual: usize }
pub struct Asset { asset: String }
pub struct AssetSource { asset: String, source: String }
pub struct AssetSourcesCount { asset: String, sources: String, count: usize }
pub struct AssetVersion { asset: String, version: u16 }
pub struct AssetVersionExpected { asset: String, version: u16, expected: u16 }
pub struct BlockCount { block: String, count: usize }
pub struct BlockCountLandmark { block: String, count: usize, landmark: String }
pub struct BlockCountLanguages { block: String, count: usize, languages: String }
pub struct BlockId { block_id: String }
pub struct Character { character: String }
pub struct ChoiceId { choice_id: String }
pub struct ChoiceIdCondition { choice_id: String, condition: String }
pub struct ChoiceIdSceneId { choice_id: String, scene_id: String }
pub struct ChoiceIdStatementKind { choice_id: String, statement_kind: String }
pub struct Condition { condition: String }
pub struct ConditionArgument { condition: String, argument: String }
pub struct ConditionArgumentExpected { condition: String, argument: String, expected: String }
pub struct ConditionArgumentExpectedActual { condition: String, argument: String, expected: String, actual: String }
pub struct ConditionArgumentExpectedConditionParamActual { condition: String, argument: String, expected: String, condition_param: String, actual: String }
pub struct ConditionArgumentExpectedValue { condition: String, argument: String, expected: String, value: String }
pub struct ConditionConditionParam { condition: String, condition_param: String }
pub struct ConditionReason { condition: String, reason: String }
pub struct ConditionReturnType { condition: String, return_type: String }
pub struct Context { context: String }
pub struct ContextSourceText { context: String, source_text: String }
pub struct Detail { detail: String }
pub struct Domain { domain: String }
pub struct DomainContext { domain: String, context: String }
pub struct DomainFieldKind { domain: String, field: String, kind: String }
pub struct DomainKind { domain: String, kind: String }
pub struct DomainPolicy { domain: String, policy: String }
pub struct DomainSelector { domain: String, selector: String }
pub struct EffectMode { effect: String, mode: String }
pub struct EnumMissing { r#enum: String, missing: String }
pub struct Escape { escape: String }
pub struct Expected { expected: usize }
pub struct ExpectedActual { expected: usize, actual: usize }
pub struct Field { field: String }
pub struct FieldCharacter { field: String, character: String }
pub struct FieldName { field: String, name: String }
pub struct Function { function: String }
pub struct FunctionActual { function: String, actual: String }
pub struct FunctionExpectedActual { function: String, expected: usize, actual: usize }
pub struct FunctionArgumentExpectedActual { function: String, argument: String, expected: String, actual: String }
pub struct FunctionArgumentExpectedValue { function: String, argument: String, expected: String, value: String }
pub struct FunctionName { function: String, name: String }
pub struct FunctionNameParameters { function: String, name: String, parameters: String }
pub struct FunctionMode { function: String, mode: String }
pub struct FunctionTypeRef { function: String, type_ref: String }
pub struct Id { id: String }
pub struct Key { key: String }
pub struct KeyDomainSelector { key: String, domain: String, selector: String }
pub struct KeyDomainValue { key: String, domain: String, value: String }
pub struct KeyExpectedActual { key: String, expected: String, actual: String }
pub struct KeyExpectedValue { key: String, expected: String, value: String }
pub struct KeySelector { key: String, selector: String }
pub struct KeyTarget { key: String, target: String }
pub struct InputTypeRef { input: String, type_ref: String }
pub struct Keyword { keyword: String }
pub struct Kind { kind: String }
pub struct KindName { kind: String, name: String }
pub struct Limit { limit: usize }
pub struct Languages { languages: String }
pub struct Line { line: String }
pub struct LineId { line_id: String }
pub struct LineIdStatementKind { line_id: String, statement_kind: String }
pub struct MetadataTarget { metadata: String, target: String }
pub struct MetadataTypeRef { metadata: String, type_ref: String }
pub struct Name { name: String }
pub struct NameCharacter { name: String, character: String }
pub struct Owner { owner: String }
pub struct OwnerDomain { owner: String, domain: String }
pub struct OwnerExpectedActual { owner: String, expected: String, actual: String }
pub struct OwnerExpectedValue { owner: String, expected: String, value: String }
pub struct OwnerKey { owner: String, key: String }
pub struct OwnerKindId { owner: String, kind: String, id: String }
pub struct OwnerName { owner: String, name: String }
pub struct OwnerParameter { owner: String, parameter: String }
pub struct OwnerParameterTypeRef { owner: String, parameter: String, type_ref: String }
pub struct OwnerValue { owner: String, value: String }
pub struct ParameterTypeRef { parameter: String, type_ref: String }
pub struct ParentChild { parent: String, child: String }
pub struct Path { path: String }
pub struct Pattern { pattern: String }
pub struct PatternEnum { pattern: String, r#enum: String }
pub struct ProjectorInput { projector: String, input: String }
pub struct ProjectorInputExpectedKeyActual { projector: String, input: String, expected: String, key: String, actual: String }
pub struct ProjectorInputName { projector: String, input: String, name: String }
pub struct ProjectorInputNameExpectedActual { projector: String, input: String, name: String, expected: String, actual: String }
pub struct ProjectorInputOccurrenceKey { projector: String, input: String, occurrence: String, key: String }
pub struct ProjectorInputTypeRef { projector: String, input: String, type_ref: String }
pub struct ProjectorKey { projector: String, key: String }
pub struct ProjectorKeyTarget { projector: String, key: String, target: String }
pub struct ProjectorOutput { projector: String, output: String }
pub struct ProjectorOutputArgument { projector: String, output: String, argument: String }
pub struct ProjectorOutputBindingTypeRef { projector: String, output: String, binding: String, type_ref: String }
pub struct ProjectorOutputField { projector: String, output: String, field: String }
pub struct ProjectorOutputTarget { projector: String, output: String, target: String }
pub struct ProjectorOutputTemplateId { projector: String, output: String, template_id: String }
pub struct ProjectorOutputTemplateIdArg { projector: String, output: String, template_id: String, arg: String }
pub struct ProjectorOutputTemplateIdName { projector: String, output: String, template_id: String, name: String }
pub struct ProjectorOutputTemplateIdPlaceholder { projector: String, output: String, template_id: String, placeholder: String }
pub struct ProjectorOwnerExpectedRefActual { projector: String, owner: String, expected: String, r#ref: String, actual: String }
pub struct ProjectorOwnerRef { projector: String, owner: String, r#ref: String }
pub struct ProjectorQuery { projector: String, query: String }
pub struct ProjectorQueryActualFunctionExpected { projector: String, query: String, actual: usize, function: String, expected: usize }
pub struct ProjectorQueryFunction { projector: String, query: String, function: String }
pub struct ProjectorReason { projector: String, reason: String }
pub struct Reason { reason: String }
pub struct ReasonName { reason: String, name: String }
pub struct ReasonParameter { reason: String, parameter: String }
pub struct ReasonPlaceholder { reason: String, placeholder: String }
pub struct Reference { reference: String }
pub struct SceneId { scene_id: String }
pub struct SceneIdAsset { scene_id: String, asset: String }
pub struct SceneIdAssetDetail { scene_id: String, asset: String, detail: String }
pub struct SceneIdBlock { scene_id: String, block: String }
pub struct SceneIdParticipant { scene_id: String, participant: String }
pub struct SceneIdParticipantAsset { scene_id: String, participant: String, asset: String }
pub struct Speaker { speaker: String }
pub struct Suggestion { suggestion: String }
pub struct SuggestionCharacter { suggestion: String, character: String }
pub struct SuggestionCharacterExpected { suggestion: String, character: String, expected: String }
pub struct Tag { tag: String }
pub struct TagExpectedActual { tag: String, expected: String, actual: String }
pub struct TagExpectedTag { tag: String, expected_tag: String }
pub struct Target { target: String }
pub struct TemplateId { template_id: String }
/// Findings name the flagged text, the checker rule and its English detail.
pub struct TextRuleDetail { text: String, rule: String, detail: String }
pub struct TypeKind { r#type: String, kind: String }
pub struct TypeValue { r#type: String, value: String }
pub struct Value { value: String }
pub struct Version { version: String }
}
