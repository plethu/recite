//! A revision's tree, listed once, and the files read from it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::{cat_objects, git_text};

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
    let (tree, _) = Tree::list(root, reference, pathspecs, None)?;
    tree.for_each(&wanted, |path, entry| {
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

/// The files a caller of [`Tree::for_each`] reads.
pub(crate) struct Wanted<'a> {
    /// Repository paths read as written, which may lead through links to the file they name.
    pub(crate) paths: &'a [String],
    /// Accepts other files by their own repository path.
    pub(crate) keep: &'a dyn Fn(&str) -> bool,
}

/// The files under some pathspecs at a revision, listed once, with the target of every link.
pub(crate) struct Tree<'a> {
    root: &'a Path,
    targets: BTreeMap<String, String>,
    /// Each file's repository path and object ID.
    files: Vec<(String, String)>,
}

impl<'a> Tree<'a> {
    /// The files under `pathspecs` at `reference`, with the contents of the file at the repository
    /// path `read_now` read in the same pass as the links, when it is a file there and not a link.
    pub(crate) fn list(
        root: &'a Path,
        reference: &str,
        pathspecs: &[String],
        read_now: Option<&str>,
    ) -> Result<(Self, Option<Vec<u8>>), String> {
        let mut listing_args = vec!["ls-tree", "-r", "-z", reference, "--"];
        listing_args.extend(pathspecs.iter().map(String::as_str));
        let listing = git_text(root, &listing_args, None)?;
        // Entries are `<mode> <type> <object>\t<path>`. Only blobs have contents;
        // submodule gitlinks are not part of this repository's tree.
        let (links, files): (Vec<_>, Vec<_>) = listing
            .split('\0')
            .filter_map(|entry| {
                let (header, path) = entry.split_once('\t')?;
                let mut fields = header.split(' ');
                let (mode, kind, object) = (fields.next()?, fields.next()?, fields.next()?);
                (kind == "blob").then(|| (mode == SYMLINK_MODE, path.to_owned(), object.to_owned()))
            })
            .partition(|(link, ..)| *link);
        let read_now_object = read_now.and_then(|read_now| {
            files
                .iter()
                .find(|(_, path, _)| path == read_now)
                .map(|(_, _, object)| object.clone())
        });
        let objects = links
            .iter()
            .map(|(_, _, object)| object.clone())
            .chain(read_now_object)
            .collect::<Vec<_>>();
        let mut targets = BTreeMap::new();
        let mut read_now_contents = None;
        cat_objects(root, &objects, |index, contents| {
            let Some((_, path, _)) = links.get(index) else {
                read_now_contents = Some(contents.to_vec());
                return Ok(());
            };
            let target = std::str::from_utf8(contents)
                .map_err(|_| format!("the target of link {path} is not UTF-8"))?;
            targets.insert(path.clone(), target.to_owned());
            Ok(())
        })?;
        let files = files
            .into_iter()
            .map(|(_, path, object)| (path, object))
            .collect();
        Ok((
            Self {
                root,
                targets,
                files,
            },
            read_now_contents,
        ))
    }

    /// Passes each file `wanted` names to `each`, one at a time, so only one file is held in
    /// memory. Every link is passed, since a wanted file may be reached through a linked
    /// directory. Returns how many entries were passed.
    pub(crate) fn for_each(
        &self,
        wanted: &Wanted<'_>,
        mut each: impl FnMut(&str, TreeEntry<'_>) -> Result<(), String>,
    ) -> Result<usize, String> {
        let resolved = wanted
            .paths
            .iter()
            .filter_map(|path| resolve(path, &self.targets))
            .collect::<BTreeSet<_>>();
        let files = self
            .files
            .iter()
            .filter(|(path, _)| resolved.contains(path) || (wanted.keep)(path))
            .collect::<Vec<_>>();
        for (path, target) in &self.targets {
            each(path, TreeEntry::Link(target))?;
        }
        // Objects are requested by ID, so paths may contain any character.
        let objects = files
            .iter()
            .map(|(_, object)| object.clone())
            .collect::<Vec<_>>();
        cat_objects(self.root, &objects, |index, contents| {
            each(&files[index].0, TreeEntry::File(contents))
        })?;
        Ok(self.targets.len() + files.len())
    }
}

/// The repository path that `path` names once every link along it is followed, or none when a
/// link leaves the repository or the links loop.
fn resolve(path: &str, links: &BTreeMap<String, String>) -> Option<String> {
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
