//! Publish the fixed project tree in an editor's private conversion workspace.

use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use clap::Args;
use recite_config::publication::publish;

#[derive(Debug, Args)]
pub(crate) struct PublishConversionArgs {
    /// Private conversion workspace containing the staged project.
    workspace: PathBuf,
    /// New folder next to the workspace.
    destination: PathBuf,
}

pub(super) fn run(args: PublishConversionArgs, stdout: &mut dyn Write) -> io::Result<()> {
    let PublishConversionArgs {
        workspace,
        destination,
    } = args;
    let (staged, output) = paths(&workspace, &destination)?;
    publish(&staged, &output)?;
    writeln!(stdout, "conversion-published")
}

fn paths(workspace: &Path, destination: &Path) -> io::Result<(PathBuf, PathBuf)> {
    let invalid_workspace =
        || io::Error::new(io::ErrorKind::InvalidInput, "invalid conversion workspace");
    let Some(name) = workspace.file_name() else {
        return Err(invalid_workspace());
    };
    let valid_name = name
        .to_str()
        .and_then(|name| name.strip_prefix(".recite-conversion-"))
        .is_some_and(|suffix| {
            suffix.len() == 6 && suffix.bytes().all(|byte| byte.is_ascii_alphanumeric())
        });
    if !valid_name || !workspace.is_absolute() || workspace.parent() != destination.parent() {
        return Err(invalid_workspace());
    }
    let (Some(parent), Some(output_name)) = (destination.parent(), destination.file_name()) else {
        return Err(invalid_workspace());
    };

    let parent = fs::canonicalize(parent)?;
    let output = parent.join(output_name);
    if output.parent() != Some(parent.as_path()) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "destination must be next to the conversion workspace",
        ));
    }
    let workspace = parent.join(name);
    let metadata = fs::symlink_metadata(&workspace)?;
    if !metadata.is_dir() {
        return Err(invalid_workspace());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o077 != 0 {
            return Err(invalid_workspace());
        }
    }
    let staged = workspace.join("project");
    if !fs::symlink_metadata(&staged)?.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "expected a staged conversion directory",
        ));
    }
    Ok((staged, output))
}
