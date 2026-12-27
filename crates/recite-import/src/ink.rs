//! Reads Ink's `.ink` files.
mod block;
mod content;
mod convert;
mod expression;
mod lines;
mod loops;
mod options;
mod reader;
mod said;
mod scan;
mod spoken;
mod story;
mod syntax;
mod text;
mod together;
mod visits;
mod weave;

use std::collections::BTreeSet;

use crate::export::INK_NAMES;
use crate::names::TakenNames;
use crate::script::Tool;
use crate::script::syntax::{Node, Problem, Script, SourceLine, Statement, StatementKind};
use crate::script::text::Tags;
use crate::{ImportFile, SourceFamily};
use convert::{Converter, Shared};
use story::{Scope, Story};
use syntax::{Content, Divert, File, Flow, Item, ItemKind, visit};

pub(crate) const INK: Tool = Tool {
    family: SourceFamily::Ink,
    name: "Ink",
    node: "knot",
    sigil: "",
    id_tag: "id",
    conditional: "a condition",
    functions: INK_NAMES,
    parse,
    spoken: spoken::spoken,
};

/// What the block for the lines before the first knot is called.
const OPENING: &str = "start";

fn parse<'a>(inputs: &[ImportFile<'a>], tags: &Tags<'_>) -> Vec<Script<'a>> {
    let mut choices = 0;
    let files = inputs
        .iter()
        .map(|file| reader::read(file.source, &mut choices))
        .collect::<Vec<_>>();
    let mut taken = TakenNames::default();
    let story = Story::new(&files, &mut taken);
    let repeated = loops::repeated(&files, &story);
    let mut shared = Shared {
        story: &story,
        tags,
        repeated: &repeated,
        jumped_to: &jumped_to(&files, &story),
        taken: &mut taken,
        losses: Vec::new(),
        has_joined: false,
    };
    let included = included(&files, inputs);
    let mut scripts = Vec::with_capacity(files.len());
    let mut has_start = false;
    for (index, file) in files.iter().enumerate() {
        let mut script = script(file, &mut shared);
        missing(file, inputs, &mut shared.losses);
        // Ink only starts at the file that includes the others.
        if included.contains(&index) || has_start {
            script.start = None;
        }
        has_start |= script.start.is_some();
        script.losses = std::mem::take(&mut shared.losses);
        script.losses.sort_by_key(|loss| loss.at.line_number);
        scripts.push(script);
    }
    scripts
}

/// The titles that anything jumps to.
fn jumped_to(files: &[File<'_>], story: &Story<'_>) -> BTreeSet<String> {
    let mut titles = BTreeSet::new();
    for (scope, flow) in files.iter().flat_map(File::flows) {
        let mut add = |divert: Option<Divert<'_>>| {
            if let Some(Divert::To(target)) = divert {
                titles.extend(story.target(scope, target).map(str::to_owned));
            }
        };
        visit(&flow.items, &mut |item| match &item.kind {
            ItemKind::Text(content) => add(content.divert),
            ItemKind::Choices(choices) => {
                for choice in choices {
                    add(choice.divert());
                }
            }
            _ => {}
        });
    }
    titles
}

fn script<'a>(file: &File<'a>, shared: &mut Shared<'_, 'a>) -> Script<'a> {
    let mut script = Script::default();
    for problem in &file.broken {
        let problem = Problem::new(problem.at, problem.detail.clone());
        script.broken.push(problem);
    }
    opening(file, shared, &mut script);
    for knot in &file.knots {
        let scope = Scope {
            knot: Some(knot.name),
            stitch: None,
        };
        // Ink goes straight to the first stitch.
        let is_passed = knot.flow.is_silent() && !knot.stitches.is_empty();
        if !is_passed {
            script.nodes.push(node(shared, scope, knot.at, &knot.flow));
        }
        for stitch in &knot.stitches {
            let scope = Scope {
                stitch: Some(stitch.name),
                ..scope
            };
            let node = node(shared, scope, stitch.at, &stitch.flow);
            script.nodes.push(node);
        }
    }
    let functions = file.functions.iter();
    let own = functions.filter(|function| {
        // What it does goes wherever it's called.
        function.logic.is_none() && !shared.story.is_external(function.name)
    });
    script.losses.extend(own.map(|function| {
        let detail = format!(
            "The function `{}` is left out. Your game has to do what it does.",
            function.name
        );
        Problem::new(function.at, detail)
    }));
    shared.losses.append(&mut script.losses);
    script
}

fn node<'a>(
    shared: &mut Shared<'_, 'a>,
    scope: Scope<'a>,
    at: SourceLine<'a>,
    flow: &Flow<'a>,
) -> Node<'a> {
    let (headers, body) = Converter::new(shared, scope).flow(at, flow);
    Node {
        title: scope.title().into(),
        at,
        headers,
        conditions: Vec::new(),
        lines: flow.lines.clone(),
        body,
        problems: problems(flow),
    }
}

fn problems<'a>(flow: &Flow<'a>) -> Vec<Problem<'a>> {
    let problems = flow.problems.iter();
    problems
        .map(|problem| Problem::new(problem.at, problem.detail.clone()))
        .collect()
}

/// Reads what's before the first knot.
fn opening<'a>(file: &File<'a>, shared: &mut Shared<'_, 'a>, script: &mut Script<'a>) {
    let flow = &file.opening;
    let Some(at) = flow.lines.first().copied() else {
        return;
    };
    let declares = |item: &Item<'_>| {
        matches!(
            item.kind,
            ItemKind::Comment(_)
                | ItemKind::Tags(_)
                | ItemKind::Variable(_)
                | ItemKind::List(_)
                | ItemKind::Constant(_)
                | ItemKind::External(_)
                | ItemKind::Include(_)
                | ItemKind::Unsupported { .. }
        )
    };
    // Where the story goes, when that's all these lines say.
    let goes = |item: &Item<'a>| match item.kind {
        ItemKind::Text(Content {
            text: "",
            tags: "",
            divert: Some(Divert::To(target)),
        }) => shared.story.place(Scope::default(), target),
        _ => None,
    };
    let mut played = flow.items.iter().filter(|item| !declares(item));
    let first = played.next();
    let start = first.and_then(goes).filter(|_| played.next().is_none());
    let plays = first.is_some() && start.is_none() || !flow.problems.is_empty();
    if let Some(start) = start {
        script.start = Some(start.to_owned().into());
    }
    let mut title = OPENING.to_owned();
    while shared.story.place(Scope::default(), &title).is_some() {
        title.push('_');
    }
    if plays {
        script.start = Some(title.clone().into());
        script.nodes.push(Node {
            title: title.into(),
            ..node(shared, Scope::default(), at, flow)
        });
        return;
    }
    let mut converter = Converter::new(shared, Scope::default());
    let (tags, declarations) = converter.flow(at, flow);
    for tag in tags {
        let detail = format!(
            "Recite has no tags for a whole story, so `{}` is left out.",
            tag.key
        );
        script.losses.push(Problem::new(tag.at, detail));
    }
    let (comments, body): (Vec<_>, Vec<_>) = declarations
        .into_iter()
        .filter(|statement| start.is_none() || !matches!(statement.kind, StatementKind::Jump(_)))
        .partition(Statement::is_comment);
    script
        .comments
        .extend(comments.iter().filter_map(Statement::comment));
    if !body.is_empty() {
        script.nodes.push(Node {
            title: title.into(),
            at,
            headers: Vec::new(),
            conditions: Vec::new(),
            lines: flow.lines.clone(),
            body,
            problems: Vec::new(),
        });
    }
}

/// Whether `path`, from an `INCLUDE`, is `file`.
fn is_included(path: &str, file: &ImportFile<'_>) -> bool {
    let path = path.trim_start_matches("./").replace('\\', "/");
    let before = file.source_id.strip_suffix(path.as_str());
    before.is_some_and(|before| before.is_empty() || before.ends_with('/'))
}

fn includes<'f, 'a>(file: &'f File<'a>) -> impl Iterator<Item = (SourceLine<'a>, &'a str)> + 'f {
    let items = file.flows().flat_map(|(_, flow)| &flow.items);
    items.filter_map(|item| match item.kind {
        ItemKind::Include(path) => Some((item.at, path)),
        _ => None,
    })
}

/// The files that others include, by their place.
fn included(files: &[File<'_>], inputs: &[ImportFile<'_>]) -> BTreeSet<usize> {
    let paths = files.iter().flat_map(includes).map(|(_, path)| path);
    paths
        .filter_map(|path| inputs.iter().position(|input| is_included(path, input)))
        .collect()
}

/// Reports each file that `file` includes and that isn't being imported.
fn missing<'a>(file: &File<'a>, inputs: &[ImportFile<'_>], losses: &mut Vec<Problem<'a>>) {
    for (at, path) in includes(file) {
        if !inputs.iter().any(|input| is_included(path, input)) {
            let detail = format!("`{path}` isn't in this import. Import both files together.");
            losses.push(Problem::new(at, detail));
        }
    }
}
