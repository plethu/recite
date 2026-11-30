//! MessagePack v0 tagged-value encoders, keyed by the `crate::compiled::wire` tag constants.

use crate::{
    ScalarValue, SourceSpan, Value, compiled::CompiledArgument, compiled::CompiledAssetEncoding,
    compiled::CompiledChoiceEcho, compiled::CompiledConditionCall,
    compiled::CompiledConditionExpression, compiled::CompiledDivertTarget,
    compiled::CompiledEffectMode, compiled::CompiledInspectionEncoding,
    compiled::CompiledMatchPattern, compiled::CompiledStatementKind, compiled::SchemaFingerprint,
};
pub(super) struct MsgAssetEncoding(pub(super) CompiledAssetEncoding);
pub(super) struct MsgInspectionEncoding(pub(super) CompiledInspectionEncoding);
pub(super) struct MsgSchemaFingerprint<'a>(pub(super) &'a SchemaFingerprint);
pub(super) struct MsgFingerprint<'a>(pub(super) &'a crate::compiled::ContentFingerprint);
pub(super) struct MsgStatementKind<'a>(pub(super) &'a CompiledStatementKind);
pub(super) struct MsgMatchPattern<'a>(pub(super) &'a CompiledMatchPattern);
pub(crate) struct MsgDivertTarget<'a>(pub(crate) &'a CompiledDivertTarget);
pub(crate) struct MsgChoiceEcho<'a>(pub(crate) &'a CompiledChoiceEcho);
pub(super) struct MsgEffectMode(pub(super) CompiledEffectMode);
pub(crate) struct MsgConditionExpression<'a>(pub(crate) &'a CompiledConditionExpression);
pub(super) struct MsgConditionCall<'a>(pub(super) &'a CompiledConditionCall);
pub(super) struct MsgArgument<'a>(pub(super) &'a CompiledArgument);
pub(super) struct MsgValue<'a>(pub(super) &'a Value);
pub(super) struct MsgScalarValue<'a>(pub(super) &'a ScalarValue);
pub(super) struct MsgSourceSpan<'a>(pub(super) &'a SourceSpan);

macro_rules! serialize_tagged {
    ($serializer:expr, $tag:expr, $payload:expr) => {{
        let mut tuple =
            $serializer.serialize_tuple(crate::compiled::V0_TAGGED_VALUE_FIELDS as usize)?;
        tuple.serialize_element(&$tag)?;
        tuple.serialize_element(&$payload)?;
        tuple.end()
    }};
}

mod control;
mod values;
