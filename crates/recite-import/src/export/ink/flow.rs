//! Ink statements laid out in knots and conditionals, so that play never runs out or on.
use recite_core::{Indent, SourceSpan};

/// Ends the turn when a branch above offered choices. Ink would otherwise go on past them.
const WAIT_FOR_CHOICE: &str = "{ CHOICE_COUNT() > 0: -> DONE }";
/// Does nothing, in a branch that would be empty.
const NOTHING: &str = "{false: }";
pub(super) const END: &str = "-> END";

#[derive(Default)]
pub(super) struct Flow {
    indent: Indent,
    branches: Vec<OpenBranch>,
    prompt: Prompt,
    knot: Knot,
    out: String,
}

/// A conditional whose closing brace isn't written yet.
struct OpenBranch {
    offers_choices: bool,
    is_empty: bool,
}

/// The choices offered together so far.
#[derive(Default)]
enum Prompt {
    #[default]
    None,
    /// They can all be unavailable at once. The first is here.
    Conditional(SourceSpan),
    /// One is always available.
    Available,
}

#[derive(Clone, Copy, Default, Eq, PartialEq)]
enum Knot {
    #[default]
    None,
    /// It would run out, which is an error in Ink.
    Unfinished,
    /// It ends in a divert or choices.
    Finished,
}

impl Flow {
    /// The file so far, ready for the next.
    pub(super) fn finish_file(&mut self) -> String {
        self.finish_knot();
        std::mem::take(&mut self.out)
    }

    pub(super) fn knot(&mut self, name: &str) {
        self.finish_knot();
        if !self.out.is_empty() {
            self.out.push('\n');
        }
        self.write(&format!("=== {name} ==="));
        self.knot = Knot::Unfinished;
    }

    fn finish_knot(&mut self) {
        if std::mem::take(&mut self.knot) == Knot::Unfinished {
            self.write(END);
        }
    }

    /// Writes a statement that play goes on from.
    pub(super) fn statement(&mut self, statement: &str) {
        self.play(statement, Knot::Unfinished);
    }

    pub(super) fn divert(&mut self, divert: &str) {
        self.play(divert, Knot::Finished);
    }

    /// Writes a choice and where it leads. `condition` is where it is, when it has one.
    pub(super) fn choice(&mut self, choice: &str, divert: &str, condition: Option<&SourceSpan>) {
        self.prompt = match (std::mem::take(&mut self.prompt), condition) {
            (Prompt::None, Some(span)) => Prompt::Conditional(span.clone()),
            (Prompt::Conditional(first), Some(_)) => Prompt::Conditional(first),
            (Prompt::Available, _) | (_, None) => Prompt::Available,
        };
        self.play(choice, Knot::Finished);
        // On the choice's own line, Ink can show a blank line before what it leads to.
        self.write_at(self.branches.len() + 1, divert);
        if let Some(branch) = self.branches.last_mut() {
            branch.offers_choices = true;
        }
    }

    /// Ends the choices offered together. Returns the first when the story has to end if they're
    /// all unavailable, since Ink stops with an error when it has none to offer.
    pub(super) fn end_prompt(&mut self) -> Option<SourceSpan> {
        let Prompt::Conditional(first) = std::mem::take(&mut self.prompt) else {
            return None;
        };
        self.write(&format!("+ {END}"));
        Some(first)
    }

    /// Opens a conditional.
    pub(super) fn open(&mut self, condition: &str) {
        self.statement(&format!("{{ {condition}:"));
        self.branches.push(OpenBranch {
            offers_choices: false,
            is_empty: true,
        });
    }

    /// Starts the open conditional's first or next case.
    pub(super) fn case(&mut self, condition: &str) {
        self.write_at(self.branches.len() - 1, &format!("- {condition}:"));
    }

    /// Ends a case's statements, before the next case or the conditional's end.
    pub(super) fn end_case(&mut self) {
        let is_empty = self
            .branches
            .last_mut()
            .is_some_and(|branch| std::mem::replace(&mut branch.is_empty, true));
        if is_empty {
            self.write(NOTHING);
        }
    }

    pub(super) fn close(&mut self) {
        let offers_choices = self
            .branches
            .pop()
            .is_some_and(|branch| branch.offers_choices);
        self.write("}");
        if offers_choices {
            self.statement(WAIT_FOR_CHOICE);
            if let Some(outer) = self.branches.last_mut() {
                outer.offers_choices = true;
            }
        }
    }

    /// Writes a line that doesn't play, such as a comment.
    pub(super) fn write(&mut self, line: &str) {
        self.write_at(self.branches.len(), line);
    }

    fn play(&mut self, statement: &str, then: Knot) {
        match self.branches.last_mut() {
            Some(branch) => branch.is_empty = false,
            None => self.knot = then,
        }
        self.write(statement);
    }

    fn write_at(&mut self, depth: usize, line: &str) {
        self.out.push_str(&self.indent.levels(depth));
        self.out.push_str(line);
        self.out.push('\n');
    }
}
