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
mod tags;
mod text;
mod together;
mod visits;
mod weave;

use std::collections::BTreeSet;

use crate::export::INK_NAMES;
use crate::names::TakenNames;
use crate::script::Tool;
use crate::script::expression::Expression;
use crate::script::syntax::{Node, Problem, Script, SourceLine, Statement, StatementKind};
use crate::script::text::Tags;
use crate::script::variables;
use crate::{ImportFile, SourceFamily};
use convert::{Converter, Shared};
use story::{Scope, Story};
use syntax::{Content, Divert, File, Flow, Item, ItemKind};

pub(crate) const INK: Tool = Tool {
    family: SourceFamily::Ink,
    name: "Ink",
    node: "knot",
    sigil: "",
    reads_and_first: false,
    id_tag: "id",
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
        has_run_on: false,
    };
    let included = included(&files, inputs);
    let mut scripts = Vec::with_capacity(files.len());
    let mut has_start = false;
    for (index, file) in files.iter().enumerate() {
        let mut script = script(file, &mut shared);
        missing(file, inputs, &mut shared.losses);
        // Ink only starts at the file that includes the others.
        if included.contains(&index) {
            shared.losses.extend(played_where_included(file, &script));
            script.start = None;
        }
        if has_start {
            script.start = None;
        }
        has_start |= script.start.is_some();
        script.losses = std::mem::take(&mut shared.losses);
        scripts.push(script);
    }
    let called = called(&scripts);
    for (file, script) in files.iter().zip(&mut scripts) {
        script.losses.extend(left_functions(file, &story, &called));
        script.losses.sort_by_key(|loss| loss.at.line_number);
    }
    scripts
}

/// The functions that `scripts` leave to the game.
fn called(scripts: &[Script<'_>]) -> BTreeSet<String> {
    let mut called = BTreeSet::new();
    variables::visit(scripts, &mut |statement| {
        if let StatementKind::Effect(effect) = &statement.kind {
            called.insert(effect.function.to_string());
        }
    });
    variables::conditions(scripts, &mut |condition| {
        condition.visit(&mut |part| {
            if let Expression::Call(call) | Expression::Equals(call, _) = part {
                called.insert(call.function.to_owned());
            }
        });
    });
    called
}

/// Reports the functions in `file` that don't go wherever they're called.
fn left_functions<'a>(
    file: &File<'a>,
    story: &Story<'_>,
    called: &BTreeSet<String>,
) -> impl Iterator<Item = Problem<'a>> {
    let functions = file.functions.iter().filter(|function| {
        let is_left = function.logic.is_none() || called.contains(function.name);
        is_left && !story.is_external(function.name)
    });
    functions.map(|function| {
        let detail = format!(
            "Recite doesn't import the function `{}`. Write it in your game.",
            function.name
        );
        Problem::new(function.at, detail)
    })
}

/// Reports that Ink plays what's before the first knot of `file` in the middle of another file.
fn played_where_included<'a>(file: &File<'a>, script: &Script<'a>) -> Option<Problem<'a>> {
    let start = script.start.as_ref()?;
    let first = file.opening.items.iter().find(|item| !declares(item))?;
    let detail =
        format!("Ink plays this where the file is included. In Recite, jump to `{start}` there.");
    Some(Problem::new(first.at, detail))
}

/// The titles that anything jumps to.
fn jumped_to(files: &[File<'_>], story: &Story<'_>) -> BTreeSet<String> {
    let flows = files.iter().flat_map(File::flows);
    flows
        .flat_map(|(scope, flow)| flow.jumps().into_iter().map(move |path| (scope, path)))
        .filter_map(|(scope, path)| story.target(scope, path))
        .map(str::to_owned)
        .collect()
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
        if is_passed {
            Converter::new(shared, scope).passed(&knot.flow);
        } else {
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

/// Whether nothing plays because of `item`.
const fn declares(item: &Item<'_>) -> bool {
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
}

/// Reads what's before the first knot.
fn opening<'a>(file: &File<'a>, shared: &mut Shared<'_, 'a>, script: &mut Script<'a>) {
    let flow = &file.opening;
    let Some(at) = flow.lines.first().copied() else {
        return;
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
            "Recite has no tags for a whole story. If you use `{}`, store it in your game.",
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

/// The path of each file that the Ink in `source` includes, with `/` between its folders.
#[must_use]
pub fn ink_includes(source: &str) -> Vec<String> {
    let lines = lines::lines(source).into_iter();
    let paths = lines.filter_map(|line| match weave::silent(line.text) {
        Some(ItemKind::Include(path)) => Some(path.replace('\\', "/")),
        _ => None,
    });
    paths.collect()
}

/// Whether `path`, from an `INCLUDE`, is `file`.
fn is_included(path: &str, file: &ImportFile<'_>) -> bool {
    let path = path.replace('\\', "/");
    let mut path = path.as_str();
    while let Some(rest) = path.strip_prefix("./").or_else(|| path.strip_prefix("../")) {
        path = rest;
    }
    let before = file.source_id.strip_suffix(path);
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
            let detail =
                format!("Recite can't find `{path}`. Add the file, then import the story again.");
            losses.push(Problem::new(at, detail));
        }
    }
}
