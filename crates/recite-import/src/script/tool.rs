//! What tells one tool's scripts from another's.
use super::syntax::Script;
use super::text::{Tags, Text};
use crate::{ImportFile, SourceFamily};

pub(crate) struct Tool {
    pub(crate) family: SourceFamily,
    pub(crate) name: &'static str,
    /// What it calls a block.
    pub(crate) node: &'static str,
    /// The node it starts at, for a file that has one with this title.
    pub(crate) start: Option<&'static str>,
    /// What goes before a variable's name.
    pub(crate) sigil: &'static str,
    /// The tag that has a line's ID.
    pub(crate) id_tag: &'static str,
    /// Where a script can compare a function's answer with text.
    pub(crate) conditional: &'static str,
    /// Words that can't be one of the game's functions.
    pub(crate) functions: &'static [&'static str],
    /// Reads each file.
    pub(crate) parse: for<'a> fn(&[ImportFile<'a>], &Tags<'_>) -> Vec<Script<'a>>,
    /// What a line of a script says.
    pub(crate) spoken: for<'a> fn(&'a str) -> Option<Spoken<'a>>,
}

/// What's said in a line that's left to convert.
pub(crate) struct Spoken<'a> {
    pub(crate) id: Option<&'a str>,
    pub(crate) original: &'a str,
    /// Unknown when Recite can't read it.
    pub(crate) text: Option<Text>,
}

impl Tool {
    /// `name` as a script writes it.
    pub(crate) fn variable(&self, name: &str) -> String {
        format!("`{}{name}`", self.sigil)
    }
}
