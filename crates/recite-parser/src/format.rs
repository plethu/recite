//! Canonical layout for `.recite` source, shared by `recite fmt` and the language server.
//!
//! Formatting changes only whitespace outside quoted values and prose text: indentation, the
//! spacing between a statement's marker and fields, trailing whitespace after statements and
//! comments, blank-line runs and line endings. Nesting is read from indentation the same way the
//! parser lowers it, so the formatted file means exactly what the original did.

use recite_core::ast::{Statement, StatementKind};
use recite_core::{Diagnostic, DiagnosticSeverity};

use crate::header::{fields_after_prefix, rest_after_field, rest_after_prefix};
use crate::layout::{ClassifiedLine, classify_line};
use crate::markers::StatementMarker;
use crate::source::{LogicalLine, LogicalLines};

const INDENT: &str = "  ";

/// A formatted file and the input lines it changed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Formatted {
    text: String,
    changes: Vec<LineChange>,
}

impl Formatted {
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Changed input lines in order. Lines not listed are kept as they were.
    #[must_use]
    pub fn changes(&self) -> &[LineChange] {
        &self.changes
    }

    #[must_use]
    pub fn is_unchanged(&self) -> bool {
        self.changes.is_empty()
    }
}

/// One input line, counted from zero, and what replaces it including its line ending.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LineChange {
    pub line: u32,
    /// `None` removes the line.
    pub replacement: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum FormatError {
    /// The file has errors, and re-indenting broken nesting could change what it means.
    Malformed(Vec<Diagnostic>),
    /// The output would differ from the input in more than whitespace, would nest any statement
    /// differently, or would not parse cleanly. This is a formatter defect; nothing should be
    /// written.
    Unsafe,
}

/// Format one source file, or explain why it was left alone.
///
/// # Errors
///
/// [`FormatError::Malformed`] when the file has error diagnostics, and [`FormatError::Unsafe`]
/// when the result fails the formatter's own safety check.
pub fn format_source(path: &str, source: &str) -> Result<Formatted, FormatError> {
    let before = Lowered::new(path, source);
    if !before.errors.is_empty() {
        return Err(FormatError::Malformed(before.errors));
    }
    let lines: Vec<LogicalLine<'_>> = LogicalLines::new(source).collect();
    let newline = lines
        .iter()
        .map(|line| line.newline)
        .find(|newline| !newline.is_empty())
        .unwrap_or("\n");
    let mut output: Vec<Option<String>> = canonical_lines(&lines);
    drop_redundant_blank_lines(&lines, &mut output);

    let mut text = String::with_capacity(source.len());
    let mut changes = Vec::new();
    for (line, formatted) in lines.iter().zip(output) {
        let replacement = formatted.map(|content| content + newline);
        let original = [line.text, line.newline].concat();
        if replacement.as_deref() != Some(original.as_str()) {
            changes.push(LineChange {
                line: line.number - 1,
                replacement: replacement.clone(),
            });
        }
        text.push_str(replacement.as_deref().unwrap_or_default());
    }
    let after = Lowered::new(path, &text);
    if !only_whitespace_differs(source, &text)
        || !after.errors.is_empty()
        || after.nesting != before.nesting
    {
        return Err(FormatError::Unsafe);
    }
    Ok(Formatted { text, changes })
}

/// What the formatter's safety check reads from one lowering of a file.
struct Lowered {
    errors: Vec<Diagnostic>,
    nesting: Vec<Nesting>,
}

/// Each block's statements by kind, with the bodies they open, in source order.
#[derive(Debug, PartialEq)]
enum Nesting {
    Block,
    Statement(StatementKind),
    Enter,
    Leave,
}

impl Lowered {
    fn new(path: &str, source: &str) -> Self {
        let lowered = crate::lower_source_file(path, source);
        let mut nesting = Vec::new();
        for block in &lowered.source_file.blocks {
            nesting.push(Nesting::Block);
            nest(&block.statements, &mut nesting);
        }
        let errors = lowered
            .diagnostics
            .into_iter()
            .filter(|diagnostic| diagnostic.severity == DiagnosticSeverity::Error)
            .collect();
        Self { errors, nesting }
    }
}

fn nest(statements: &[Statement], nesting: &mut Vec<Nesting>) {
    nesting.push(Nesting::Enter);
    for statement in statements {
        nesting.push(Nesting::Statement(statement.kind()));
        match statement {
            Statement::Line(line) => nest(&line.statements, nesting),
            Statement::Choice(choice) => nest(&choice.statements, nesting),
            Statement::If(branch) => {
                nest(&branch.then_statements, nesting);
                nest(&branch.else_statements, nesting);
            }
            Statement::Match(branch) => {
                for arm in &branch.arms {
                    nest(&arm.statements, nesting);
                }
            }
            Statement::Divert(_) | Statement::Effect(_) | Statement::Comment(_) => {}
        }
    }
    nesting.push(Nesting::Leave);
}

/// Every line re-indented and respaced, with blank lines emptied. Blank lines are `Some("")`.
fn canonical_lines(lines: &[LogicalLine<'_>]) -> Vec<Option<String>> {
    // Each open header's source indentation and canonical depth.
    let mut open: Vec<(usize, usize)> = Vec::new();
    lines
        .iter()
        .map(|&line| {
            let class = classify_line(line);
            if class == ClassifiedLine::Blank {
                return Some(String::new());
            }
            if class == ClassifiedLine::Statement(StatementMarker::Block) {
                open.clear();
                return Some(statement(line, StatementMarker::Block));
            }
            let indent = line.indent_len();
            while open.last().is_some_and(|&(header, _)| header >= indent) {
                open.pop();
            }
            let depth = open.last().map_or(0, |&(_, depth)| depth + 1);
            let content = match class {
                ClassifiedLine::Statement(marker) => {
                    if opens_body(marker) {
                        open.push((indent, depth));
                    }
                    statement(line, marker)
                }
                _ => line.trimmed_content().to_owned(),
            };
            Some(INDENT.repeat(depth) + &content)
        })
        .collect()
}

const fn opens_body(marker: StatementMarker) -> bool {
    matches!(
        marker,
        StatementMarker::Line
            | StatementMarker::Choice
            | StatementMarker::If
            | StatementMarker::Else
            | StatementMarker::Match
            | StatementMarker::Case
    )
}

/// A statement's marker and fields separated by single spaces. Quoted values, effect calls and
/// conditions keep their inner spacing.
fn statement(line: LogicalLine<'_>, marker: StatementMarker) -> String {
    let trimmed = line.trimmed_content();
    let prefix = marker.text();
    let mut parts = vec![prefix];
    match marker {
        StatementMarker::Comment => return trimmed.trim_end().to_owned(),
        StatementMarker::If | StatementMarker::Else | StatementMarker::Match => {
            parts.push(rest_after_prefix(trimmed, prefix, 0).text.trim_end());
        }
        StatementMarker::Effect => {
            let mut fields = fields_after_prefix(trimmed, prefix, 0, 0);
            if let Some(mode) = fields.next() {
                parts.push(mode.text);
                parts.push(rest_after_field(trimmed, mode).text.trim_end());
            }
        }
        StatementMarker::Block
        | StatementMarker::Line
        | StatementMarker::Choice
        | StatementMarker::Divert
        | StatementMarker::Case => {
            parts.extend(fields_after_prefix(trimmed, prefix, 0, 0).map(|field| field.text));
        }
    }
    parts.retain(|part| !part.is_empty());
    parts.join(" ")
}

/// Collapse blank-line runs to one and drop them at the ends of the file. A run between two prose
/// lines of the same body is part of that prose and stays as it is.
fn drop_redundant_blank_lines(lines: &[LogicalLine<'_>], output: &mut [Option<String>]) {
    let content: Vec<usize> = (0..lines.len())
        .filter(|&index| classify_line(lines[index]) != ClassifiedLine::Blank)
        .collect();
    let (Some(&first), Some(&last)) = (content.first(), content.last()) else {
        output.iter_mut().for_each(|line| *line = None);
        return;
    };
    output[..first].iter_mut().for_each(|line| *line = None);
    output[last + 1..].iter_mut().for_each(|line| *line = None);
    for pair in content.windows(2) {
        let (before, after) = (pair[0], pair[1]);
        let blank = before + 1..after;
        if blank.is_empty() || within_prose(lines, output, before, after) {
            continue;
        }
        output[blank.start + 1..blank.end]
            .iter_mut()
            .for_each(|line| *line = None);
    }
}

/// Whether two content lines are prose at the same depth with only blank lines between them.
fn within_prose(
    lines: &[LogicalLine<'_>],
    output: &[Option<String>],
    before: usize,
    after: usize,
) -> bool {
    let prose = |index: usize| classify_line(lines[index]) == ClassifiedLine::Prose;
    let depth = |index: usize| {
        output[index]
            .as_deref()
            .map(|line| line.len() - line.trim_start_matches(' ').len())
    };
    prose(before) && prose(after) && depth(before) == depth(after)
}

fn only_whitespace_differs(before: &str, after: &str) -> bool {
    let visible = |text: &str| {
        text.chars()
            .filter(|character| !character.is_whitespace())
            .collect::<String>()
    };
    visible(before) == visible(after)
}
