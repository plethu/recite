use std::path::Path;

use recite_core::compiled::CompiledDialogue;
use recite_fixture::RuntimeFixture;

use crate::dialogue_locale::DialoguePreviewConfig;
use crate::error::CliError;

pub(crate) fn materialize_fixture_dialogue(path: &Path) -> Result<CompiledDialogue, CliError> {
    recite_build::materialize_compiled_asset(path).map_err(CliError::from)
}

pub(crate) fn dialogue_preview_from_fixture(
    fixture: &RuntimeFixture,
) -> Result<Option<DialoguePreviewConfig>, CliError> {
    DialoguePreviewConfig::from_fixture(fixture.locale(), fixture.catalogues())
}
