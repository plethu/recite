//! Read project files at a git revision, for tools whose baseline is a
//! release tag rather than a file the author keeps.
//!
//! The baseline is read from git rather than a sidecar so source stays the only
//! authority. A missing revision (for example, a shallow clone without tags) is
//! an error rather than an empty baseline.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The repository root containing `anchor`, after checking `reference`
/// names a commit there.
pub fn repository_at(anchor: &Path, reference: &str) -> Result<PathBuf, String> {
    let root = git_text(anchor, &["rev-parse", "--show-toplevel"], None)?
        .trim_end()
        .to_owned();
    // `--show-toplevel` resolves symbolic links; resolve the same way so
    // `pathspec` can strip this prefix from canonical paths.
    let root = std::fs::canonicalize(&root).unwrap_or_else(|_| PathBuf::from(root));
    commit_id(&root, reference)?;
    Ok(root)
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

/// Files under `pathspecs` at `reference` whose repository path `keep`
/// accepts, as `(repository path, contents)`. Links themselves are skipped.
pub fn files_at(
    root: &Path,
    reference: &str,
    pathspecs: &[String],
    keep: impl Fn(&str) -> bool,
) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut files = Vec::new();
    let wanted = Wanted {
        paths: &[],
        keep: &keep,
    };
    for_each_file_at(root, reference, pathspecs, &wanted, |path, entry| {
        if let TreeEntry::File(contents) = entry {
            files.push((path.to_owned(), contents.to_vec()));
        }
        Ok(())
    })?;
    Ok(files)
}

/// A file in a revision's tree.
pub(crate) enum TreeEntry<'a> {
    File(&'a [u8]),
    /// A symbolic link, with the target it stores.
    Link(&'a str),
}

/// The files a caller of [`for_each_file_at`] reads.
pub(crate) struct Wanted<'a> {
    /// Repository paths read as written, which may lead through links to the file they name.
    pub(crate) paths: &'a [String],
    /// Accepts other files by their own repository path.
    pub(crate) keep: &'a dyn Fn(&str) -> bool,
}

/// Passes each file under `pathspecs` at `reference` that `wanted` names to
/// `each`, one at a time, so only one file is held in memory. Every link is
/// passed, since a wanted file may be reached through a linked directory.
/// Returns how many entries were passed.
pub(crate) fn for_each_file_at(
    root: &Path,
    reference: &str,
    pathspecs: &[String],
    wanted: &Wanted<'_>,
    mut each: impl FnMut(&str, TreeEntry<'_>) -> Result<(), String>,
) -> Result<usize, String> {
    let mut listing_args = vec!["ls-tree", "-r", "-z", reference, "--"];
    listing_args.extend(pathspecs.iter().map(String::as_str));
    let listing = git_text(root, &listing_args, None)?;
    // Entries are `<mode> <type> <object>\t<path>`. Only blobs have contents;
    // submodule gitlinks are not part of this repository's tree.
    let (links, blobs): (Vec<_>, Vec<_>) = listing
        .split('\0')
        .filter_map(|entry| {
            let (header, path) = entry.split_once('\t')?;
            let mut fields = header.split(' ');
            let (mode, kind, object) = (fields.next()?, fields.next()?, fields.next()?);
            (kind == "blob").then(|| (mode == SYMLINK_MODE, path, object.to_owned()))
        })
        .partition(|(link, ..)| *link);
    let link_objects = links
        .iter()
        .map(|(_, _, object)| object.clone())
        .collect::<Vec<_>>();
    let mut targets = BTreeMap::new();
    cat_objects(root, &link_objects, |index, contents| {
        let path = links[index].1;
        let target = std::str::from_utf8(contents)
            .map_err(|_| format!("the target of link {path} is not UTF-8"))?;
        targets.insert(path, target.to_owned());
        Ok(())
    })?;
    let resolved = wanted
        .paths
        .iter()
        .filter_map(|path| resolve(path, &targets))
        .collect::<BTreeSet<_>>();
    let files = blobs
        .into_iter()
        .filter(|(_, path, _)| resolved.contains(*path) || (wanted.keep)(path))
        .collect::<Vec<_>>();
    for (path, target) in &targets {
        each(path, TreeEntry::Link(target))?;
    }
    // Objects are requested by ID, so paths may contain any character.
    let objects = files
        .iter()
        .map(|(_, _, object)| object.clone())
        .collect::<Vec<_>>();
    cat_objects(root, &objects, |index, contents| {
        each(files[index].1, TreeEntry::File(contents))
    })?;
    Ok(targets.len() + files.len())
}

/// The repository path that `path` names once every link along it is followed, or none when a
/// link leaves the repository or the links loop.
fn resolve(path: &str, links: &BTreeMap<&str, String>) -> Option<String> {
    // Linux's limit on links followed while resolving one path.
    const MAX_HOPS: usize = 40;
    let mut hops = 0;
    let mut resolved = Vec::<String>::new();
    let mut rest = path.split('/').rev().map(str::to_owned).collect::<Vec<_>>();
    while let Some(part) = rest.pop() {
        match part.as_str() {
            "" | "." => continue,
            ".." => {
                resolved.pop()?;
                continue;
            }
            _ => resolved.push(part),
        }
        let prefix = resolved.join("/");
        if let Some(target) = links.get(prefix.as_str()) {
            hops += 1;
            if hops > MAX_HOPS {
                return None;
            }
            // The target is a repository path, so resolution starts again from the root and
            // follows any link along it.
            rest.extend(
                link_target(&prefix, target)?
                    .split('/')
                    .rev()
                    .map(str::to_owned),
            );
            resolved.clear();
        }
    }
    Some(resolved.join("/"))
}

/// The repository path a link at `link` with `target` points at, when it stays inside the
/// repository.
fn link_target(link: &str, target: &str) -> Option<String> {
    if target.starts_with('/') {
        return None;
    }
    let mut parts = link.split('/').collect::<Vec<_>>();
    parts.pop();
    for part in target.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

const SYMLINK_MODE: &str = "120000";

/// Streams the contents of `objects`, in order, to `each` with their index.
fn cat_objects(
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

fn git_text(directory: &Path, args: &[&str], input: Option<&[u8]>) -> Result<String, String> {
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
