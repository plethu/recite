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
mod visits;
mod words;

use std::borrow::Cow;

use crate::script::Tool;
use crate::script::syntax::{Header, Node, Problem, Script, Statement};
use crate::script::text::Tags;
use crate::{ImportFile, SourceFamily};
use convert::Converter;
use exported::restored;
use format::{About, Format};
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
    functions: &[],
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
    // StoryData belongs to the whole story, including files containing only passages.
    let mut stories = files
        .iter()
        .enumerate()
        .filter_map(|(index, (passages, _))| {
            let data = passages
                .iter()
                .find(|passage| passage.title == "StoryData")?;
            Some((index, data))
        });
    let data = stories.next();
    if let (Some((first, _)), Some((second, data))) = (data, stories.next()) {
        let detail = format!(
            "Both `{}` and `{}` have a StoryData passage. Import each story separately by naming only its files.",
            inputs[first].source_id, inputs[second].source_id,
        );
        return rejected(files.len(), second, Problem::new(data.at, detail));
    }
    let texts = files
        .iter()
        .flat_map(|(passages, _)| passages.iter().map(|p| p.body.text));
    let About { format, start } = About::new(data.map(|(_, passage)| passage), texts);
    let data_location = data.map(|(index, passage)| (index, passage.at));
    let files = files.into_iter().map(|(passages, outside)| {
        let read = passages
            .into_iter()
            .map(|passage| Read::new(format, passage));
        (read.collect::<Vec<_>>(), outside)
    });
    let files = files.collect::<Vec<_>>();
    let read = files.iter().flat_map(|(read, _)| read);
    let story = Story::new(
        format,
        start.as_deref(),
        read.map(|read| {
            (
                &read.passage.title,
                read.items.as_slice(),
                read.is_dialogue(),
            )
        }),
    );
    if let Some((index, at)) = data_location
        && let Some(start) = &start
        && !story.has(start)
    {
        let detail = format!("StoryData start `{start}` does not name a dialogue passage.");
        return rejected(files.len(), index, Problem::new(at, detail));
    }
    let start = start.or_else(|| story.has(START).then(|| START.to_owned()));
    let mut scripts = Vec::with_capacity(files.len());
    for (read, outside) in files {
        let mut script = Script {
            start: start.clone().map(Cow::Owned),
            ..Script::default()
        };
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
    scripts
}

fn rejected(file_count: usize, index: usize, problem: Problem<'_>) -> Vec<Script<'_>> {
    let mut scripts = Vec::new();
    scripts.resize_with(file_count, Script::default);
    scripts[index].broken.push(problem);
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
