//! What tells one tool's scripts from another's.
use crate::MigrationRemedy;
use std::borrow::Cow;

use super::syntax::{Script, SourceLine};
use super::text::{Tags, Text};
use crate::{ImportFile, SourceFamily};

pub(crate) struct Tool {
    pub(crate) family: SourceFamily,
    pub(crate) name: &'static str,
    /// What it calls a block.
    pub(crate) node: &'static str,
    /// What goes before a variable's name.
    pub(crate) sigil: &'static str,
    /// Whether `and` comes before `or`, wherever they are.
    pub(crate) reads_and_first: bool,
    /// The tag that has a line's ID.
    pub(crate) id_tag: &'static str,
    pub(crate) choice_remedy: MigrationRemedy,
    /// Words that can't be one of the game's functions.
    pub(crate) functions: &'static [&'static str],
    /// Guidance for calls to source-language functions that have to be rewritten.
    pub(crate) function_remedy: Option<fn(&str) -> Option<MigrationRemedy>>,
    /// Reads each file.
    pub(crate) parse: for<'a> fn(&[ImportFile<'a>], &Tags<'_>) -> Vec<Script<'a>>,
    /// What's said in some lines of a script.
    pub(crate) spoken: for<'a> fn(&[SourceLine<'a>]) -> Vec<Spoken<'a>>,
}

/// What's said in a line that's left to convert.
pub(crate) struct Spoken<'a> {
    pub(crate) at: SourceLine<'a>,
    pub(crate) id: Option<Cow<'a, str>>,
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
