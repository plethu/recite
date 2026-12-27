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
use crate::script::syntax::{MAX_NESTING, Problem};
use crate::{ImportFile, SourceFamily};

pub(crate) const YARN: Tool = Tool {
    family: SourceFamily::Yarn,
    name: "Yarn Spinner",
    node: "node",
    start: Some("Start"),
    sigil: "$",
    id_tag: "line",
    conditional: "an `<<if>>` or `<<elseif>>`",
    functions: YARN_FUNCTIONS,
    parse: |files, tags| {
        let sources = files.iter().map(|file: &ImportFile<'_>| file.source);
        sources.map(|source| reader::parse(source, tags)).collect()
    },
    spoken: spoken::spoken,
};
