//! Ink files as knots and stitches.
use super::lines::{Line, lines};
use super::scan::{after_word, name};
use super::syntax::{File, Flow, Function, Knot, Stitch};
use super::weave::flow;
use crate::script::syntax::{Problem, SourceLine};

enum Header<'a> {
    Knot(&'a str, &'a str),
    Function(&'a str),
    Stitch(&'a str, &'a str),
}

/// What the lines being read belong to.
enum Open<'a> {
    Opening,
    Knot(Named<'a>),
    Stitch(Named<'a>),
    /// Lines that don't play.
    Skipped,
}

struct Named<'a> {
    name: &'a str,
    /// What follows the name.
    rest: &'a str,
    at: SourceLine<'a>,
}

/// Reads a file. `choices` is how many the files before it have.
pub(super) fn read<'a>(source: &'a str, choices: &mut usize) -> File<'a> {
    let mut file = File::default();
    let mut open = Open::Opening;
    let mut body = Vec::new();
    for line in lines(source) {
        let Some(header) = header(line.text) else {
            body.push(line);
            continue;
        };
        let at = line.at;
        file.close(open, std::mem::take(&mut body), choices);
        open = match header {
            None => {
                let detail = "This knot or stitch has no name.";
                file.broken.push(Problem::new(at, detail));
                Open::Skipped
            }
            Some(Header::Knot(name, rest)) => Open::Knot(Named { name, rest, at }),
            Some(Header::Stitch(name, rest)) => Open::Stitch(Named { name, rest, at }),
            Some(Header::Function(name)) => {
                file.functions.push(Function { name, at });
                Open::Skipped
            }
        };
    }
    file.close(open, body, choices);
    file
}

/// The header that `text` is, if it's one, or none inside when it has no name.
fn header(text: &str) -> Option<Option<Header<'_>>> {
    let rest = text.strip_prefix('=')?;
    let is_knot = rest.starts_with('=');
    let rest = rest.trim_start_matches('=').trim_start();
    if let Some(function) = after_word(rest, "function") {
        return Some(name(function).map(|(name, _)| Header::Function(name)));
    }
    Some(name(rest).map(|(name, rest)| {
        let rest = rest.trim_end_matches('=').trim();
        if is_knot {
            Header::Knot(name, rest)
        } else {
            Header::Stitch(name, rest)
        }
    }))
}

impl<'a> File<'a> {
    fn close(&mut self, open: Open<'a>, body: Vec<Line<'a>>, choices: &mut usize) {
        match open {
            Open::Skipped => {}
            Open::Opening => self.opening = flow(body, choices),
            Open::Knot(knot) => self.knots.push(Knot {
                name: knot.name,
                at: knot.at,
                flow: knot.flow(body, choices),
                stitches: Vec::new(),
            }),
            Open::Stitch(stitch) => match self.knots.last_mut() {
                Some(knot) => knot.stitches.push(Stitch {
                    name: stitch.name,
                    at: stitch.at,
                    flow: stitch.flow(body, choices),
                }),
                None => {
                    let detail = "This stitch isn't in a knot.";
                    self.broken.push(Problem::new(stitch.at, detail));
                }
            },
        }
    }
}

impl<'a> Named<'a> {
    fn flow(&self, body: Vec<Line<'a>>, choices: &mut usize) -> Flow<'a> {
        // Where the author converts it by hand.
        let start = body.iter().find(|line| !line.text.is_empty());
        let start = start.map_or(self.at, |line| line.at);
        let mut flow = flow(body, choices);
        if !self.rest.is_empty() {
            let detail = format!(
                "Recite's blocks can't be given values, as in `{}{}`. Use a condition, or a `VAR`.",
                self.name, self.rest
            );
            flow.problems.insert(0, Problem::new(start, detail));
        }
        flow
    }
}
