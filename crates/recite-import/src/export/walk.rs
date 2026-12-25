//! Reads a project's sources into a [`Sink`].
use recite_core::ast::{
    Argument, Block, CallArgument, Choice, DivertTarget, IfBranch, Line, MatchBranch, MatchPattern,
    SourceFile, Statement,
};
use recite_core::schema::{ArgumentPlaces, ParameterDefinition, ProjectSchema};
use recite_core::{SourceSpan, SpeakerId};

use super::ExportError;
use super::sink::{self, Branch, CasePosition, Jump, Sink, Target};

pub(super) fn walk(
    file: &SourceFile,
    text: &str,
    schema: Option<&ProjectSchema>,
    sink: &mut impl Sink,
) -> Result<(), ExportError> {
    for comment in opening_comments(text) {
        sink.comment(comment.trim());
    }
    for block in &file.blocks {
        sink.block(&sink::Block {
            id: block.id.as_str(),
            metadata: &block.metadata,
            span: &block.span,
        });
        Walker {
            schema,
            text,
            block,
            sink,
        }
        .statements(&block.statements, Depth::Block)?;
    }
    Ok(())
}

/// A call's arguments in schema order.
pub(super) fn ordered<'a>(
    args: &'a [CallArgument],
    params: Option<&[ParameterDefinition]>,
) -> Vec<&'a Argument> {
    if args.iter().all(|argument| argument.name.is_none()) {
        return args.iter().map(|argument| &argument.value).collect();
    }
    ArgumentPlaces::new(params.unwrap_or_default(), args)
        .arguments()
        .iter()
        .flatten()
        .map(|index| &args[*index].value)
        .collect()
}

pub(super) fn condition_parameters<'a>(
    schema: Option<&'a ProjectSchema>,
    function: &str,
) -> Option<&'a [ParameterDefinition]> {
    let definition = schema?.conditions.get(function)?;
    Some(&definition.params)
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Depth {
    Block,
    Branch,
}

/// Whether play can go on past some statements.
#[derive(Clone, Copy, Eq, PartialEq)]
enum After {
    Reachable,
    /// They end in choices, which all lead elsewhere.
    Unreachable,
}

struct Walker<'a, S> {
    schema: Option<&'a ProjectSchema>,
    /// The file's source.
    text: &'a str,
    block: &'a Block,
    sink: &'a mut S,
}

impl<S: Sink> Walker<'_, S> {
    fn statements(&mut self, statements: &[Statement], depth: Depth) -> Result<After, ExportError> {
        for (index, statement) in statements.iter().enumerate() {
            match statement {
                Statement::Line(line) => {
                    self.line(line)?;
                    if !line.statements.is_empty() {
                        self.prompt(&line.statements)?;
                        self.unreachable(&statements[index + 1..]);
                        return Ok(After::Unreachable);
                    }
                }
                Statement::Choice(_) => {
                    let after = self.prompt(&statements[index..])?;
                    self.unreachable(after);
                    return Ok(After::Unreachable);
                }
                Statement::Divert(divert) => {
                    let closes_block = depth == Depth::Block
                        && statements[index + 1..]
                            .iter()
                            .all(|later| matches!(later, Statement::Comment(_)));
                    self.sink.jump(&Jump {
                        target: target(&divert.target),
                        span: &divert.span,
                        closes_block,
                    });
                }
                Statement::If(branch) => self.if_branch(branch)?,
                Statement::Match(branch) => {
                    if self.match_branch(branch)? == After::Unreachable {
                        self.unreachable(&statements[index + 1..]);
                        return Ok(After::Unreachable);
                    }
                }
                Statement::Effect(effect) => {
                    let params = self
                        .schema
                        .and_then(|schema| schema.effects.get(&effect.function))
                        .map(|definition| definition.params.as_slice());
                    self.sink.effect(&sink::Effect {
                        mode: effect.mode,
                        function: &effect.function,
                        args: ordered(&effect.args, params),
                        span: &effect.span,
                    });
                }
                Statement::Comment(comment) => self.sink.comment(comment.text.trim()),
            }
        }
        Ok(After::Reachable)
    }

    fn line(&mut self, line: &Line) -> Result<(), ExportError> {
        let id = line
            .id
            .as_ref()
            .ok_or_else(|| ExportError::MissingId(line.span.clone()))?;
        self.sink.line(&sink::Line {
            id: id.as_str(),
            speaker: line
                .speaker
                .as_ref()
                .or(self.block.default_speaker.as_ref())
                .map(SpeakerId::as_str),
            text: &line.source_text,
            plural: line.plural_source_text.as_ref(),
            bindings: line.interpolation_bindings(self.schema),
            metadata: &line.metadata,
        });
        Ok(())
    }

    /// Writes the choices at the start of `statements`, which are offered together, and returns
    /// what follows them.
    fn prompt<'s>(&mut self, statements: &'s [Statement]) -> Result<&'s [Statement], ExportError> {
        let choices = statements
            .iter()
            .enumerate()
            .take_while(|(_, statement)| {
                matches!(statement, Statement::Choice(_) | Statement::Comment(_))
            })
            .filter(|(_, statement)| matches!(statement, Statement::Choice(_)))
            .last()
            .map_or(0, |(last, _)| last + 1);
        let (choices, after) = statements.split_at(choices);
        for statement in choices {
            match statement {
                Statement::Choice(choice) => self.choice(choice)?,
                Statement::Comment(comment) => self.sink.comment(comment.text.trim()),
                _ => {}
            }
        }
        self.sink.end_prompt();
        Ok(after)
    }

    /// Keeps what follows a prompt as comments. Every choice leads elsewhere, so it never plays,
    /// and a tool could offer its choices with the prompt's.
    fn unreachable(&mut self, mut statements: &[Statement]) {
        while let [Statement::Comment(comment), rest @ ..] = statements {
            self.sink.comment(comment.text.trim());
            statements = rest;
        }
        let Some(first) = statements.first().map(span) else {
            return;
        };
        self.sink.unreachable(first);
        let start = first.start.line() as usize;
        let mut end = start;
        for statement in statements {
            statement.visit_depth_first(&mut |inner| end = end.max(last_line(inner)));
        }
        let lines = self.text.lines().skip(start - 1).take(end + 1 - start);
        let mut indent = None;
        for line in lines {
            let own = line.len() - line.trim_start().len();
            let shared = own.min(*indent.get_or_insert(own));
            self.sink.comment(&line[shared..]);
        }
    }

    fn choice(&mut self, choice: &Choice) -> Result<(), ExportError> {
        let id = choice
            .id
            .as_ref()
            .ok_or_else(|| ExportError::MissingId(choice.span.clone()))?;
        let jump = choice
            .target
            .as_ref()
            .ok_or_else(|| ExportError::MissingTarget(choice.span.clone()))?;
        self.sink.choice(&sink::Choice {
            id: id.as_str(),
            text: &choice.source_text,
            bindings: choice.interpolation_bindings(self.schema),
            metadata: &choice.metadata,
            requires: choice
                .availability_requirement
                .as_ref()
                .map(|requirement| &requirement.condition),
            reason: choice
                .availability_reason_override
                .as_ref()
                .map(|reason| reason.reason_id.as_str()),
            echo: &choice.echo,
            target: target(&jump.target),
            span: &choice.span,
        });
        Ok(())
    }

    fn if_branch(&mut self, branch: &IfBranch) -> Result<(), ExportError> {
        self.sink.branch(&Branch::If(&branch.condition));
        self.statements(&branch.then_statements, Depth::Branch)?;
        if !branch.else_statements.is_empty() {
            self.sink.branch(&Branch::Otherwise);
            self.statements(&branch.else_statements, Depth::Branch)?;
        }
        self.sink.branch(&Branch::End);
        Ok(())
    }

    fn match_branch(&mut self, branch: &MatchBranch) -> Result<After, ExportError> {
        let call = &branch.scrutinee;
        let params = condition_parameters(self.schema, &call.function);
        let mut position = CasePosition::First;
        for arm in &branch.arms {
            match &arm.pattern {
                MatchPattern::Variant(value) => self.sink.branch(&Branch::Case {
                    position,
                    function: &call.function,
                    args: ordered(&call.args, params),
                    value,
                    span: &call.span,
                }),
                // On its own, a wildcard always runs.
                MatchPattern::Wildcard if position == CasePosition::First => {
                    return self.statements(&arm.statements, Depth::Branch);
                }
                MatchPattern::Wildcard => self.sink.branch(&Branch::Otherwise),
            }
            position = CasePosition::Later;
            self.statements(&arm.statements, Depth::Branch)?;
        }
        if position == CasePosition::Later {
            self.sink.branch(&Branch::End);
        }
        Ok(After::Reachable)
    }
}

const fn span(statement: &Statement) -> &SourceSpan {
    match statement {
        Statement::Line(line) => &line.span,
        Statement::Choice(choice) => &choice.span,
        Statement::Divert(divert) => &divert.span,
        Statement::If(branch) => &branch.span,
        Statement::Match(branch) => &branch.span,
        Statement::Effect(effect) => &effect.span,
        Statement::Comment(comment) => &comment.span,
    }
}

fn last_line(statement: &Statement) -> usize {
    let texts = match statement {
        Statement::Line(line) => [Some(&line.source_text), line.plural_source_text.as_ref()],
        Statement::Choice(choice) => [Some(&choice.source_text), None],
        _ => [None, None],
    };
    let text_ends = texts
        .into_iter()
        .flatten()
        .map(|text| text.span.start.line() as usize + text.text.matches('\n').count());
    let span = span(statement);
    let end = match span.end {
        Some(end) if end.column() > 1 => end.line(),
        Some(end) => span.start.line().max(end.line() - 1),
        None => span.start.line(),
    };
    text_ends.fold(end as usize, usize::max)
}

/// The comments before a file's first block, which its blocks don't hold.
pub(super) fn opening_comments(text: &str) -> impl Iterator<Item = &str> {
    text.lines()
        .map(str::trim)
        .take_while(|line| !line.starts_with("::"))
        .filter_map(|line| line.strip_prefix('#'))
}

fn target(target: &DivertTarget) -> Target<'_> {
    match target {
        DivertTarget::Block(reference) => Target::Block(reference.block_id.as_str()),
        DivertTarget::End => Target::End,
    }
}
