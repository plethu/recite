use recite_core::{
    ast::InterpolationType,
    compiled::{CompiledAssetDecodeError, CompiledInterpolationBinding},
};
use serde::Deserialize;

#[derive(Deserialize)]
pub(super) struct MsgInterpolationBinding(pub(super) String, pub(super) String, pub(super) String);

impl TryFrom<MsgInterpolationBinding> for CompiledInterpolationBinding {
    type Error = CompiledAssetDecodeError;

    fn try_from(value: MsgInterpolationBinding) -> Result<Self, Self::Error> {
        let Some(value_type) = InterpolationType::from_spelling(&value.2) else {
            return Err(CompiledAssetDecodeError::MalformedAsset(format!(
                "unknown interpolation type `{}`",
                value.2
            )));
        };
        Ok(Self {
            name: value.0,
            value: value.1,
            value_type,
        })
    }
}
