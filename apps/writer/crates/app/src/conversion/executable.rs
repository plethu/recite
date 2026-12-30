//! Keep one executable for detection, preview and publication, even if PATH changes.
use std::{
    env, fs,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
    time::SystemTime,
};

#[derive(Clone, Default)]
pub(crate) struct Cli(Arc<OnceLock<Result<Executable, String>>>);

impl Cli {
    pub(super) fn path(&self) -> Result<&Path, String> {
        self.0
            .get_or_init(resolve)
            .as_ref()
            .map_err(Clone::clone)?
            .checked()
    }
}

#[derive(PartialEq)]
struct Executable {
    path: PathBuf,
    modified: SystemTime,
    length: u64,
    #[cfg(unix)]
    identity: (u64, u64),
}

impl Executable {
    fn read(path: &Path) -> Option<Self> {
        if !path.is_absolute() {
            return None;
        }
        let path = path.canonicalize().ok()?;
        let metadata = path.metadata().ok()?;
        if !metadata.is_file() {
            return None;
        }
        #[cfg(unix)]
        let identity = {
            use std::os::unix::fs::MetadataExt;
            if metadata.mode() & 0o111 == 0 {
                return None;
            }
            (metadata.dev(), metadata.ino())
        };
        Some(Self {
            path,
            modified: metadata.modified().ok()?,
            length: metadata.len(),
            #[cfg(unix)]
            identity,
        })
    }

    fn checked(&self) -> Result<&Path, String> {
        if Self::read(&self.path).as_ref() == Some(self) {
            Ok(&self.path)
        } else {
            Err("The Recite CLI changed. Close this conversion and preview it again.".into())
        }
    }
}

fn resolve() -> Result<Executable, String> {
    if let Some(configured) = env::var_os("RECITE_WRITER_CLI") {
        return Executable::read(Path::new(&configured)).ok_or_else(|| {
            "Set RECITE_WRITER_CLI to the absolute path of an executable Recite CLI.".into()
        });
    }
    let name = format!("recite{}", env::consts::EXE_SUFFIX);
    if let Some(sibling) = env::current_exe()
        .ok()
        .and_then(|writer| Executable::read(&writer.with_file_name(&name)))
    {
        return Ok(sibling);
    }
    let cwd = env::current_dir()
        .and_then(fs::canonicalize)
        .map_err(|error| error.to_string())?;
    let path = env::var_os("PATH").unwrap_or_default();
    search(&name, &cwd, env::split_paths(&path)).ok_or_else(|| {
        "Install the Recite CLI beside Writer or set RECITE_WRITER_CLI to its absolute path.".into()
    })
}

fn search(name: &str, cwd: &Path, dirs: impl Iterator<Item = PathBuf>) -> Option<Executable> {
    dirs.filter(|dir| dir.is_absolute())
        .filter_map(|dir| dir.canonicalize().ok())
        .filter(|dir| dir != cwd)
        .filter_map(|dir| Executable::read(&dir.join(name)))
        .find(|cli| cli.path.parent() != Some(cwd))
}

#[cfg(test)]
mod tests;
