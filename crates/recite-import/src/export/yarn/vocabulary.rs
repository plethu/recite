//! The names an export uses, and what the game has to define for them.
use recite_core::SourceSpan;
use recite_core::ast::{
    Argument, ConditionCall, ConditionExpression, InterpolationBinding, InterpolationType,
    SourceFile,
};
use recite_core::markup::DeclaredTags;
use recite_core::schema::{ParameterDefinition, ProjectSchema};

use super::definitions::{Call, Definitions, YarnType};
use super::names::{self, names, tag_names};
use super::{expression, text};
use crate::export::expression::condition as write_condition;
use crate::export::names::Names;
use crate::export::supplied::{CallKind, Supplied};
use crate::export::walk::{condition_parameters, ordered};
use crate::export::{ExportIssue, ExportRequest, Finding};

/// The project's names, as Yarn has them.
pub(super) struct Vocabulary<'a> {
    schema: Option<&'a ProjectSchema>,
    declared_tags: DeclaredTags,
    pub(super) nodes: Names,
    functions: Names,
    pub(super) commands: Names,
    variables: Names,
    tags: Names,
    pub(super) definitions: Definitions,
    pub(super) supplied: Supplied,
    /// What Yarn can't hold as it was, in source order.
    pub(super) findings: Vec<Finding>,
}

impl<'a> Vocabulary<'a> {
    pub(super) fn new(request: &ExportRequest<'a>, sources: &[SourceFile]) -> Self {
        Self {
            schema: request.schema,
            declared_tags: request.schema.map(DeclaredTags::from).unwrap_or_default(),
            nodes: names(&[]).with_blocks(request, sources, |block| block),
            functions: names(names::FUNCTIONS),
            commands: names(names::COMMANDS),
            variables: names(&[]),
            tags: tag_names(),
            definitions: Definitions::default(),
            supplied: Supplied::default(),
            findings: Vec::new(),
        }
    }

    pub(super) fn call(
        &mut self,
        function: &str,
        args: &[&Argument],
        params: Option<&[ParameterDefinition]>,
        returns: YarnType,
        span: &SourceSpan,
    ) -> String {
        if let Some(name) = self.functions.new_change(function) {
            self.changed(span, "condition", function, &name);
        }
        let name = self.functions.of(function);
        self.supplied.call(CallKind::Condition, function, &name);
        self.definitions
            .function(&name, &Call { args, params }, returns);
        for detail in args.iter().flat_map(|arg| expression::value_losses(arg)) {
            self.report(ExportIssue::Changed, span, detail);
        }
        let args = args
            .iter()
            .map(|argument| expression::value(argument))
            .collect::<Vec<_>>();
        format!("{name}({})", args.join(", "))
    }

    pub(super) fn condition(&mut self, condition: &ConditionExpression) -> String {
        write_condition(condition, &mut |call: &ConditionCall| {
            let params = condition_parameters(self.schema, &call.function);
            self.call(
                &call.function,
                &ordered(&call.args, params),
                params,
                YarnType::Bool,
                &call.span,
            )
        })
    }

    pub(super) fn report(
        &mut self,
        issue: ExportIssue,
        span: &SourceSpan,
        detail: impl Into<String>,
    ) {
        self.findings.push(Finding {
            issue,
            span: span.clone(),
            detail: detail.into(),
        });
    }

    pub(super) fn changed(&mut self, span: &SourceSpan, what: &str, from: &str, to: &str) {
        self.report(
            ExportIssue::Changed,
            span,
            format!("The {what} `{from}` is now `{to}`. Yarn Spinner can't use `{from}` here."),
        );
    }
}

/// The names one line or choice uses.
pub(super) struct Wording<'a, 'b> {
    pub(super) vocabulary: &'a mut Vocabulary<'b>,
    pub(super) bindings: &'a [InterpolationBinding],
    pub(super) span: &'a SourceSpan,
}

impl Wording<'_, '_> {
    fn variable(&mut self, value: &str, value_type: InterpolationType) -> String {
        let value = value.trim_prefix('$');
        if let Some(name) = self.vocabulary.variables.new_change(value) {
            self.vocabulary.changed(self.span, "variable", value, &name);
        }
        let name = self.vocabulary.variables.of(value);
        let is_new = self.vocabulary.supplied.value(value, &name, value_type);
        if is_new && value_type == InterpolationType::Boolean {
            self.vocabulary.report(
                ExportIssue::Changed,
                self.span,
                format!("Yarn Spinner shows `{value}` as `True` or `False`."),
            );
        }
        format!("${name}")
    }

    pub(super) fn binding(&mut self, name: &str) -> String {
        match self.bindings.iter().find(|binding| binding.name == name) {
            Some(binding) => self.variable(&binding.value, binding.value_type),
            None => self.variable(name, InterpolationType::String),
        }
    }
}

impl text::Project for Wording<'_, '_> {
    fn declares_tag(&self, name: &str) -> bool {
        self.vocabulary.declared_tags.contains(name)
    }

    fn tag(&mut self, name: &str) -> String {
        if let Some(tag) = self.vocabulary.tags.new_change(name) {
            self.vocabulary.changed(self.span, "tag", name, &tag);
        }
        self.vocabulary.tags.of(name)
    }

    fn placeholder(&mut self, name: &str) -> String {
        self.binding(name)
    }
}
