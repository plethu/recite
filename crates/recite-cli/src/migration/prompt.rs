//! Terminal questions for project conversion. Enter accepts the default shown in brackets, an
//! answer that can't be used is asked again, and the end of input comes back as `None` so the
//! caller can stop before writing anything.
use std::fmt::Display;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

use crate::error::CliError;
use crate::fs::display_path;
use crate::i18n::{Messages, MsgId};
use crate::ink::Ink;
use crate::item_number::ItemNumber;

pub(crate) struct Prompt<'a> {
    input: &'a mut dyn BufRead,
    pub(super) output: &'a mut dyn Write,
    pub(super) messages: &'a Messages,
    ink: Ink,
}

impl<'a> Prompt<'a> {
    pub(crate) fn new(
        input: &'a mut dyn BufRead,
        output: &'a mut dyn Write,
        messages: &'a Messages,
    ) -> Self {
        Self {
            input,
            output,
            messages,
            ink: Ink::stderr(),
        }
    }

    pub(super) fn say(&mut self, text: &str) -> Result<(), CliError> {
        writeln!(self.output, "{text}")?;
        Ok(())
    }

    /// Starts a step with a blank line, so each one stands apart in the scrollback.
    pub(super) fn section(&mut self, text: &str) -> Result<(), CliError> {
        writeln!(self.output)?;
        self.say(text)
    }

    /// Numbers the items from 1, aligned, for a later question to refer to.
    pub(crate) fn list(&mut self, items: &[String]) -> Result<(), CliError> {
        let width = items.len().to_string().len();
        for (index, item) in items.iter().enumerate() {
            self.item(&ItemNumber::of_index(index), width, item)?;
        }
        Ok(())
    }

    /// Like [`Prompt::list`], then `0` for choosing none of them.
    pub(super) fn list_or_none(&mut self, items: &[String]) -> Result<(), CliError> {
        self.list(items)?;
        let none = self.messages.text(MsgId::CliImportGuideNone);
        self.item(&0, items.len().to_string().len(), &none)
    }

    fn item(&mut self, number: &dyn Display, width: usize, text: &str) -> Result<(), CliError> {
        let number = format!("{number:>width$}");
        writeln!(self.output, "  {}  {text}", self.ink.teal_strong(number))?;
        Ok(())
    }

    pub(crate) fn confirm(
        &mut self,
        question: &str,
        default: bool,
    ) -> Result<Option<bool>, CliError> {
        let hint = self.messages.text(if default {
            MsgId::CliImportGuideYes
        } else {
            MsgId::CliImportGuideNo
        });
        loop {
            let Some(answer) = self.ask(question, &hint)? else {
                return Ok(None);
            };
            match answer.to_lowercase().as_str() {
                "" => return Ok(Some(default)),
                "y" | "yes" => return Ok(Some(true)),
                "n" | "no" => return Ok(Some(false)),
                _ => self.retry(&self.messages.text(MsgId::CliImportGuideEnterYesNo))?,
            }
        }
    }

    /// One of the listed `items`, as an index from 0. The hint names the default as well as its
    /// number, so nobody has to look back up the list.
    pub(crate) fn choose(
        &mut self,
        question: &str,
        items: &[String],
        default_index: usize,
    ) -> Result<Option<usize>, CliError> {
        let count = items.len();
        let hint = format!(
            "[{}: {}]",
            ItemNumber::of_index(default_index),
            items[default_index]
        );
        loop {
            let Some(answer) = self.ask(question, &hint)? else {
                return Ok(None);
            };
            if answer.is_empty() {
                return Ok(Some(default_index));
            }
            match number_in(&answer, count) {
                Some(index) => return Ok(Some(index)),
                None => self.retry(
                    &self
                        .messages
                        .format(MsgId::CliImportGuideEnterNumber, [("count", count)]),
                )?,
            }
        }
    }

    /// One of the `items` listed by [`Prompt::list_or_none`], or `Some(None)` for none.
    pub(super) fn choose_or_none(
        &mut self,
        question: &str,
        items: &[String],
        default_index: Option<usize>,
    ) -> Result<Option<Option<usize>>, CliError> {
        let count = items.len();
        let hint = match default_index {
            Some(index) => format!("[{}: {}]", ItemNumber::of_index(index), items[index]),
            None => format!("[0: {}]", self.messages.text(MsgId::CliImportGuideNone)),
        };
        loop {
            let Some(answer) = self.ask(question, &hint)? else {
                return Ok(None);
            };
            if answer.is_empty() {
                return Ok(Some(default_index));
            }
            match answer.parse::<usize>() {
                Ok(0) => return Ok(Some(None)),
                _ => match number_in(&answer, count) {
                    Some(index) => return Ok(Some(Some(index))),
                    None => self.retry(
                        &self
                            .messages
                            .format(MsgId::CliImportGuideEnterNumberOrNone, [("count", count)]),
                    )?,
                },
            }
        }
    }

    /// Some of `count` listed items, as indexes from 0 in list order.
    pub(super) fn choose_many(
        &mut self,
        question: &str,
        count: usize,
    ) -> Result<Option<Vec<usize>>, CliError> {
        loop {
            let Some(answer) = self.ask(question, "")? else {
                return Ok(None);
            };
            let chosen = answer
                .split(|character: char| character.is_whitespace() || character == ',')
                .filter(|word| !word.is_empty())
                .map(|word| number_in(word, count))
                .collect::<Option<Vec<_>>>();
            match chosen {
                Some(mut chosen) if !chosen.is_empty() => {
                    chosen.sort_unstable();
                    chosen.dedup();
                    return Ok(Some(chosen));
                }
                _ => self.retry(
                    &self
                        .messages
                        .format(MsgId::CliImportGuideEnterNumbers, [("count", count)]),
                )?,
            }
        }
    }

    pub(crate) fn new_folder(&mut self, suggested: &Path) -> Result<Option<PathBuf>, CliError> {
        let question = self.messages.text(MsgId::CliImportGuideFolder);
        let suggested = display_path(suggested);
        while let Some(answer) = self.text(&question, Some(&suggested))? {
            let root = PathBuf::from(answer);
            if !root.exists() && !root.is_symlink() {
                return Ok(Some(root));
            }
            let exists = self.messages.format(
                MsgId::CliImportGuideFolderExists,
                [("path", display_path(&root))],
            );
            self.retry(&exists)?;
        }
        Ok(None)
    }

    /// Free text, or `default` for an empty answer. Without a default an answer is required.
    pub(super) fn text(
        &mut self,
        question: &str,
        default: Option<&str>,
    ) -> Result<Option<String>, CliError> {
        let hint = default.map_or_else(String::new, |default| format!("[{default}]"));
        loop {
            let Some(answer) = self.ask(question, &hint)? else {
                return Ok(None);
            };
            match (answer.is_empty(), default) {
                (false, _) => return Ok(Some(answer)),
                (true, Some(default)) => return Ok(Some(default.to_owned())),
                (true, None) => {}
            }
        }
    }

    /// Writes the question and its hint, ending in the plum caret `recite play` asks with, then
    /// reads one trimmed line.
    pub(super) fn ask(&mut self, question: &str, hint: &str) -> Result<Option<String>, CliError> {
        let caret = self.ink.plum(">");
        if hint.is_empty() {
            write!(self.output, "{question} {caret} ")?;
        } else {
            write!(self.output, "{question} {} {caret} ", self.ink.teal(hint))?;
        }
        self.output.flush()?;
        let mut line = String::new();
        if self.input.read_line(&mut line)? == 0 {
            writeln!(self.output)?;
            return Ok(None);
        }
        Ok(Some(line.trim().to_owned()))
    }

    /// Says why an answer can't be used, indented under it, before the question is asked again.
    pub(super) fn retry(&mut self, message: &str) -> Result<(), CliError> {
        writeln!(self.output, "  {message}")?;
        Ok(())
    }
}

/// A number from 1 to `count`, as an index from 0.
fn number_in(answer: &str, count: usize) -> Option<usize> {
    answer
        .parse::<usize>()
        .ok()
        .filter(|number| (1..=count).contains(number))
        .map(|number| number - 1)
}

#[cfg(test)]
mod tests;
