//! The names an export uses, and what the game has to supply for them.
use std::collections::{BTreeMap, BTreeSet};

use recite_core::ast::{
    Argument, ConditionCall, ConditionExpression, InterpolationBinding, InterpolationType,
    SourceFile,
};
use recite_core::markup::DeclaredTags;
use recite_core::schema::{ParameterDefinition, ProjectSchema};
use recite_core::{ScalarValue, SourceSpan};

use super::names::{names, recognisable};
use super::text;
use crate::export::names::Names;
use crate::export::walk::{condition_parameters, ordered};
use crate::export::{ExportIssue, ExportRequest, Finding, expression};

const ROUNDED: &str = "Ink rounds this number to about seven digits.";

/// The project's names, as Ink has them.
pub(super) struct Vocabulary<'a> {
    schema: Option<&'a ProjectSchema>,
    declared_tags: DeclaredTags,
    /// Every name, since Ink's knots, functions and variables can't share one. A block's key is
    /// its ID, and the rest start with what they are.
    pub(super) knots: Names,
    functions: BTreeMap<String, Function>,
    variables: BTreeMap<String, InterpolationType>,
    shown_tags: BTreeSet<String>,
    /// What Ink can't hold as it was, in source order.
    pub(super) findings: Vec<Finding>,
}

struct Function {
    parameters: Vec<String>,
    returns: Returns,
}

#[derive(Clone, Copy)]
pub(super) enum Returns {
    Nothing,
    Bool,
    String,
}

impl Returns {
    /// What the project calls a function like this.
    const fn kind(self) -> &'static str {
        match self {
            Self::Nothing => "effect",
            Self::Bool | Self::String => "condition",
        }
    }
}

pub(super) struct Call<'a> {
    pub(super) function: &'a str,
    pub(super) args: &'a [&'a Argument],
    pub(super) params: Option<&'a [ParameterDefinition]>,
    pub(super) returns: Returns,
    pub(super) span: &'a SourceSpan,
}

impl<'a> Vocabulary<'a> {
    pub(super) fn new(request: &ExportRequest<'a>, sources: &[SourceFile]) -> Self {
        Self {
            schema: request.schema,
            declared_tags: request.schema.map(DeclaredTags::from).unwrap_or_default(),
            knots: names().with_blocks(request, sources, |block| recognisable(block, "knot")),
            functions: BTreeMap::new(),
            variables: BTreeMap::new(),
            shown_tags: BTreeSet::new(),
            findings: Vec::new(),
        }
    }

    pub(super) fn call(&mut self, call: &Call<'_>) -> String {
        let kind = call.returns.kind();
        // An Ink function always takes the same number of arguments.
        let key = format!("{kind} {}/{}", call.function, call.args.len());
        let name = self.name(&key, kind, call.function, call.span);
        self.functions
            .entry(name.clone())
            .or_insert_with(|| Function {
                parameters: parameters(call),
                returns: call.returns,
            });
        let args = call
            .args
            .iter()
            .map(|argument| self.argument(argument, call.span))
            .collect::<Vec<_>>();
        format!("{name}({})", args.join(", "))
    }

    pub(super) fn condition(&mut self, condition: &ConditionExpression) -> String {
        expression::condition(condition, &mut |call: &ConditionCall| {
            let params = condition_parameters(self.schema, &call.function);
            self.call(&Call {
                function: &call.function,
                args: &ordered(&call.args, params),
                params,
                returns: Returns::Bool,
                span: &call.span,
            })
        })
    }

    pub(super) fn variable(
        &mut self,
        name: &str,
        value_type: InterpolationType,
        span: &SourceSpan,
    ) -> String {
        let name = name.trim_prefix('$');
        let variable = self.name(&format!("variable {name}"), "variable", name, span);
        self.variables
            .entry(variable.clone())
            .and_modify(|known| {
                // A placeholder without a schema is read as a string.
                if *known == InterpolationType::String {
                    *known = value_type;
                }
            })
            .or_insert(value_type);
        variable
    }

    fn name(&mut self, key: &str, kind: &str, name: &str, span: &SourceSpan) -> String {
        let given = self.knots.prefer(key, recognisable(name, kind));
        if self.knots.is_new_change(key, name) {
            self.changed(span, kind, name, &given);
        }
        given
    }

    pub(super) fn changed(&mut self, span: &SourceSpan, kind: &str, from: &str, to: &str) {
        self.report(
            ExportIssue::Changed,
            span,
            format!("Ink can't use the name `{from}` for this {kind}, so it's `{to}`."),
        );
    }

    fn argument(&mut self, argument: &Argument, span: &SourceSpan) -> String {
        match argument {
            Argument::Identifier(text) | Argument::Value(ScalarValue::String(text)) => {
                if text.contains(['\n', '\r']) {
                    self.report(
                        ExportIssue::Changed,
                        span,
                        "Ink shows this line break as a space.",
                    );
                }
                text::string(text)
            }
            Argument::Value(ScalarValue::Integer(number)) => match i32::try_from(*number) {
                Ok(number) if number != i32::MIN => number.to_string(),
                _ => {
                    self.report(ExportIssue::Changed, span, ROUNDED);
                    text::float(&number.to_string())
                }
            },
            Argument::Value(ScalarValue::Float(number)) => {
                let digits = number.to_string();
                let kept = digits.parse::<f32>().map(|number| number.to_string());
                if kept.as_ref() != Ok(&digits) {
                    self.report(ExportIssue::Changed, span, ROUNDED);
                }
                text::float(&digits)
            }
            Argument::Value(ScalarValue::Boolean(value)) => value.to_string(),
        }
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

    /// The variables and functions the game supplies.
    pub(super) fn declarations(&self) -> String {
        let mut declarations = String::new();
        if !self.variables.is_empty() {
            declarations.push('\n');
        }
        for (name, value_type) in &self.variables {
            let value = match value_type {
                InterpolationType::String => "\"\"",
                InterpolationType::Integer => "0",
                InterpolationType::Float => "0.0",
                InterpolationType::Boolean => "false",
            };
            declarations.extend(["VAR ", name, " = ", value, "\n"]);
        }
        if !self.functions.is_empty() {
            declarations.push('\n');
        }
        for (name, parameters) in self.signatures() {
            declarations.extend(["EXTERNAL ", name, "(", &parameters, ")\n"]);
        }
        declarations
    }

    /// Functions for Ink's own player, which can't call the game's.
    pub(super) fn fallbacks(&self) -> String {
        if self.functions.is_empty() {
            return String::new();
        }
        let mut fallbacks =
            String::from("\n// Fallbacks for your game's functions, so the story plays in Inky.\n");
        for ((name, parameters), function) in self.signatures().zip(self.functions.values()) {
            let returns = match function.returns {
                Returns::Nothing => "~ return",
                Returns::Bool => "~ return false",
                Returns::String => "~ return \"\"",
            };
            fallbacks.extend([
                "=== function ",
                name,
                "(",
                &parameters,
                ") ===\n",
                returns,
                "\n",
            ]);
        }
        fallbacks
    }

    /// Each function with its parameters, which can't have the name of anything else.
    fn signatures(&self) -> impl Iterator<Item = (&str, String)> {
        self.functions.iter().map(|(name, function)| {
            let mut names = self.knots.clone();
            let parameters = function
                .parameters
                .iter()
                .map(|parameter| names.take(recognisable(parameter, "value")))
                .collect::<Vec<_>>();
            (name.as_str(), parameters.join(", "))
        })
    }
}

/// The schema's names for a call's arguments, or numbered ones without a schema.
fn parameters(call: &Call<'_>) -> Vec<String> {
    (0..call.args.len())
        .map(|index| {
            call.params
                .and_then(|params| params.get(index))
                .map_or_else(
                    || format!("value{}", index + 1),
                    |parameter| parameter.name.clone(),
                )
        })
        .collect()
}

/// The names one line or choice uses.
pub(super) struct Wording<'a, 'b> {
    pub(super) vocabulary: &'a mut Vocabulary<'b>,
    pub(super) bindings: &'a [InterpolationBinding],
    pub(super) span: &'a SourceSpan,
}

impl text::Project for Wording<'_, '_> {
    fn declares_tag(&self, name: &str) -> bool {
        self.vocabulary.declared_tags.contains(name)
    }

    fn is_new_tag(&mut self, name: &str) -> bool {
        self.vocabulary.shown_tags.insert(name.to_owned())
    }

    fn placeholder(&mut self, name: &str) -> String {
        match self.bindings.iter().find(|binding| binding.name == name) {
            Some(binding) => {
                self.vocabulary
                    .variable(&binding.value, binding.value_type, self.span)
            }
            None => self
                .vocabulary
                .variable(name, InterpolationType::String, self.span),
        }
    }
}
