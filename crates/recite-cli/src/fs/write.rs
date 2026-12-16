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

/// Writes several files as one change: every file is staged next to its target before any target
/// is replaced, so running out of space or permission leaves every file as it was.
pub(crate) fn write_staged_together(files: &[(&Path, &[u8])]) -> Result<(), CliError> {
    let mut staged = Vec::with_capacity(files.len());
    let discard = |staged: &[(PathBuf, &Path)]| {
        for (temp_path, _) in staged {
            let _ = fs::remove_file(temp_path);
        }
    };
    for (output, contents) in files {
        let temp_path = staged_output_path(output);
        if let Err(error) = fs::write(&temp_path, contents) {
            let _ = fs::remove_file(&temp_path);
            discard(&staged);
            return Err(CliError::Write {
                path: temp_path,
                source: error,
            });
        }
        staged.push((temp_path, *output));
    }
    for (index, (temp_path, output)) in staged.iter().enumerate() {
        if let Err(error) = fs::rename(temp_path, output) {
            discard(&staged[index..]);
            return Err(CliError::Write {
                path: (*output).to_owned(),
                source: error,
            });
        }
    }
    Ok(())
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
