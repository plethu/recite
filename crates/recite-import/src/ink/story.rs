//! What the names in a story stand for, across all its files.
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use super::INK;
use super::expression::parts;
use super::scan;
use super::syntax::{File, Flow, ItemKind, Parameter, visit};
use super::visits::Visits;
use crate::names::TakenNames;
use crate::script::expression::Token;

/// The knot and stitch that something is in. Neither, before the first knot.
#[derive(Clone, Copy, Default)]
pub(super) struct Scope<'a> {
    pub(super) knot: Option<&'a str>,
    pub(super) stitch: Option<&'a str>,
}

impl Scope<'_> {
    pub(super) fn title(self) -> String {
        let names = self.knot.into_iter().chain(self.stitch);
        names.collect::<Vec<_>>().join(".")
    }

    /// The title of a label here.
    pub(super) fn label(self, label: &str) -> String {
        match self.title() {
            title if title.is_empty() => label.to_owned(),
            title => format!("{title}.{label}"),
        }
    }
}

impl<'a> File<'a> {
    /// Each part that plays, with the names around it.
    pub(super) fn flows(&self) -> impl Iterator<Item = (Scope<'a>, &Flow<'a>)> {
        let knots = self.knots.iter().flat_map(|knot| {
            let scope = Scope {
                knot: Some(knot.name),
                stitch: None,
            };
            let stitches = knot.stitches.iter().map(move |stitch| {
                let stitch_scope = Scope {
                    stitch: Some(stitch.name),
                    ..scope
                };
                (stitch_scope, &stitch.flow)
            });
            std::iter::once((scope, &knot.flow)).chain(stitches)
        });
        std::iter::once((Scope::default(), &self.opening)).chain(knots)
    }
}

/// What a variable holds, as far as it changes what's true.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Kind {
    Number,
    /// How many times something played, which is never less than 0.
    Count,
    Boolean,
    Text,
}

pub(super) struct Story<'a> {
    variables: BTreeMap<&'a str, Option<Kind>>,
    constants: BTreeMap<&'a str, Vec<Token<'a>>>,
    /// Every `LIST`, and what can be in one.
    lists: BTreeSet<&'a str>,
    /// The title of each place that can be jumped to, by each path to it.
    places: BTreeMap<String, String>,
    /// The functions that a story leaves to its game.
    externals: BTreeSet<&'a str>,
    /// The other functions that only have `~` lines: what they're given, and the lines.
    functions: BTreeMap<&'a str, (Vec<Parameter<'a>>, Vec<&'a str>)>,
    pub(super) visits: Visits,
}

impl<'a> Story<'a> {
    /// Reads the names in `files`. Every name that's in use goes in `taken`.
    pub(super) fn new(files: &[File<'a>], taken: &mut TakenNames) -> Self {
        let mut story = Self {
            variables: BTreeMap::new(),
            constants: BTreeMap::new(),
            lists: BTreeSet::new(),
            places: places(files),
            externals: BTreeSet::new(),
            functions: BTreeMap::new(),
            visits: Visits::default(),
        };
        for (_, flow) in files.iter().flat_map(File::flows) {
            visit(&flow.items, &mut |item| match item.kind {
                ItemKind::Variable(source) => {
                    if let Some((name, value)) = declared(source) {
                        taken.claim(name);
                        story.variables.insert(name, kind(&value));
                    }
                }
                ItemKind::Constant(source) => {
                    if let Some((name, value)) = declared(source) {
                        taken.claim(name);
                        story.constants.insert(name, value);
                    }
                }
                ItemKind::List(source) => {
                    let names = source.split(['=', ',', '(', ')']).map(str::trim);
                    story.lists.extend(names.filter(|name| !name.is_empty()));
                }
                ItemKind::External(source) => {
                    let name = scan::name(source).map(|(name, _)| name);
                    story.externals.extend(name);
                }
                _ => {}
            });
        }
        for function in files.iter().flat_map(|file| &file.functions) {
            if let Some(logic) = &function.logic
                && !story.is_external(function.name)
            {
                let function = (function.name, (function.parameters.clone(), logic.clone()));
                story.functions.extend([function]);
            }
        }
        story.visits = Visits::new(files, &story, taken);
        story
    }

    /// The title of the place that `path` leads to from `scope`.
    pub(super) fn place(&self, scope: Scope<'_>, path: &str) -> Option<&str> {
        self.path(scope, path).map(|(_, title)| title)
    }

    /// The title that a jump to `path` from `scope` goes to.
    pub(super) fn target(&self, scope: Scope<'_>, path: &str) -> Option<&str> {
        let title = self.place(scope, path)?;
        Some(self.visits.target(&scope.title(), title))
    }

    /// The whole path of the place that `path` leads to from `scope`, and its title.
    pub(super) fn path(&self, scope: Scope<'_>, path: &str) -> Option<(&str, &str)> {
        let knot = Scope {
            stitch: None,
            ..scope
        };
        [scope, knot, Scope::default()]
            .into_iter()
            .find_map(|scope| {
                let (path, title) = self.places.get_key_value(&scope.label(path))?;
                // A label has one path that counts, and a knot isn't the stitch it starts with.
                let path = if path.contains('.') { title } else { path };
                Some((path.as_str(), title.as_str()))
            })
    }

    /// What `function` is given, and its lines, when each only has a `~`.
    pub(super) fn function(&self, function: &str) -> Option<(&[Parameter<'a>], &[&'a str])> {
        let (parameters, logic) = self.functions.get(function)?;
        Some((parameters, logic))
    }

    pub(super) fn is_external(&self, function: &str) -> bool {
        self.externals.contains(function)
    }

    fn is_in_list(&self, name: &str) -> bool {
        name.split('.').all(|name| self.lists.contains(name))
    }

    pub(super) fn is_variable(&self, name: &str) -> bool {
        self.variables.contains_key(name) || self.constants.contains_key(name)
    }

    pub(super) fn kind(&self, variable: &str) -> Option<Kind> {
        match self.variables.get(variable) {
            Some(kind) => *kind,
            None => self.visits.kind(variable),
        }
    }

    /// What `name` stands for in an expression.
    pub(super) fn named(&self, scope: Scope<'_>, name: &'a str) -> Result<Vec<Token<'a>>, String> {
        if self.variables.contains_key(name) {
            return Ok(vec![Token::Variable(name.into())]);
        }
        if let Some(value) = self.constants.get(name) {
            return Ok(value.clone());
        }
        let visits = self.path(scope, name);
        Ok(match visits {
            Some((path, _)) => match self.visits.variable(path) {
                Some(variable) => vec![Token::Variable(Cow::Owned(variable.to_owned()))],
                None => vec![Token::Name(name)],
            },
            None if INK.functions.contains(&name) => vec![Token::Name(name)],
            None if self.is_in_list(name) => {
                return Err(format!(
                    "Recite has no lists. Check or change `{name}` with a function in your game."
                ));
            }
            None => return Err(format!("No `VAR`, knot or label is called `{name}`.")),
        })
    }
}

/// The name that a declaration gives a value.
fn declared(source: &str) -> Option<(&str, Vec<Token<'_>>)> {
    let mut tokens = parts(source).ok()?.into_iter();
    match (tokens.next()?, tokens.next()?) {
        (Token::Name(name), Token::Symbol("=")) => Some((name, tokens.collect())),
        _ => None,
    }
}

fn kind(value: &[Token<'_>]) -> Option<Kind> {
    match value {
        [Token::Name("true" | "false")] => Some(Kind::Boolean),
        [Token::Text(_)] => Some(Kind::Text),
        [Token::Number(_)] | [Token::Symbol("-"), Token::Number(_)] => Some(Kind::Number),
        _ => None,
    }
}

/// The title of each place that can be jumped to, by each path to it.
fn places(files: &[File<'_>]) -> BTreeMap<String, String> {
    let mut places = BTreeMap::new();
    // From elsewhere in its knot, a label can be named without the stitch it's in.
    let mut short = Vec::new();
    for knot in files.iter().flat_map(|file| &file.knots) {
        let scope = Scope {
            knot: Some(knot.name),
            stitch: None,
        };
        let title = scope.title();
        // Ink plays the first stitch of a knot with nothing before it.
        let start = match knot.stitches.first() {
            Some(stitch) if knot.flow.is_silent() => scope.label(stitch.name),
            _ => title.clone(),
        };
        places.insert(title, start);
        for stitch in &knot.stitches {
            let title = scope.label(stitch.name);
            places.insert(title.clone(), title);
        }
    }
    for (scope, flow) in files.iter().flat_map(File::flows) {
        let mut add = |label: Option<&str>| {
            if let Some(label) = label {
                let title = scope.label(label);
                let knot = Scope {
                    stitch: None,
                    ..scope
                };
                short.push((knot.label(label), title.clone()));
                places.entry(title.clone()).or_insert(title);
            }
        };
        visit(&flow.items, &mut |item| match &item.kind {
            ItemKind::Label(label) => add(Some(label)),
            ItemKind::Choices(choices) => {
                for choice in choices {
                    add(choice.label);
                }
            }
            _ => {}
        });
    }
    for (path, title) in short {
        places.entry(path).or_insert(title);
    }
    places
}
