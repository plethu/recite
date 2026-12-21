use std::io::{self, Write};

use recite_core::compiled::CompiledDialogue;

use crate::dialogue_locale::DialogueTraversalPreview;
use crate::error::CliError;
use crate::i18n::Messages;

use super::plain_ui::{PlainPlayUi, PlainTerminal};
use super::record::{Recording, run_play};

pub(super) fn run_plain_stdio(
    asset: &CompiledDialogue,
    block: &str,
    stdout: &mut dyn Write,
    messages: &Messages,
    dialogue_preview: Option<DialogueTraversalPreview<'_>>,
    recording: Option<&mut Recording<'_>>,
) -> Result<(), CliError> {
    let mut stdin = io::stdin().lock();
    let mut ui = PlainPlayUi::new(&mut stdin, stdout, messages, asset, PlainTerminal::detect());
    run_play(asset, block, dialogue_preview, recording, &mut ui)
}

#[cfg(test)]
mod tests;
