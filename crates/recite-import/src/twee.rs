//! Reads Twine's stories, in Twee.
mod builtin;
mod convert;
mod exported;
mod expression;
mod format;
mod harlowe;
mod html;
mod link;
mod links;
mod passage;
mod reader;
mod scan;
mod sentence;
mod special;
mod spoken;
mod story;
mod sugarcube;
mod syntax;
mod tokens;
mod visits;
mod words;

use std::borrow::Cow;

use crate::names::FileIndex;
use crate::script::Tool;
use crate::script::syntax::{Header, Node, Problem, Script, SourceLine, Statement};
use crate::script::text::Tags;
use crate::{ImportFile, SourceFamily};
use convert::Converter;
use exported::restored;
use format::Format;
use passage::Passage;
use reader::{Reader, Until};
use special::Special;
use story::Story;
use syntax::Item;
use words::Scope;

pub(crate) const TWEE: Tool = Tool {
    family: SourceFamily::Twee,
    name: "Twine",
    node: "passage",
    sigil: "$",
    reads_and_first: false,
    id_tag: "",
    choice_remedy: crate::MigrationRemedy::Link,
    functions: &[],
    function_remedy: None,
    parse,
    spoken: spoken::spoken,
};

const SUGARCUBE: Tool = Tool {
    reads_and_first: true,
    ..TWEE
};

/// The functions that come with SugarCube, by their own names.
const FUNCTIONS: &[&str] = &[
    "ceil",
    "clone",
    "def",
    "either",
    "floor",
    "hasTag",
    "hasVisited",
    "importScripts",
    "importStyles",
    "lastVisited",
    "max",
    "memorize",
    "min",
    "ndef",
    "passage",
    "previous",
    "random",
    "randomFloat",
    "recall",
    "round",
    "setPageElement",
    "tags",
    "temporary",
    "time",
    "trunc",
    "turns",
    "variables",
    "visited",
    "visitedTags",
];

/// The passage that a story starts at unless it says otherwise.
const START: &str = "Start";

/// A passage once it's read.
struct Read<'a> {
    passage: Passage<'a>,
    special: Option<Special>,
    items: Vec<Item<'a>>,
    problems: Vec<Problem<'a>>,
    losses: Vec<Problem<'a>>,
}

impl<'a> Read<'a> {
    fn new(format: Format, passage: Passage<'a>) -> Self {
        let special = Special::of(format, &passage);
        let mut reader = Reader::new(format, passage.body.clone());
        let items = if special.is_none_or(Special::is_read) {
            reader.items(Until::End)
        } else {
            Vec::new()
        };
        let items = if format == Format::Recite {
            restored(items)
        } else {
            items
        };
        Self {
            passage,
            special,
            items,
            problems: reader.problems,
            losses: reader.losses,
        }
    }

    const fn is_dialogue(&self) -> bool {
        self.special.is_none()
    }
}

fn parse<'a>(inputs: &[ImportFile<'a>], tags: &Tags<'_>) -> Vec<Script<'a>> {
    let files = inputs.iter().map(|file| passage::passages(file.source));
    let files = files.collect::<Vec<_>>();
    let (format, start) = match format::read(inputs, &files) {
        Ok(about) => about,
        Err((index, problem)) => return rejected(files.len(), index, problem),
    };
    let files = files.into_iter().map(|(passages, outside)| {
        let read = passages
            .into_iter()
            .map(|passage| Read::new(format, passage));
        (read.collect::<Vec<_>>(), outside)
    });
    let files = files.collect::<Vec<_>>();
    let start = match resolve_start(inputs, &files, start.as_ref()) {
        Ok(start) => start,
        Err((index, problem)) => return rejected(files.len(), index, problem),
    };
    let read = files.iter().flat_map(|(read, _)| read);
    let story = Story::new(
        format,
        start.as_ref().map(|start| start.title.as_ref()),
        read.map(|read| {
            (
                &read.passage.title,
                read.items.as_slice(),
                read.is_dialogue(),
            )
        }),
    );
    let mut scripts = Vec::with_capacity(files.len());
    for (read, outside) in files {
        let mut script = Script::default();
        let detail = "This is before the first passage. Start each passage with `::` and its name.";
        script
            .broken
            .extend(outside.map(|at| Problem::new(at, detail)));
        for mut read in read {
            script.losses.append(&mut read.losses);
            match read.special {
                Some(special) => special.add(read, &story, &mut script),
                None if story.is_end(&read.passage.title) => {}
                None => {
                    let node = node(read, &story, tags, &mut script.losses);
                    script.nodes.push(node);
                }
            }
        }
        scripts.push(script);
    }
    if let Some(start) = start {
        scripts[start.file.get()].start = Some(start.title);
    }
    scripts
}

struct ResolvedStart<'a> {
    file: FileIndex,
    title: Cow<'a, str>,
}

// An explicit start must be unique across the story. Without one, keep the first
// Start passage so existing multi-file imports retain their default.
fn resolve_start<'a>(
    inputs: &[ImportFile<'_>],
    files: &[(Vec<Read<'a>>, Option<SourceLine<'a>>)],
    start: Option<&format::Start<'a>>,
) -> Result<Option<ResolvedStart<'a>>, (FileIndex, Problem<'a>)> {
    let title = start.map_or(START, |start| start.title.as_str());
    let mut matches = files.iter().enumerate().flat_map(|(file, (read, _))| {
        read.iter()
            .filter(|read| read.is_dialogue() && read.passage.title == title)
            .map(move |read| (FileIndex::new(file), &read.passage))
    });
    let Some((file, passage)) = matches.next() else {
        let Some(start) = start else { return Ok(None) };
        let detail = format!("StoryData start `{title}` does not name a dialogue passage.");
        return Err((start.file, Problem::new(start.at, detail)));
    };
    if start.is_some()
        && let Some((second, duplicate)) = matches.next()
    {
        let detail = format!(
            "The start passage `{title}` appears in both `{}:{}` and `{}:{}`. Keep only one.",
            inputs[file.get()].source_id,
            passage.at.line_number,
            inputs[second.get()].source_id,
            duplicate.at.line_number,
        );
        return Err((second, Problem::new(duplicate.at, detail)));
    }
    Ok(Some(ResolvedStart {
        file,
        title: passage.title.clone(),
    }))
}

fn rejected(file_count: usize, index: FileIndex, problem: Problem<'_>) -> Vec<Script<'_>> {
    let mut scripts = Vec::new();
    scripts.resize_with(file_count, Script::default);
    scripts[index.get()].broken.push(problem);
    scripts
}

fn node<'a>(
    read: Read<'a>,
    story: &Story<'a>,
    tags: &Tags<'_>,
    losses: &mut Vec<Problem<'a>>,
) -> Node<'a> {
    let Passage {
        at,
        title,
        tags: passage_tags,
        body,
    } = read.passage;
    let scope = Scope {
        story,
        title: &title,
    };
    let mut converter = Converter::new(scope, tags);
    let mut statements = converter.passage(&read.items);
    losses.append(&mut converter.losses);
    let visited: Option<Statement<'a>> = story.visits.starting(at, &title);
    statements.splice(0..0, visited);
    let header = |tag: Cow<'a, str>| {
        let (key, value) = match tag.split_once(':') {
            Some((key, value)) if !key.is_empty() && !value.is_empty() => {
                (key.to_owned(), value.to_owned())
            }
            _ => ("tags".to_owned(), tag.into_owned()),
        };
        Header {
            key: key.into(),
            value: value.into(),
            at,
        }
    };
    Node {
        at,
        headers: passage_tags.into_iter().map(header).collect(),
        conditions: Vec::new(),
        lines: body.lines,
        body: statements,
        problems: read.problems,
        title,
    }
}
