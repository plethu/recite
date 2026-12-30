use recite_core::{
    SourceExtent, SourceSpan,
    ast::{
        Block, Choice, ChoiceVisibility, Divert, Effect, IfBranch, Line, MatchArm, MatchBranch,
        SourceFile, Statement,
    },
    lexical::name_refused_later,
    schema::MetadataTarget,
};

use super::arguments::argument_spans;
use super::metadata::MetadataValidationContext;
use super::participation::ValidationCompleteness;
use super::state::Validator;
use crate::diagnostics::{self, ArgumentOwner as A, SourceSpanOwner as O};

mod interpolation;
mod match_arms;
mod match_variants;

impl<'a> Validator<'a> {
    pub(super) fn validate_block(&mut self, source_file: &'a SourceFile, block: &'a Block) {
        if self.participation.ast_structure() == ValidationCompleteness::Complete {
            self.validate_span(source_file, &block.span, O::Block);
        }
        if self.participation.ast_structure() == ValidationCompleteness::Complete
            && self.participation.metadata() == ValidationCompleteness::Complete
        {
            self.validate_metadata(
                source_file,
                MetadataValidationContext {
                    target: MetadataTarget::Block,
                    line_speaker: None,
                    block_default_speaker: None,
                    metadata: &block.metadata,
                },
            );
        }
        if self.participation.block_definitions() == ValidationCompleteness::Complete {
            self.warn_if_refused_later(block.id.as_str(), || {
                block.id_span.as_ref().unwrap_or(&block.span).clone()
            });
            self.validate_block_id(source_file, block);
            self.validate_default_block(block);
        }
        if self.participation.metadata() == ValidationCompleteness::Complete
            && let Some(speaker) = &block.default_speaker
        {
            self.validate_speaker(speaker.as_str(), block.default_speaker_extent, &block.span);
        }
    }

    /// A speaker must be declared when the schema keeps a speaker registry.
    fn validate_speaker(
        &mut self,
        speaker: &str,
        value: Option<SourceExtent>,
        fallback: &SourceSpan,
    ) {
        let span = || {
            value.map_or_else(
                || fallback.clone(),
                |value| value.in_file(fallback.file.clone()),
            )
        };
        let Some(schema) = self
            .schema
            .loaded()
            .filter(|schema| !schema.speakers.is_empty())
        else {
            self.warn_if_refused_later(speaker, span);
            return;
        };
        if schema.speakers.contains_key(speaker) {
            return;
        }
        let suggestion =
            super::suggest::suggest(speaker, schema.speakers.keys().map(String::as_str));
        self.diagnostics
            .push(diagnostics::unknown_speaker(speaker, span(), suggestion));
    }

    /// For the names dialogue makes up. The schema checks the names it declares.
    pub(super) fn warn_if_refused_later(&mut self, name: &str, span: impl FnOnce() -> SourceSpan) {
        self.diagnostics.extend(name_refused_later(name, span));
    }

    pub(super) fn validate_statement_with_block(
        &mut self,
        source_file: &'a SourceFile,
        statement: &'a Statement,
        block_default_speaker: Option<&'a str>,
    ) {
        match statement {
            Statement::Line(line) => {
                self.validate_line(source_file, line, block_default_speaker);
                for statement in &line.statements {
                    if self.participation.ast_structure() == ValidationCompleteness::Complete
                        && !matches!(statement, Statement::Choice(_))
                    {
                        self.diagnostics
                            .push(diagnostics::unsupported_line_child_statement(
                                line, statement,
                            ));
                    }
                    self.validate_statement_with_block(
                        source_file,
                        statement,
                        block_default_speaker,
                    );
                }
            }
            Statement::Choice(choice) => {
                self.validate_choice(source_file, choice);
                for statement in &choice.statements {
                    if self.participation.ast_structure() == ValidationCompleteness::Complete {
                        self.diagnostics
                            .push(diagnostics::unsupported_choice_child_statement(
                                choice, statement,
                            ));
                    }
                    self.validate_statement_with_block(
                        source_file,
                        statement,
                        block_default_speaker,
                    );
                }
            }
            Statement::Divert(divert) => self.validate_divert(source_file, divert),
            Statement::If(branch) => {
                self.validate_if_branch(source_file, branch);
                for statement in &branch.then_statements {
                    self.validate_statement_with_block(
                        source_file,
                        statement,
                        block_default_speaker,
                    );
                }
                for statement in &branch.else_statements {
                    self.validate_statement_with_block(
                        source_file,
                        statement,
                        block_default_speaker,
                    );
                }
            }
            Statement::Match(branch) => {
                self.validate_match_branch(source_file, branch);
                self.validate_match_arm_patterns(branch);
                self.validate_match_arm_variants(branch);
                for arm in &branch.arms {
                    self.validate_match_arm(source_file, arm);
                    for statement in &arm.statements {
                        self.validate_statement_with_block(
                            source_file,
                            statement,
                            block_default_speaker,
                        );
                    }
                }
            }
            Statement::Effect(effect) => self.validate_effect(source_file, effect),
            Statement::Comment(comment) => {
                if self.participation.ast_structure() == ValidationCompleteness::Complete {
                    self.validate_span(source_file, &comment.span, O::Comment);
                }
            }
        }
    }
    pub(super) fn validate_line(
        &mut self,
        source_file: &'a SourceFile,
        line: &'a Line,
        block_default_speaker: Option<&'a str>,
    ) {
        if self.participation.ast_structure() == ValidationCompleteness::Complete {
            self.validate_span(source_file, &line.span, O::Line);
            self.validate_source_text(
                source_file,
                &line.source_text,
                O::LineSourceText,
                self.participation,
            );
            if let Some(plural_source_text) = &line.plural_source_text {
                self.validate_plural_shape(source_file, line, plural_source_text);
            }
            self.validate_line_interpolation(line);
        }
        if self.participation.ast_structure() == ValidationCompleteness::Complete
            && self.participation.metadata() == ValidationCompleteness::Complete
        {
            self.validate_metadata(
                source_file,
                MetadataValidationContext {
                    target: MetadataTarget::Line,
                    line_speaker: line.speaker.as_ref().map(|speaker| speaker.as_str()),
                    block_default_speaker,
                    metadata: &line.metadata,
                },
            );
        }

        if self.participation.metadata() == ValidationCompleteness::Complete
            && let Some(speaker) = &line.speaker
        {
            self.validate_speaker(speaker.as_str(), line.speaker_extent, &line.span);
        }

        if self.participation.stable_ids() == ValidationCompleteness::Complete {
            self.validate_line_localisable_id(line);
        }
    }

    pub(super) fn validate_choice(&mut self, source_file: &'a SourceFile, choice: &'a Choice) {
        self.validate_choice_visibility(choice);
        if self.participation.ast_structure() == ValidationCompleteness::Complete {
            self.validate_span(source_file, &choice.span, O::Choice);
            self.validate_source_text(
                source_file,
                &choice.source_text,
                O::ChoiceSourceText,
                self.participation,
            );
            self.validate_choice_interpolation(choice);
        }
        if self.participation.ast_structure() == ValidationCompleteness::Complete
            && self.participation.metadata() == ValidationCompleteness::Complete
        {
            self.validate_metadata(
                source_file,
                MetadataValidationContext {
                    target: MetadataTarget::Choice,
                    line_speaker: None,
                    block_default_speaker: None,
                    metadata: &choice.metadata,
                },
            );
        }
        if self.participation.stable_ids() == ValidationCompleteness::Complete {
            self.validate_choice_echo(choice);
        }
        if self.participation.ast_structure() == ValidationCompleteness::Complete
            && self.participation.condition_functions() == ValidationCompleteness::Complete
            && !matches!(choice.visibility, ChoiceVisibility::Otherwise { .. })
        {
            if let Some(requirement) = &choice.availability_requirement {
                self.validate_span(
                    source_file,
                    &requirement.span,
                    O::ChoiceAvailabilityRequirement,
                );
                if self.validate_condition_expression(source_file, &requirement.condition) {
                    self.validate_boolean_condition_schema(&requirement.condition);
                }
            }
            if let Some(reason) = &choice.availability_reason_override {
                self.validate_span(source_file, &reason.span, O::ChoiceAvailabilityReason);
                self.validate_span(source_file, &reason.id_span, O::ChoiceAvailabilityReasonId);
                if let Some(span) = &reason.argument_span {
                    self.validate_span(source_file, span, O::ChoiceAvailabilityReasonArguments);
                }
            }
            self.validate_choice_availability_reason(choice);
        }

        if self.participation.stable_ids() == ValidationCompleteness::Complete {
            self.validate_choice_localisable_id(choice);
        }

        if let Some(target) = &choice.target {
            if self.participation.ast_structure() == ValidationCompleteness::Complete {
                self.validate_span(source_file, &target.span, O::ChoiceTarget);
            }
            if self.participation.block_references() == ValidationCompleteness::Complete {
                self.validate_reference(source_file, &target.target, &target.span);
            }
        } else if self.participation.ast_structure() == ValidationCompleteness::Complete {
            self.diagnostics
                .push(diagnostics::missing_choice_target(choice));
        }
    }
    pub(super) fn validate_divert(&mut self, source_file: &'a SourceFile, divert: &'a Divert) {
        if self.participation.ast_structure() == ValidationCompleteness::Complete {
            self.validate_span(source_file, &divert.span, O::Divert);
        }
        if self.participation.block_references() == ValidationCompleteness::Complete {
            self.validate_reference(source_file, &divert.target, &divert.span);
        }
    }
    pub(super) fn validate_if_branch(&mut self, source_file: &'a SourceFile, branch: &'a IfBranch) {
        if self.participation.ast_structure() == ValidationCompleteness::Complete {
            self.validate_span(source_file, &branch.span, O::IfBranch);
        }
        if self.participation.ast_structure() == ValidationCompleteness::Complete
            && self.participation.condition_functions() == ValidationCompleteness::Complete
            && self.validate_condition_expression(source_file, &branch.condition)
        {
            self.validate_boolean_condition_schema(&branch.condition);
        }
    }
    pub(super) fn validate_match_branch(
        &mut self,
        source_file: &'a SourceFile,
        branch: &'a MatchBranch,
    ) {
        if self.participation.ast_structure() == ValidationCompleteness::Complete {
            self.validate_span(source_file, &branch.span, O::MatchBranch);
        }
        if self.participation.ast_structure() == ValidationCompleteness::Complete
            && self.participation.condition_functions() == ValidationCompleteness::Complete
        {
            self.validate_condition_call(source_file, &branch.scrutinee);
            self.validate_match_scrutinee_schema(&branch.scrutinee);
        }
    }
    pub(super) fn validate_match_arm(&mut self, source_file: &'a SourceFile, arm: &'a MatchArm) {
        if self.participation.ast_structure() == ValidationCompleteness::Complete {
            self.validate_span(source_file, &arm.span, O::MatchArm);
            if let Some(span) = &arm.pattern_span {
                self.validate_span(source_file, span, O::MatchArmPattern);
            }
        }
    }
    pub(super) fn validate_effect(&mut self, source_file: &'a SourceFile, effect: &'a Effect) {
        if self.participation.ast_structure() == ValidationCompleteness::Complete {
            self.validate_span(source_file, &effect.span, O::Effect);
            if let Some(span) = &effect.mode_span {
                self.validate_span(source_file, span, O::EffectMode);
            }
            if let Some(span) = &effect.function_span {
                self.validate_span(source_file, span, O::EffectFunction);
            }
            if let Some(span) = &effect.call_span {
                self.validate_span(source_file, span, O::EffectCall);
            }
            for span in effect.args.iter().flat_map(argument_spans) {
                self.validate_span(source_file, span, O::EffectArgument);
            }
        }
        if self.participation.ast_structure() == ValidationCompleteness::Complete
            && self.participation.effect_functions() == ValidationCompleteness::Complete
        {
            self.validate_arguments(&effect.args, effect.span.clone(), A::Effect);
            self.validate_effect_schema(effect);
        }
    }
}
