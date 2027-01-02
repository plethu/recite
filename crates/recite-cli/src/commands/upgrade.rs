use std::borrow::Cow;
use std::io::Write;
use std::path::{Path, PathBuf};

use clap::Args;
use recite_core::compiled::{FlatAssetError, FlatDialogue};

use crate::error::CliError;
use crate::i18n::{Messages, MsgId};

mod batch;
pub(super) mod files;
mod project;
mod refusal;
mod v0;

pub(crate) use refusal::UpgradeRefusal;

#[derive(Debug, Args)]
pub(crate) struct UpgradeArgs {
    #[arg(value_name = "FILE")]
    input: Option<PathBuf>,
    #[arg(short, long, value_name = "FILE", requires = "input")]
    output: Option<PathBuf>,
    #[arg(id = "asset-dry-run", long = "dry-run")]
    dry_run: bool,
    #[arg(long, value_name = "TOML", conflicts_with = "input")]
    schema_source: Option<PathBuf>,
}

pub(super) fn run(
    args: &UpgradeArgs,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    let Some(input) = args.input.as_deref() else {
        return project::run(
            args.schema_source.as_deref(),
            args.dry_run,
            stderr,
            messages,
        );
    };
    let source = files::Source::read(input)?;
    let (final_bytes, ()) = upgrade_bytes(source.bytes(), input, |_| ())?;
    let target = args.output.as_deref().unwrap_or(input);
    let publication = match (args.output.as_deref(), final_bytes) {
        (Some(output), bytes) => {
            let publication = source.plan_output(output, &bytes)?;
            if !args.dry_run && publication == files::Publication::Create {
                source.publish_new(output, &bytes)?;
            } else {
                source.recheck()?;
                if publication == files::Publication::Unchanged
                    && source.plan_output(output, &bytes)? != files::Publication::Unchanged
                {
                    return Err(UpgradeRefusal::Changed.at(output));
                }
            }
            publication
        }
        (None, Cow::Owned(bytes)) => {
            source.check_replace(args.dry_run)?;
            if args.dry_run {
                source.recheck()?;
            } else {
                source.replace(&bytes)?;
            }
            files::Publication::Replace
        }
        (None, Cow::Borrowed(_)) => {
            source.recheck()?;
            files::Publication::Unchanged
        }
    };
    let publish = !args.dry_run && publication != files::Publication::Unchanged;
    let message = match (publication, args.dry_run) {
        (files::Publication::Unchanged, _) => MsgId::CliAssetUpgradeUnchanged,
        (_, true) => MsgId::CliAssetUpgradePlanned,
        (_, false) => MsgId::CliAssetUpgradeWritten,
    };
    let notice = batch::notice(stderr, messages, message, target);
    // Once the rename commits, a failed status message must not signal a failed upgrade.
    if !publish {
        notice?;
    }
    Ok(())
}

fn upgrade_bytes<'a, T>(
    bytes: &'a [u8],
    path: &Path,
    inspect: impl FnOnce(&FlatDialogue<'_>) -> T,
) -> Result<(Cow<'a, [u8]>, T), CliError> {
    match FlatDialogue::read(bytes) {
        Ok(flat) => Ok((Cow::Borrowed(bytes), inspect(&flat))),
        Err(FlatAssetError::LegacyMessagePack) => v0::convert(bytes, inspect)
            .map(|(flat, inspected)| (Cow::Owned(flat), inspected))
            .map_err(|error| error.at(path)),
        Err(error) => Err(UpgradeRefusal::Flat(error).at(path)),
    }
}

#[cfg(all(test, target_os = "linux"))]
pub(super) fn upgrade_target_for_test(path: &Path) -> Result<(), CliError> {
    run(
        &UpgradeArgs {
            input: Some(path.to_owned()),
            output: None,
            dry_run: false,
            schema_source: None,
        },
        &mut Vec::new(),
        &Messages::load(&crate::i18n::UiLocale::default()).unwrap(),
    )
}
