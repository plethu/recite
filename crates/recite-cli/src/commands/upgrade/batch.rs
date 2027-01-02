use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use recite_core::compiled::FlatDialogue;

use super::files::{Snapshot, Source, check_staging_directory};
use super::{UpgradeRefusal, upgrade_bytes};
use crate::commands::project::upgrade::Plan;
use crate::error::CliError;
use crate::fs::display_path;
use crate::i18n::{Messages, MsgId};

pub(super) struct Batch {
    root: PathBuf,
    assets: Vec<Asset>,
    missing: Vec<PathBuf>,
    pub(super) stale: bool,
}

struct Asset {
    path: PathBuf,
    original: Snapshot,
    convert: bool,
}

impl Batch {
    pub(super) fn plan(
        root: &Path,
        paths: impl IntoIterator<Item = PathBuf>,
        mut stale: impl FnMut(&FlatDialogue<'_>, &Path) -> bool,
    ) -> Result<Self, CliError> {
        let targets = paths
            .into_iter()
            .map(|path| target(root, path))
            .collect::<Result<BTreeSet<_>, _>>()?;
        let mut batch = Self {
            root: root.to_owned(),
            assets: Vec::new(),
            missing: Vec::new(),
            stale: false,
        };
        for path in targets {
            let Some(source) = Source::read_if_present(&path)? else {
                batch.missing.push(path);
                continue;
            };
            let (converted, changed) =
                upgrade_bytes(source.bytes(), &path, |asset| stale(asset, &path))?;
            let convert = matches!(converted, Cow::Owned(_));
            drop(converted);
            batch.stale |= changed;
            if convert {
                source.check_replace(true)?;
            }
            let original = source.snapshot(convert)?;
            batch.assets.push(Asset {
                path,
                original,
                convert,
            });
        }
        Ok(batch)
    }

    pub(super) fn run(
        self,
        text: Option<&Plan>,
        dry_run: bool,
        stderr: &mut dyn Write,
        messages: &Messages,
    ) -> Result<(), CliError> {
        let text_targets = text.map(Plan::preflight).transpose()?.unwrap_or_default();
        self.check_aliases(&text_targets)?;
        drop(text_targets);
        if !dry_run {
            for asset in self.assets.iter().filter(|asset| asset.convert) {
                asset.original.check_stage_access(&asset.path)?;
            }
        }

        let mut committed = false;
        let result = (|| {
            let mut reported = false;
            for asset in self.assets.into_iter().filter(|asset| asset.convert) {
                if !dry_run {
                    let path = asset.replace()?;
                    committed = true;
                    let _ = notice(
                        stderr,
                        messages,
                        MsgId::CliAssetUpgradeWritten,
                        relative(&self.root, &path),
                    );
                } else {
                    notice(
                        stderr,
                        messages,
                        MsgId::CliAssetUpgradePlanned,
                        relative(&self.root, &asset.path),
                    )?;
                }
                reported = true;
            }
            if let Some(text) = text {
                if !dry_run && !text.is_empty() {
                    text.preflight()?;
                    text.write()?;
                    committed = true;
                }
                let report = text.report(dry_run, false, stderr, messages);
                reported |= if committed {
                    report.unwrap_or_default()
                } else {
                    report?
                };
            }

            let report = (|| {
                for path in &self.missing {
                    notice(
                        stderr,
                        messages,
                        MsgId::CliAssetUpgradeMissing,
                        relative(&self.root, path),
                    )?;
                }
                if self.stale || text.is_some_and(Plan::changes_build_inputs) {
                    writeln!(
                        stderr,
                        "{}",
                        messages.text(MsgId::CliAssetUpgradeCompileSeparately)
                    )?;
                }
                if !reported && self.missing.is_empty() {
                    writeln!(stderr, "{}", messages.text(MsgId::CliAssetUpgradeNoChanges))?;
                }
                Ok::<_, CliError>(())
            })();
            if !committed {
                report?;
            }
            Ok(())
        })();
        if committed && result.is_err() {
            let _ = writeln!(stderr, "{}", messages.text(MsgId::CliAssetUpgradePartial));
        }
        result
    }

    fn check_aliases(&self, text_targets: &[(PathBuf, same_file::Handle)]) -> Result<(), CliError> {
        let binaries = self
            .assets
            .iter()
            .map(|asset| (&asset.path, asset.original.handle()));
        let mut seen = BTreeMap::<_, Vec<(&PathBuf, &same_file::Handle)>>::new();
        for (path, handle) in
            binaries.chain(text_targets.iter().map(|(path, handle)| (path, handle)))
        {
            // Handle equality still identifies aliases when two identity hashes collide.
            let mut hash = DefaultHasher::new();
            handle.hash(&mut hash);
            let candidates = seen.entry(hash.finish()).or_default();
            if let Some(&(previous, _)) = candidates.iter().find(|&&(_, seen)| seen == handle) {
                return Err(CliError::OutputOverwritesInput {
                    output: path.clone(),
                    input: previous.clone(),
                });
            }
            candidates.push((path, handle));
        }
        for (path, _) in text_targets {
            if let Some(parent) = path.parent() {
                check_staging_directory(parent)?;
            }
        }
        Ok(())
    }
}

impl Asset {
    fn replace(self) -> Result<PathBuf, CliError> {
        let source = Source::read(&self.path)?;
        self.original.verify(&source)?;
        // On Windows the handle recorded during planning must also close before replacement.
        drop(self.original);
        let (bytes, ()) = upgrade_bytes(source.bytes(), &self.path, |_| ())?;
        let Cow::Owned(bytes) = bytes else {
            return Err(UpgradeRefusal::Changed.at(&self.path));
        };
        source.check_replace(false)?;
        source.replace(&bytes)?;
        Ok(self.path)
    }
}

/// Resolve only the directory so the binary publisher still refuses links at the leaf.
fn target(root: &Path, path: PathBuf) -> Result<PathBuf, CliError> {
    let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(UpgradeRefusal::NotRegular.at(&path));
    };
    let directory = match fs::canonicalize(dir) {
        Ok(directory) => directory,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(path),
        Err(source) => return Err(CliError::Read { path, source }),
    };
    if !directory.starts_with(root) {
        return Err(UpgradeRefusal::OutsideProject.at(&path));
    }
    Ok(directory.join(name))
}

fn relative<'a>(root: &Path, path: &'a Path) -> &'a Path {
    path.strip_prefix(root).unwrap_or(path)
}

pub(super) fn notice(
    stderr: &mut dyn Write,
    messages: &Messages,
    message: MsgId,
    path: &Path,
) -> Result<(), CliError> {
    writeln!(
        stderr,
        "{}",
        messages.format(message, [("path", display_path(path))])
    )?;
    Ok(())
}
