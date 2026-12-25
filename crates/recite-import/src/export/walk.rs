//! Reads a project's sources into a [`Sink`].
use recite_core::SpeakerId;
use recite_core::ast::{
    Argument, Block, CallArgument, Choice, DivertTarget, IfBranch, Line, MatchBranch, MatchPattern,
    SourceFile, Statement,
};
use recite_core::schema::{ArgumentPlaces, ParameterDefinition, ProjectSchema};

use super::ExportError;
use super::sink::{self, Branch, CasePosition, Jump, Sink, Target};

pub(super) fn walk(
    file: &SourceFile,
    text: &str,
    schema: Option<&ProjectSchema>,
    sink: &mut impl Sink,
) -> Result<(), ExportError> {
    for comment in opening_comments(text) {
        sink.comment(comment);
    }
    for block in &file.blocks {
        sink.block(&sink::Block {
            id: block.id.as_str(),
            metadata: &block.metadata,
            span: &block.span,
        });
        Walker {
            schema,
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

struct Walker<'a, S> {
    schema: Option<&'a ProjectSchema>,
    block: &'a Block,
    sink: &'a mut S,
}

impl<S: Sink> Walker<'_, S> {
    fn statements(&mut self, statements: &[Statement], depth: Depth) -> Result<(), ExportError> {
        for (index, statement) in statements.iter().enumerate() {
            match statement {
                Statement::Line(line) => self.line(line)?,
                Statement::Choice(choice) => self.choice(choice)?,
                Statement::Divert(divert) => {
                    let closes_block = depth == Depth::Block
                        && statements[index + 1..]
                            .iter()
                            .all(|later| matches!(later, Statement::Comment(_)));
                    self.sink.jump(&Jump {
                        target: target(&divert.target),
                        closes_block,
                    });
                }
                Statement::If(branch) => self.if_branch(branch)?,
                Statement::Match(branch) => self.match_branch(branch)?,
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
                Statement::Comment(comment) => self.sink.comment(&comment.text),
            }
        }
        Ok(())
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
        self.statements(&line.statements, Depth::Branch)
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

    fn match_branch(&mut self, branch: &MatchBranch) -> Result<(), ExportError> {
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
        Ok(())
    }
}

/// The comments before a file's first block, which its blocks don't hold.
fn opening_comments(text: &str) -> impl Iterator<Item = &str> {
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
