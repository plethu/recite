//! Report-local source excerpts. Read each requested file once and retain only requested lines.
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use recite_core::{SourceSpan, source_lines};

/// The lines a report needs from one file, and those lines once the file has been read.
#[derive(Default)]
struct File {
    requested: BTreeSet<u32>,
    loaded: Option<BTreeMap<u32, String>>,
}

pub(super) struct Excerpts<'a> {
    files: BTreeMap<&'a str, File>,
}

impl<'a> Excerpts<'a> {
    pub(super) fn new(spans: impl Iterator<Item = &'a SourceSpan>) -> Self {
        let mut files = BTreeMap::new();
        for span in spans {
            files
                .entry(span.file.as_str())
                .or_insert_with(File::default)
                .requested
                .insert(span.start.line());
        }
        Self { files }
    }

    /// The requested line, read from `root` when the sources are not in the
    /// working directory, such as a checkout of an earlier revision.
    pub(super) fn line(&mut self, span: &SourceSpan, root: Option<&Path>) -> Option<&str> {
        self.load(span, |file| match root {
            Some(root) => std::fs::read_to_string(root.join(file)).ok(),
            None => std::fs::read_to_string(file).ok(),
        })
    }

    fn load(
        &mut self,
        span: &SourceSpan,
        read: impl FnOnce(&str) -> Option<String>,
    ) -> Option<&str> {
        let File { requested, loaded } = self.files.get_mut(span.file.as_str())?;
        loaded
            .get_or_insert_with(|| {
                read(&span.file)
                    .map(|source| requested_lines(requested, &source))
                    .unwrap_or_default()
            })
            .get(&span.start.line())
            .map(String::as_str)
    }
}

fn requested_lines(requested: &BTreeSet<u32>, source: &str) -> BTreeMap<u32, String> {
    let mut lines = BTreeMap::new();
    let last = requested.last().copied().unwrap_or(0);
    let mut wanted = requested.iter().copied();
    let mut next = wanted.next();
    for (number, (text, _)) in (1..=last).zip(source_lines(source)) {
        if next == Some(number) {
            lines.insert(number, text.to_owned());
            next = wanted.next();
        }
    }
    lines
}

#[cfg(test)]
mod tests;
