//! Names a tool accepts for what a project calls something else.
use std::collections::{BTreeMap, BTreeSet};

use recite_core::ast::SourceFile;

use super::ExportRequest;

/// Gives each Recite name its name in the tool: the same one where the tool accepts it and it's
/// free.
#[derive(Clone)]
pub(super) struct Names {
    taken: BTreeSet<String>,
    given: BTreeMap<String, String>,
    /// The names whose change has been reported.
    reported: BTreeSet<String>,
    grammar: Grammar,
}

/// The characters a name can have.
#[derive(Clone, Copy)]
pub(super) struct Grammar {
    pub(super) starts: fn(char) -> bool,
    pub(super) continues: fn(char) -> bool,
    /// Goes before a name whose first character can't start one.
    pub(super) start: char,
    /// Stands for the characters a name can't have.
    pub(super) filler: char,
}

impl Names {
    pub(super) fn new(reserved: &[&str], grammar: Grammar) -> Self {
        Self {
            taken: reserved.iter().map(|&name| name.to_owned()).collect(),
            given: BTreeMap::new(),
            reported: BTreeSet::new(),
            grammar,
        }
    }

    pub(super) fn of(&mut self, name: &str) -> String {
        self.prefer(name, name)
    }

    /// The tool's name for `name`, as close to `wanted` as the tool allows.
    pub(super) fn prefer(&mut self, name: &str, wanted: &str) -> String {
        if let Some(given) = self.given.get(name) {
            return given.clone();
        }
        let free = self.take(wanted);
        self.given.insert(name.to_owned(), free.clone());
        free
    }

    /// A name nothing else has, for something the project doesn't name.
    pub(super) fn take(&mut self, wanted: &str) -> String {
        let base = self.accepted(wanted);
        let free = std::iter::once(base.clone())
            .chain((2..).map(|suffix| format!("{base}{}{suffix}", self.grammar.filler)))
            .find(|candidate| !self.taken.contains(candidate))
            .unwrap_or(base);
        self.taken.insert(free.clone());
        free
    }

    /// The tool's name for `name` the first time it's asked about, if it had to change.
    pub(super) fn new_change(&mut self, name: &str) -> Option<String> {
        self.is_new_change(name, name).then(|| self.of(name))
    }

    /// Whether what `key` was given isn't `name`, the first time it's asked.
    pub(super) fn is_new_change(&mut self, key: &str, name: &str) -> bool {
        self.prefer(key, name) != name && self.reported.insert(key.to_owned())
    }

    /// Gives blocks back the names they were imported with, then the names the tool accepts as they
    /// are, and the rest what's free. `wanted` is the name to look for a free one from.
    pub(super) fn with_blocks(
        mut self,
        request: &ExportRequest<'_>,
        sources: &[SourceFile],
        wanted: fn(&str) -> &str,
    ) -> Self {
        let blocks = || {
            sources
                .iter()
                .flat_map(|source| &source.blocks)
                .map(|block| block.id.as_str())
        };
        for block in blocks() {
            let original = request.original_block(block);
            if original != block {
                self.prefer(block, original);
            }
        }
        for block in blocks() {
            if self.is_free(block) {
                self.of(block);
            }
        }
        for block in blocks() {
            self.prefer(block, wanted(block));
        }
        self
    }

    pub(super) fn is_free(&self, name: &str) -> bool {
        self.accepted(name) == name && !self.taken.contains(name)
    }

    fn accepted(&self, name: &str) -> String {
        let mut accepted = name
            .chars()
            .map(|character| match (self.grammar.continues)(character) {
                true => character,
                false => self.grammar.filler,
            })
            .collect::<String>();
        if !accepted.starts_with(self.grammar.starts) {
            accepted.insert(0, self.grammar.start);
        }
        accepted
    }
}
