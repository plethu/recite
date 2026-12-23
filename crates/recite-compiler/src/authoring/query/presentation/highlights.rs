use std::collections::BTreeSet;

use recite_core::{
    SourceExtent, SourceSpan,
    ast::{
        Argument, Block, CallArgument, ConditionCall, ConditionExpression, MatchPattern,
        SourceFile, SourceMetadata, SourceMetadataScalar, SourceMetadataValue, Statement,
    },
    schema::{
        ArgumentPlaces, ConditionReturnType, ParameterDefinition, ProjectSchema,
        SchemaTypeDefinition, SchemaTypeRef,
    },
};

use super::{Highlight, HighlightKind};

pub(super) fn find(file: &SourceFile, schema: Option<&ProjectSchema>) -> Vec<Highlight> {
    let mut highlights = Highlights {
        schema,
        found: Vec::new(),
    };
    for block in &file.blocks {
        highlights.block(block);
    }
    highlights.found.sort_by_key(|highlight| highlight.start);
    highlights.found
}

struct Highlights<'a> {
    schema: Option<&'a ProjectSchema>,
    found: Vec<Highlight>,
}

impl<'a> Highlights<'a> {
    fn block(&mut self, block: &Block) {
        if let (Some(speaker), Some(extent)) =
            (&block.default_speaker, &block.default_speaker_extent)
        {
            self.speaker(speaker.as_str(), extent);
        }
        self.metadata(&block.metadata);
        self.statements(&block.statements);
    }

    fn statements(&mut self, statements: &[Statement]) {
        for statement in statements {
            self.statement(statement);
        }
    }

    fn statement(&mut self, statement: &Statement) {
        match statement {
            Statement::Line(line) => {
                if let (Some(speaker), Some(extent)) = (&line.speaker, &line.speaker_extent) {
                    self.speaker(speaker.as_str(), extent);
                }
                self.metadata(&line.metadata);
                self.stable_id(line.source_id_span.as_ref());
                self.statements(&line.statements);
            }
            Statement::Choice(choice) => {
                self.stable_id(choice.source_id_span.as_ref());
                self.metadata(&choice.metadata);
                if let Some(requirement) = &choice.availability_requirement {
                    self.condition(&requirement.condition);
                }
                self.statements(&choice.statements);
            }
            Statement::If(branch) => {
                self.condition(&branch.condition);
                self.statements(&branch.then_statements);
                self.statements(&branch.else_statements);
            }
            Statement::Match(branch) => {
                self.condition_call(&branch.scrutinee);
                let variants = self.schema.and_then(|schema| {
                    match &schema.conditions.get(&branch.scrutinee.function)?.returns {
                        ConditionReturnType::Enum(name) => enum_values(schema, name),
                        ConditionReturnType::Bool => None,
                    }
                });
                for arm in &branch.arms {
                    if let (MatchPattern::Variant(variant), Some(span), Some(values)) =
                        (&arm.pattern, &arm.pattern_span, variants)
                        && values.contains(variant)
                    {
                        self.push(HighlightKind::EnumVariant, span);
                    }
                    self.statements(&arm.statements);
                }
            }
            Statement::Effect(effect) => {
                let params = self.schema.and_then(|schema| {
                    Some(schema.effects.get(&effect.function)?.params.as_slice())
                });
                if let (Some(_), Some(span)) = (params, &effect.function_span) {
                    self.push(HighlightKind::Effect, span);
                }
                self.arguments(&effect.args, params);
            }
            Statement::Divert(_) | Statement::Comment(_) => {}
        }
    }

    fn condition(&mut self, expression: &ConditionExpression) {
        match expression {
            ConditionExpression::Call(call) => {
                self.condition_call(call);
            }
            ConditionExpression::And(group) | ConditionExpression::Or(group) => {
                for expression in &group.expressions {
                    self.condition(expression);
                }
            }
            ConditionExpression::Not(unary) | ConditionExpression::Grouped(unary) => {
                self.condition(&unary.expression);
            }
        }
    }

    fn condition_call(&mut self, call: &ConditionCall) {
        let params = self
            .schema
            .and_then(|schema| Some(schema.conditions.get(&call.function)?.params.as_slice()));
        if let (Some(_), Some(span)) = (params, &call.function_span) {
            self.push(HighlightKind::Condition, span);
        }
        self.arguments(&call.args, params);
    }

    /// Identifier arguments that name a speaker or enum value their parameter expects.
    fn arguments(&mut self, args: &[CallArgument], params: Option<&'a [ParameterDefinition]>) {
        let (Some(schema), Some(params)) = (self.schema, params) else {
            return;
        };
        let places = ArgumentPlaces::new(params, args);
        for (argument, place) in args.iter().zip(places.parameters()) {
            if let (Argument::Identifier(name), Some(span), Ok(parameter)) =
                (&argument.value, &argument.value_span, place)
                && let Some(kind) = named_kind(schema, &params[*parameter].type_ref, name)
            {
                self.push(kind, span);
            }
        }
    }

    /// Symbol values of declared metadata keys that name a speaker or enum value of the key's type.
    fn metadata(&mut self, metadata: &SourceMetadata) {
        let Some(schema) = self.schema else {
            return;
        };
        for entry in metadata.iter() {
            let Some(definition) = schema.metadata.get(&entry.key) else {
                continue;
            };
            match &entry.value {
                SourceMetadataValue::Scalar(SourceMetadataScalar::Symbol(name)) => {
                    if let (Some(kind), Some(span)) = (
                        named_kind(schema, &definition.type_ref, name),
                        &entry.value_span,
                    ) {
                        self.push(kind, span);
                    }
                }
                // Validation checks each value in a list against the key's type.
                SourceMetadataValue::Array(items) => {
                    for (item, span) in items.iter().zip(entry.value_element_spans()) {
                        if let SourceMetadataScalar::Symbol(name) = item
                            && let Some(kind) = named_kind(schema, &definition.type_ref, name)
                        {
                            self.push(kind, span);
                        }
                    }
                }
                SourceMetadataValue::Scalar(_) => {}
            }
        }
    }

    fn speaker(&mut self, speaker: &str, extent: &SourceExtent) {
        if self
            .schema
            .is_some_and(|schema| schema.speakers.contains_key(speaker))
        {
            self.push_extent(HighlightKind::Speaker, extent);
        }
    }

    fn stable_id(&mut self, span: Option<&SourceSpan>) {
        if let Some(span) = span {
            self.push(HighlightKind::StableId, span);
        }
    }

    fn push(&mut self, kind: HighlightKind, span: &SourceSpan) {
        self.push_extent(kind, &SourceExtent::of(span));
    }

    /// Records a highlight that stays on one line; editors can't show one that wraps.
    fn push_extent(&mut self, kind: HighlightKind, extent: &SourceExtent) {
        if let Some(end) = extent.end
            && end.line() == extent.start.line()
        {
            self.found.push(Highlight {
                kind,
                start: extent.start,
                end,
            });
        }
    }
}

/// What `name` is when written where the schema expects `type_ref`, if it is a declared speaker or
/// enum value.
fn named_kind(
    schema: &ProjectSchema,
    type_ref: &SchemaTypeRef,
    name: &str,
) -> Option<HighlightKind> {
    match type_ref {
        SchemaTypeRef::Speaker if schema.speakers.contains_key(name) => {
            Some(HighlightKind::Speaker)
        }
        SchemaTypeRef::Enum(type_name)
            if enum_values(schema, type_name).is_some_and(|values| values.contains(name)) =>
        {
            Some(HighlightKind::EnumVariant)
        }
        _ => None,
    }
}

fn enum_values<'a>(schema: &'a ProjectSchema, name: &str) -> Option<&'a BTreeSet<String>> {
    match schema.types.get(name)? {
        SchemaTypeDefinition::Enum(definition) => Some(&definition.values),
    }
}
