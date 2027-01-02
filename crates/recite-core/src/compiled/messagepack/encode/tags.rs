//! MessagePack v0 tagged values shared by the owned and borrowed projections.

use crate::{
    SourcePosition,
    ast::EffectMode,
    compiled::{CompiledAssetEncoding, CompiledDivertTarget, CompiledInspectionEncoding},
};

pub(in crate::compiled) struct MsgAssetEncoding(pub(in crate::compiled) CompiledAssetEncoding);
pub(in crate::compiled) struct MsgInspectionEncoding(
    pub(in crate::compiled) CompiledInspectionEncoding,
);
pub(in crate::compiled) struct MsgSchemaFingerprint<'a>(
    pub(in crate::compiled) Option<MsgFingerprint<'a>>,
);
pub(in crate::compiled) struct MsgFingerprint<'a>(
    pub(in crate::compiled) &'a str,
    pub(in crate::compiled) &'a [u8],
);
pub(in crate::compiled) struct MsgDivertTarget(pub(in crate::compiled) CompiledDivertTarget);
pub(in crate::compiled) struct MsgEffectMode(pub(in crate::compiled) EffectMode);
pub(in crate::compiled) struct MsgSourceSpan<'a>(
    pub(in crate::compiled) &'a str,
    pub(in crate::compiled) SourcePosition,
    pub(in crate::compiled) Option<SourcePosition>,
);

pub(in crate::compiled) use control::{MsgChoiceEcho, MsgMatchPattern, MsgStatementKind};
pub(in crate::compiled) use values::{MsgArgument, MsgScalarValue};
pub(super) use values::{OwnedExpression, owned_value};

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
pub(in crate::compiled) mod values;
