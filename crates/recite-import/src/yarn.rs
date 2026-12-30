//! Reads Yarn Spinner's `.yarn` files.
mod body;
mod content;
mod expression;
mod layout;
mod reader;
mod scan;
mod spoken;
mod tables;
mod tags;
mod text;
mod units;
mod words;

pub(crate) use scan::ends_hashtag;

use crate::export::YARN_FUNCTIONS;
use crate::script::syntax::{MAX_NESTING, Problem, Script};
use crate::script::text::Tags;
use crate::script::{self, Tool};
use crate::{ImportError, ImportFile, ImportReport, ImportRequest, SourceFamily};

pub(crate) const YARN: Tool = Tool {
    family: SourceFamily::Yarn,
    name: "Yarn Spinner",
    node: "node",
    sigil: "$",
    reads_and_first: false,
    id_tag: "line",
    choice_remedy: crate::MigrationRemedy::Option,
    functions: YARN_FUNCTIONS,
    function_remedy: Some(expression::visit_remedy),
    parse,
    spoken: spoken::spoken,
};

pub(crate) fn read(request: &ImportRequest<'_>) -> Result<ImportReport, ImportError> {
    let mut report = script::read(request, &YARN)?;
    tables::read(request, &mut report)?;
    Ok(report)
}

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
