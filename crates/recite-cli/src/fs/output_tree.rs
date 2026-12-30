//! Plan project-relative paths before staging a conversion.
use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::Path;

use crate::error::CliError;

use super::write_new;

pub(crate) fn validate(
    root: &Path,
    paths: impl IntoIterator<Item = impl AsRef<str>>,
) -> Result<(), CliError> {
    let mut files = BTreeSet::new();
    let mut folders = BTreeSet::new();
    for name in paths {
        let name = name.as_ref();
        let fail = |reason| CliError::Write {
            path: root.join(name),
            source: io::Error::new(io::ErrorKind::InvalidInput, reason),
        };
        if name.split('/').any(|part| matches!(part, "" | "." | ".."))
            || name.contains(['\\', '\0'])
            || !Path::new(name).is_relative()
            || !Path::new(name)
                .components()
                .all(|part| matches!(part, std::path::Component::Normal(_)))
        {
            return Err(fail("expected a project-relative output file path"));
        }
        if name
            .split('/')
            .any(|part| part.len() > recite_config::MAX_PROJECT_NAME_BYTES)
        {
            return Err(fail("a name in this path is too long"));
        }
        let key = name.to_lowercase();
        if folders.contains(&key) || !files.insert(key.clone()) {
            return Err(fail("conflicting project output paths"));
        }
        for (end, _) in key.match_indices('/') {
            let parent = &key[..end];
            if files.contains(parent) {
                return Err(fail("a project output file is an ancestor of this path"));
            }
            folders.insert(parent.to_owned());
        }
    }
    Ok(())
}

pub(crate) fn publish<'a>(
    output: &Path,
    files: impl IntoIterator<Item = (&'a str, &'a [u8])>,
) -> Result<(), CliError> {
    let parent = output
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let failed = |source| CliError::Write {
        path: output.to_owned(),
        source,
    };
    let mut workspace = tempfile::Builder::new();
    workspace.prefix(".recite-conversion-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        workspace.permissions(fs::Permissions::from_mode(0o700));
    }
    let stage = workspace.tempdir_in(parent).map_err(failed)?;
    let project = stage.path().join("project");
    fs::create_dir(&project).map_err(failed)?;
    for (path, contents) in files {
        write_new(&project.join(path), contents).map_err(|error| match error {
            CliError::Write { source, .. } => CliError::Write {
                path: output.join(path),
                source,
            },
            error => error,
        })?;
    }
    recite_config::publication::publish(&project, output).map_err(failed)
}

#[cfg(test)]
mod tests;
