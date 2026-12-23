use std::borrow::Cow;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use recite_core::keep_byte_order_mark;

use crate::error::CliError;

/// Writes text through a temporary sibling and rename, creating a missing output directory first,
/// as a new project's `build/` usually is. A byte order mark on the file it replaces is kept.
pub(crate) fn write_staged(output: &Path, text: &str) -> Result<(), CliError> {
    write_staged_asset(output, &replacement(output, text)?)
}

/// Writes a compiled asset as [`write_staged`] writes text, but always exactly as given.
pub(crate) fn write_staged_asset(output: &Path, contents: &[u8]) -> Result<(), CliError> {
    if let Some(parent) = output
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent).map_err(|source| CliError::Write {
            path: parent.to_owned(),
            source,
        })?;
    }
    let temp_path = staged_output_path(output);
    if let Err(error) = fs::write(&temp_path, contents) {
        let _ = fs::remove_file(&temp_path);
        return Err(CliError::Write {
            path: temp_path,
            source: error,
        });
    }

    if let Err(error) = fs::rename(&temp_path, output) {
        let _ = fs::remove_file(&temp_path);
        return Err(CliError::Write {
            path: output.to_owned(),
            source: error,
        });
    }

    Ok(())
}

fn replacement<'a>(target: &Path, text: &'a str) -> Result<Cow<'a, [u8]>, CliError> {
    keep_byte_order_mark(target, text.as_bytes()).map_err(|source| CliError::Write {
        path: target.to_owned(),
        source,
    })
}

/// Writes several text files as one change. Every file is staged next to its target, with a backup
/// of the original, before any target is replaced; each staged file then replaces its target in one
/// rename. If any rename fails, the files already replaced get their originals back, so either
/// every file changes or none does. A symlinked target is followed, and each replacement keeps its
/// original's permissions.
pub(crate) fn write_staged_together(files: &[(&Path, &str)]) -> Result<(), CliError> {
    let targets = files
        .iter()
        .map(|(output, _)| fs::canonicalize(output).unwrap_or_else(|_| output.to_path_buf()))
        .collect::<Vec<_>>();
    if let Some(repeated) = targets
        .iter()
        .enumerate()
        .find_map(|(index, target)| targets[..index].contains(target).then_some(target))
    {
        return Err(CliError::Write {
            path: repeated.clone(),
            source: io::Error::new(
                io::ErrorKind::InvalidInput,
                "the file is written twice in one change",
            ),
        });
    }
    let mut staged = Vec::with_capacity(files.len());
    for (target, (_, text)) in targets.into_iter().zip(files) {
        match stage(target, text) {
            Ok(file) => staged.push(file),
            Err(error) => {
                staged.iter().for_each(StagedFile::discard);
                return Err(error);
            }
        }
    }
    for (index, file) in staged.iter().enumerate() {
        if let Err(source) = fs::rename(&file.temp, &file.target) {
            staged[index..].iter().for_each(StagedFile::discard);
            let unrestored = staged[..index]
                .iter()
                .rev()
                .filter_map(|file| file.restore().err())
                .collect::<Vec<_>>();
            let path = file.target.clone();
            return Err(if unrestored.is_empty() {
                CliError::Write { path, source }
            } else {
                CliError::WriteUnrestored {
                    path,
                    source,
                    backups: unrestored,
                }
            });
        }
    }
    for file in &staged {
        if let Some(backup) = &file.backup {
            remove_backup(backup);
        }
    }
    Ok(())
}

/// A file written next to the target it will replace.
struct StagedFile {
    temp: PathBuf,
    /// The file to replace, with symlinks followed.
    target: PathBuf,
    /// A copy of the original, when there is one, kept until every file is replaced.
    backup: Option<PathBuf>,
}

/// Stages a file for `target`, which has its symlinks followed.
fn stage(target: PathBuf, text: &str) -> Result<StagedFile, CliError> {
    let original = fs::metadata(&target).ok();
    let contents = replacement(&target, text)?;
    let temp = staged_output_path(&target);
    let written = fs::write(&temp, &contents).and_then(|()| match &original {
        Some(original) => fs::set_permissions(&temp, original.permissions()),
        None => Ok(()),
    });
    if let Err(source) = written {
        let _ = fs::remove_file(&temp);
        return Err(CliError::Write { path: temp, source });
    }
    let backup = match original {
        None => None,
        Some(_) => {
            let backup = backup_path(&target);
            // A hard link keeps the original without copying it; a copy covers file systems
            // without links. A backup that already exists is never copied over, since it may be
            // the original itself.
            let kept = fs::hard_link(&target, &backup).or_else(|error| {
                if error.kind() == io::ErrorKind::AlreadyExists {
                    Err(error)
                } else {
                    fs::copy(&target, &backup).map(|_| ())
                }
            });
            if let Err(source) = kept {
                let _ = fs::remove_file(&temp);
                return Err(CliError::Write {
                    path: backup,
                    source,
                });
            }
            Some(backup)
        }
    };
    Ok(StagedFile {
        temp,
        target,
        backup,
    })
}

impl StagedFile {
    /// Removes what staging wrote, leaving the target as it was.
    fn discard(&self) {
        let _ = fs::remove_file(&self.temp);
        if let Some(backup) = &self.backup {
            remove_backup(backup);
        }
    }

    /// Puts the original back, or names the target and where its original still is.
    fn restore(&self) -> Result<(), (PathBuf, PathBuf)> {
        match &self.backup {
            Some(backup) => {
                fs::rename(backup, &self.target).map_err(|_| (self.target.clone(), backup.clone()))
            }
            None => {
                let _ = fs::remove_file(&self.target);
                Ok(())
            }
        }
    }
}

fn remove_backup(backup: &Path) {
    let _ = fs::remove_file(backup);
}

fn backup_path(target: &Path) -> PathBuf {
    let file_name = target
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("recite-output");
    target.with_file_name(format!(".{file_name}.{}.orig", std::process::id()))
}

/// Create a file that must not exist yet, and any folders above it.
pub(crate) fn write_new(path: &Path, contents: &[u8]) -> Result<(), CliError> {
    let failed = |source| CliError::Write {
        path: path.to_owned(),
        source,
    };
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(failed)?;
    }
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(failed)?;
    file.write_all(contents).map_err(failed)
}

fn staged_output_path(output: &Path) -> PathBuf {
    let file_name = output
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("recite-output");
    let temp_name = format!(".{file_name}.{}.tmp", std::process::id());

    match output.parent() {
        Some(parent) => parent.join(temp_name),
        None => PathBuf::from(temp_name),
    }
}

#[cfg(test)]
mod tests;
