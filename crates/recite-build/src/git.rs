//! Read project files at a git revision, for tools whose baseline is a
//! release tag rather than a file the author keeps.
//!
//! The baseline is read from git rather than a sidecar so source stays the only
//! authority. A missing revision (for example, a shallow clone without tags) is
//! an error rather than an empty baseline.

use std::fmt::Write as _;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

mod tree;

pub use tree::files_at;
pub(crate) use tree::{Tree, TreeEntry, Wanted};

/// The repository root containing `anchor`, after checking `reference`
/// names a commit there.
pub fn repository_at(anchor: &Path, reference: &str) -> Result<PathBuf, String> {
    let commit = format!("{reference}^{{commit}}");
    let found = git_text(
        anchor,
        &[
            "rev-parse",
            "--show-toplevel",
            "--verify",
            "--quiet",
            &commit,
        ],
        None,
    );
    let root = match found
        .as_deref()
        .map(str::lines)
        .map(|mut lines| lines.next())
    {
        Ok(Some(root)) => root.to_owned(),
        // One call answers both questions when it succeeds; asking again apart tells the two
        // failures apart.
        _ => {
            let root = git_text(anchor, &["rev-parse", "--show-toplevel"], None)?;
            commit_id(Path::new(root.trim_end()), reference)?;
            root.trim_end().to_owned()
        }
    };
    // `--show-toplevel` resolves symbolic links; resolve the same way so
    // `pathspec` can strip this prefix from canonical paths.
    Ok(std::fs::canonicalize(&root).unwrap_or_else(|_| PathBuf::from(root)))
}

/// The commit `reference` names in the repository containing `anchor`, so a
/// baseline built from a moving reference such as a branch is rebuilt when it
/// moves.
pub fn commit_id(anchor: &Path, reference: &str) -> Result<String, String> {
    let commit = git_text(
        anchor,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{reference}^{{commit}}"),
        ],
        None,
    )
    .map_err(|_| {
        "the revision is not available; fetch it (and its tags) before checking".to_owned()
    })?;
    Ok(commit.trim_end().to_owned())
}

/// `path` relative to the repository `root`, for use as a git pathspec and as
/// a path inside a checkout of the repository. The root itself is `.`.
pub fn pathspec(root: &Path, path: &Path) -> Result<String, String> {
    // Canonical paths have no `..` or symbolic links, so the relative path is
    // also valid inside a checkout that contains only the listed files.
    let canonical = std::fs::canonicalize(path)
        .map_err(|error| format!("cannot resolve {}: {error}", path.display()))?;
    let relative = canonical
        .strip_prefix(root)
        .map_err(|_| format!("{} is outside the git repository", path.display()))?;
    if relative.as_os_str().is_empty() {
        return Ok(".".to_owned());
    }
    Ok(relative.to_string_lossy().into_owned())
}

/// Streams the contents of `objects`, in order, to `each` with their index.
pub(super) fn cat_objects(
    root: &Path,
    objects: &[String],
    mut each: impl FnMut(usize, &[u8]) -> Result<(), String>,
) -> Result<(), String> {
    if objects.is_empty() {
        return Ok(());
    }
    let requests = objects.iter().fold(String::new(), |mut out, object| {
        let _ = writeln!(out, "{object}");
        out
    });
    git_streaming(
        root,
        &["cat-file", "--batch"],
        Some(requests.as_bytes()),
        |output| {
            let mut contents = Vec::new();
            for index in 0..objects.len() {
                read_batch_object(output, &mut contents)?;
                each(index, &contents)?;
            }
            let mut rest = [0; 1];
            if output
                .read(&mut rest)
                .map_err(|error| format!("could not read git output: {error}"))?
                != 0
            {
                return Err("git returned more files than it listed".to_owned());
            }
            Ok(())
        },
    )
}

/// Reads one `git cat-file --batch` object, `<oid> <type> <size>\n<content>\n`,
/// into `contents`.
fn read_batch_object(output: &mut dyn BufRead, contents: &mut Vec<u8>) -> Result<(), String> {
    let read_error = |error: std::io::Error| format!("could not read git output: {error}");
    let mut header = String::new();
    if output.read_line(&mut header).map_err(read_error)? == 0 {
        return Err("git returned fewer files than it listed".to_owned());
    }
    let header = header.trim_end();
    let size = header
        .rsplit(' ')
        .next()
        .and_then(|size| size.parse::<usize>().ok())
        .ok_or_else(|| format!("unexpected git object header `{header}`"))?;
    contents.clear();
    contents.resize(size + 1, 0);
    output
        .read_exact(contents)
        .map_err(|_| "truncated git object".to_owned())?;
    contents.truncate(size);
    Ok(())
}

pub(super) fn git_text(
    directory: &Path,
    args: &[&str],
    input: Option<&[u8]>,
) -> Result<String, String> {
    String::from_utf8(git(directory, args, input)?)
        .map_err(|_| "git output is not valid UTF-8".to_owned())
}

fn git(directory: &Path, args: &[&str], input: Option<&[u8]>) -> Result<Vec<u8>, String> {
    let mut stdout = Vec::new();
    git_streaming(directory, args, input, |output| {
        output
            .read_to_end(&mut stdout)
            .map(|_| ())
            .map_err(|error| format!("could not read git output: {error}"))
    })?;
    Ok(stdout)
}

/// Runs git, passing its output to `read` as it arrives.
fn git_streaming(
    directory: &Path,
    args: &[&str],
    input: Option<&[u8]>,
    read: impl FnOnce(&mut dyn BufRead) -> Result<(), String>,
) -> Result<(), String> {
    let mut child = Command::new("git")
        .arg("-C")
        .arg(directory)
        .args(args)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("could not run git: {error}"))?;
    // Feed stdin from its own thread so a large batch cannot fill both pipes.
    let writer = input.zip(child.stdin.take()).map(|(input, mut stdin)| {
        let input = input.to_owned();
        std::thread::spawn(move || stdin.write_all(&input))
    });
    let read_result = match child.stdout.take() {
        Some(stdout) => read(&mut BufReader::new(stdout)),
        None => Ok(()),
    };
    if read_result.is_err() {
        // Stop git so the writer thread and the wait below cannot block.
        let _ = child.kill();
    }
    let written = writer.map(|writer| {
        writer
            .join()
            .map_err(|_| "git input writer panicked".to_owned())
    });
    let output = child
        .wait_with_output()
        .map_err(|error| format!("could not run git: {error}"))?;
    read_result?;
    if let Some(written) = written {
        written?.map_err(|error| format!("could not write to git: {error}"))?;
    }
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
    }
}
