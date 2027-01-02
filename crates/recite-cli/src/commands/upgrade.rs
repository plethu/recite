use std::borrow::Cow;
use std::io::Write;
use std::path::{Path, PathBuf};

use clap::Args;
use recite_core::compiled::{FlatAssetError, FlatDialogue};

use crate::error::CliError;
use crate::fs::display_path;
use crate::i18n::{Messages, MsgId};

mod files;
mod refusal;
mod v0;

pub(crate) use refusal::UpgradeRefusal;

#[derive(Debug, Args)]
pub(crate) struct UpgradeArgs {
    #[arg(value_name = "FILE")]
    input: PathBuf,
    #[arg(short, long, value_name = "FILE")]
    output: Option<PathBuf>,
    #[arg(id = "asset-dry-run", long = "dry-run")]
    dry_run: bool,
}

pub(super) fn run(
    args: &UpgradeArgs,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    let source = files::Source::read(&args.input)?;
    let final_bytes = upgrade_bytes(source.bytes(), &args.input)?;
    let target = args.output.as_deref().unwrap_or(&args.input);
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
    let notice = writeln!(
        stderr,
        "{}",
        messages.format(message, [("path", display_path(target))])
    );
    // Once the rename commits, a failed status message must not signal a failed upgrade.
    if !publish {
        notice?;
    }
    Ok(())
}

fn upgrade_bytes<'a>(bytes: &'a [u8], path: &Path) -> Result<Cow<'a, [u8]>, CliError> {
    match FlatDialogue::read(bytes) {
        Ok(_) => Ok(Cow::Borrowed(bytes)),
        Err(FlatAssetError::LegacyMessagePack) => v0::convert(bytes)
            .map(Cow::Owned)
            .map_err(|error| error.at(path)),
        Err(error) => Err(UpgradeRefusal::Flat(error).at(path)),
    }
}
