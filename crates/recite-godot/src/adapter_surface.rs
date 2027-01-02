use std::path::Path;

use recite_adapter::LoadedDialogue;
use recite_core::compiled::DialogueRef;
use recite_runtime::{ConditionExpectedType, ConditionQuery, DialogueArgument};

use crate::adapter_error::{AdapterError, AdapterErrorKind, AdapterResult};

#[derive(Clone, Debug)]
pub struct ReciteDialogueAsset {
    dialogue: LoadedDialogue,
}

impl ReciteDialogueAsset {
    pub fn load_from_bytes(bytes: &[u8]) -> AdapterResult<Self> {
        Ok(LoadedDialogue::from_bytes(bytes)?.into())
    }

    pub fn load_from_path(path: impl AsRef<Path>) -> AdapterResult<Self> {
        let path = path.as_ref();
        let bytes = std::fs::read(path).map_err(|error| {
            AdapterError::with_detail(
                AdapterErrorKind::AssetLoadOrDecode,
                format!("failed to read `{}`: {error}", path.display()),
            )
        })?;
        Self::load_from_vec(bytes)
    }

    pub(crate) fn load_from_vec(bytes: Vec<u8>) -> AdapterResult<Self> {
        Ok(LoadedDialogue::from_vec(bytes)?.into())
    }

    #[must_use]
    pub fn dialogue(&self) -> DialogueRef<'_> {
        self.dialogue.dialogue()
    }

    #[must_use]
    pub fn asset_id(&self) -> &str {
        self.dialogue.asset_id()
    }

    pub fn content_identity(&self) -> AdapterResult<String> {
        self.dialogue.content_identity()
    }

    pub(crate) fn loaded(&self) -> &LoadedDialogue {
        &self.dialogue
    }
}

impl From<LoadedDialogue> for ReciteDialogueAsset {
    fn from(dialogue: LoadedDialogue) -> Self {
        Self { dialogue }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConditionCall<'a> {
    pub(crate) query: ConditionQuery<'a>,
}

impl<'a> ConditionCall<'a> {
    #[must_use]
    pub fn function(self) -> &'a str {
        self.query.function()
    }

    #[must_use]
    pub fn expected_type(self) -> ConditionExpectedType {
        self.query.expected_type()
    }

    pub fn arguments(self) -> impl Iterator<Item = DialogueArgument> + 'a {
        self.query
            .arguments()
            .into_iter()
            .map(DialogueArgument::from)
    }
}

pub use recite_runtime::DialogueEvent as ReciteOutput;
