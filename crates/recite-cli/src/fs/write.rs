use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::error::CliError;

/// Write through a temporary sibling and rename, creating a missing output directory first, as a
/// new project's `build/` usually is.
pub(crate) fn write_staged(output: &Path, contents: &[u8]) -> Result<(), CliError> {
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

/// Writes several files as one change. Every file is staged next to its target first; then each
/// target is moved aside and its staged file put in its place. If any step fails, the files already
/// replaced get their originals back, so either every file changes or none does. A symlinked target
/// is followed, and each replacement keeps its original's permissions.
pub(crate) fn write_staged_together(files: &[(&Path, &[u8])]) -> Result<(), CliError> {
    let mut staged = Vec::with_capacity(files.len());
    for (output, contents) in files {
        match stage(output, contents) {
            Ok(file) => staged.push(file),
            Err(error) => {
                for file in &staged {
                    let _ = fs::remove_file(&file.temp);
                }
                return Err(error);
            }
        }
    }
    let mut replaced = Vec::with_capacity(staged.len());
    for (index, file) in staged.iter().enumerate() {
        if let Err(source) = file.replace() {
            for later in &staged[index..] {
                let _ = fs::remove_file(&later.temp);
            }
            let failed = file.target.clone();
            let unrestored = replaced
                .into_iter()
                .rev()
                .filter_map(|file: &StagedFile| file.restore().err())
                .collect::<Vec<_>>();
            return Err(if unrestored.is_empty() {
                CliError::Write {
                    path: failed,
                    source,
                }
            } else {
                CliError::WriteUnrestored {
                    path: failed,
                    source,
                    backups: unrestored,
                }
            });
        }
        replaced.push(file);
    }
    for file in &replaced {
        if let Some(backup) = &file.backup {
            let _ = fs::remove_file(backup);
        }
    }
    Ok(())
}

/// A file written next to the target it will replace.
struct StagedFile {
    temp: PathBuf,
    /// The file to replace, with symlinks followed.
    target: PathBuf,
    /// Where the original is moved while it is replaced, when there is one.
    backup: Option<PathBuf>,
}

fn stage(output: &Path, contents: &[u8]) -> Result<StagedFile, CliError> {
    let target = fs::canonicalize(output).unwrap_or_else(|_| output.to_owned());
    let original = fs::metadata(&target).ok();
    let temp = staged_output_path(&target);
    let written = fs::write(&temp, contents).and_then(|()| match &original {
        Some(original) => fs::set_permissions(&temp, original.permissions()),
        None => Ok(()),
    });
    if let Err(source) = written {
        let _ = fs::remove_file(&temp);
        return Err(CliError::Write { path: temp, source });
    }
    let backup = original.map(|_| backup_path(&target));
    Ok(StagedFile {
        temp,
        target,
        backup,
    })
}

impl StagedFile {
    fn replace(&self) -> std::io::Result<()> {
        if let Some(backup) = &self.backup {
            fs::rename(&self.target, backup)?;
        }
        fs::rename(&self.temp, &self.target).inspect_err(|_| {
            if let Some(backup) = &self.backup {
                let _ = fs::rename(backup, &self.target);
            }
        })
    }

    /// Puts the original back, or names the target and where its original still is.
    fn restore(&self) -> Result<(), (PathBuf, PathBuf)> {
        let restored = match &self.backup {
            Some(backup) => fs::rename(backup, &self.target),
            None => fs::remove_file(&self.target),
        };
        match (restored, &self.backup) {
            (Err(_), Some(backup)) => Err((self.target.clone(), backup.clone())),
            _ => Ok(()),
        }
    }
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
