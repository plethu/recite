//! Reads Yarn Spinner's `.yarn` files.
mod body;
mod content;
mod expression;
mod layout;
mod reader;
mod scan;
mod spoken;
mod tags;
mod text;
mod units;
mod words;

use crate::export::YARN_FUNCTIONS;
use crate::script::Tool;
use crate::script::syntax::{MAX_NESTING, Problem, Script};
use crate::script::text::Tags;
use crate::{ImportFile, SourceFamily};

pub(crate) const YARN: Tool = Tool {
    family: SourceFamily::Yarn,
    name: "Yarn Spinner",
    node: "node",
    sigil: "$",
    id_tag: "line",
    conditional: "an `<<if>>` or `<<elseif>>`",
    functions: YARN_FUNCTIONS,
    parse,
    spoken: spoken::spoken,
};

/// The node Yarn Spinner starts at unless told otherwise.
const START: &str = "Start";

fn parse<'a>(files: &[ImportFile<'a>], tags: &Tags<'_>) -> Vec<Script<'a>> {
    let mut scripts = files
        .iter()
        .map(|file| reader::parse(file.source, tags))
        .collect::<Vec<_>>();
    // The first file with anything to say.
    let first = scripts
        .iter_mut()
        .find(|script| script.nodes.iter().any(|node| !node.only_declares()));
    if let Some(script) = first
        && script.nodes.iter().any(|node| node.title == START)
    {
        script.start = Some(START.into());
    }
    scripts
}
