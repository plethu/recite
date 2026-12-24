use crate::diagnostic_contracts::arguments;
use crate::diagnostic_contracts::schema::manifest as manifest_contracts;
use std::collections::{BTreeMap, BTreeSet};

use super::super::raw::{
    Named, RawInputDefinition, RawRegistryDefinition, RawSpeakerDefinition, RawTypeDefinition,
};
use super::super::spans::ManifestSpans;
use super::super::validate::{
    duplicate_definition, validate_manifest_name, validate_non_empty_string,
};
use super::LoweringContext;
use super::producer::{
    ProvenanceLocation, lower_origin, lower_origin_value_map, lower_producer_fingerprints,
    validate_origin_keys,
};
use crate::Diagnostic;
use crate::SourceSpan;
use crate::ast::InterpolationType;
use crate::lexical::{
    PlaceholderSuggestion, is_placeholder_name, name_refused_later, suggest_placeholder_name,
};
use crate::schema::{
    EnumTypeDefinition, InputDefinition, ProjectSchema, RegistryDefinition, SchemaTypeDefinition,
    SpeakerDefinition,
};

pub(super) fn lower_types(
    file: &str,
    source: &str,
    spans: &mut ManifestSpans,
    entries: Vec<Named<RawTypeDefinition>>,
    schema: &mut ProjectSchema,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut seen = BTreeSet::new();
    for entry in entries {
        let entry_path = vec!["types".to_owned(), entry.name.clone()];
        let name_span = spans.key_span_at(file, source, &entry_path, &entry.name);
        if !validate_manifest_name(diagnostics, "type name", &entry.name, name_span.clone()) {
            continue;
        }
        if !seen.insert(entry.name.clone()) {
            duplicate_definition(diagnostics, "type", &entry.name, name_span);
            continue;
        }

        let mut kind_path = entry_path.clone();
        kind_path.push("kind".to_owned());
        let kind_span = spans.value_span_at(file, source, &kind_path, &entry.value.kind);
        if entry.value.kind != "enum" {
            diagnostics.push(manifest_contracts::TYPE_KIND.error(
                format!(
                    "type '{}' uses unsupported kind '{}'",
                    entry.name, entry.value.kind
                ),
                kind_span,
                arguments::TypeKind {
                    r#type: entry.name.clone(),
                    kind: entry.value.kind.clone(),
                },
            ));
            continue;
        }

        let values = canonical_string_values_at(
            &mut LoweringContext::new(file, source, spans, diagnostics),
            &format!("enum '{}'", entry.name),
            &entry.value.values,
            &entry_path,
            ValueRule::Name,
        );
        let mut context = LoweringContext::new(file, source, spans, diagnostics);
        let code_name = context.code_name_at(&entry_path, entry.value.code_name);
        let value_code_names = lower_value_code_names(
            &mut context,
            &entry.name,
            &values,
            entry.value.value_code_names,
            &entry_path,
        );
        schema.types.insert(
            entry.name,
            SchemaTypeDefinition::Enum(EnumTypeDefinition {
                values,
                code_name,
                value_code_names,
            }),
        );
    }
}

fn lower_value_code_names(
    context: &mut LoweringContext<'_>,
    type_name: &str,
    values: &BTreeSet<String>,
    entries: Vec<Named<String>>,
    type_path: &[String],
) -> BTreeMap<String, String> {
    let mut code_names = BTreeMap::new();
    for Named {
        name: value,
        value: code_name,
    } in entries
    {
        let mut path = type_path.to_vec();
        path.extend(["value_code_names".to_owned(), value.clone()]);
        if !values.contains(&value) {
            let span = context.key_span_at(&path, &value);
            context
                .diagnostics
                .push(manifest_contracts::CODE_NAME_UNKNOWN_VALUE.error(
                    format!(
                        "`value_code_names` includes `{value}`, which isn't a value of type `{type_name}`"
                    ),
                    span,
                    arguments::TypeValue {
                        r#type: type_name.to_owned(),
                        value,
                    },
                ));
            continue;
        }
        let span = context.value_span_at(&path, &code_name);
        if validate_manifest_name(context.diagnostics, "code name", &code_name, span) {
            code_names.insert(value, code_name);
        }
    }
    code_names
}

pub(super) fn lower_registries(
    file: &str,
    source: &str,
    spans: &mut ManifestSpans,
    entries: Vec<Named<RawRegistryDefinition>>,
    schema: &mut ProjectSchema,
    diagnostics: &mut Vec<Diagnostic>,
    allow_duplicate_fingerprints: bool,
) {
    let mut seen = BTreeSet::new();
    for entry in entries {
        let entry_path = vec!["registries".to_owned(), entry.name.clone()];
        let name_span = spans.key_span_at(file, source, &entry_path, &entry.name);
        if !validate_manifest_name(diagnostics, "registry name", &entry.name, name_span.clone()) {
            continue;
        }
        if !seen.insert(entry.name.clone()) {
            duplicate_definition(diagnostics, "registry", &entry.name, name_span);
            continue;
        }

        let values = canonical_string_values_at(
            &mut LoweringContext::new(file, source, spans, diagnostics),
            &format!("registry '{}'", entry.name),
            &entry.value.values,
            &entry_path,
            ValueRule::AnyText,
        );
        let origin_path = {
            let mut path = entry_path.clone();
            path.push("origin".to_owned());
            path
        };
        let origin = lower_origin(
            &mut LoweringContext::new(file, source, spans, diagnostics),
            entry.value.origin,
            &ProvenanceLocation {
                owner: &format!("registry '{}'", entry.name),
                span: name_span.clone(),
                path: &origin_path,
            },
        );
        let value_origins = lower_origin_value_map(
            &mut LoweringContext::new(file, source, spans, diagnostics),
            entry.value.value_origins,
            ProvenanceLocation {
                owner: &format!("registry '{}' value", entry.name),
                span: name_span,
                path: &entry_path,
            },
        );
        validate_origin_keys(
            &mut LoweringContext::new(file, source, spans, diagnostics),
            &format!("registry '{}'", entry.name),
            &values,
            value_origins.keys().cloned(),
            &{
                let mut path = entry_path.clone();
                path.push("value_origins".to_owned());
                path
            },
        );
        let producer_fingerprints = lower_producer_fingerprints(
            &mut LoweringContext::new(file, source, spans, diagnostics),
            entry.value.producer_fingerprints,
            &entry_path,
            &format!("registry '{}'", entry.name),
            allow_duplicate_fingerprints,
        );
        schema.registries.insert(
            entry.name,
            RegistryDefinition {
                values,
                origin,
                value_origins,
                producer_fingerprints,
            },
        );
    }
}

pub(super) fn lower_speakers(
    file: &str,
    source: &str,
    spans: &mut ManifestSpans,
    entries: Vec<Named<RawSpeakerDefinition>>,
    schema: &mut ProjectSchema,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut seen = BTreeSet::new();
    for entry in entries {
        let entry_path = vec!["speakers".to_owned(), entry.name.clone()];
        let name_span = spans.key_span_at(file, source, &entry_path, &entry.name);
        if !validate_manifest_name(diagnostics, "speaker name", &entry.name, name_span.clone()) {
            continue;
        }
        if !seen.insert(entry.name.clone()) {
            duplicate_definition(diagnostics, "speaker", &entry.name, name_span);
            continue;
        }

        if let Some(display_name) = &entry.value.display_name {
            let mut display_path = entry_path.clone();
            display_path.push("display_name".to_owned());
            let display_name_span = spans.value_span_at(file, source, &display_path, display_name);
            validate_non_empty_string(
                diagnostics,
                "speaker display_name",
                display_name,
                display_name_span,
            );
        }
        let code_name = LoweringContext::new(file, source, spans, diagnostics)
            .code_name_at(&entry_path, entry.value.code_name);
        schema.speakers.insert(
            entry.name,
            SpeakerDefinition {
                display_name: entry.value.display_name,
                code_name,
            },
        );
    }
}

pub(super) fn lower_inputs(
    file: &str,
    source: &str,
    spans: &mut ManifestSpans,
    entries: Vec<Named<RawInputDefinition>>,
    schema: &mut ProjectSchema,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut seen = BTreeSet::new();
    for entry in entries {
        let entry_path = vec!["inputs".to_owned(), entry.name.clone()];
        let name_span = spans.key_span_at(file, source, &entry_path, &entry.name);
        // A placeholder names the input, so the input takes the placeholder's spelling.
        if !is_placeholder_name(&entry.name) {
            diagnostics.push(invalid_input_name(entry.name, name_span));
            continue;
        }
        if !seen.insert(entry.name.clone()) {
            duplicate_definition(diagnostics, "input", &entry.name, name_span);
            continue;
        }
        let Some(value_type) = InterpolationType::from_spelling(&entry.value.value_type) else {
            let mut type_path = entry_path;
            type_path.push("type".to_owned());
            let type_span = spans.value_span_at(file, source, &type_path, &entry.value.value_type);
            diagnostics.push(manifest_contracts::INVALID_INPUT_TYPE.error(
                format!(
                    "input `{}` has type `{}`; an input is a string, int, float or bool",
                    entry.name, entry.value.value_type
                ),
                type_span,
                arguments::InputTypeRef {
                    input: entry.name,
                    type_ref: entry.value.value_type,
                },
            ));
            continue;
        };
        schema
            .inputs
            .insert(entry.name, InputDefinition::new(value_type));
    }
}

/// What a list's values may be.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ValueRule {
    AnyText,
    /// A value that isn't a name still loads, with a warning.
    Name,
}

pub(super) fn canonical_string_values_at(
    context: &mut LoweringContext<'_>,
    owner: &str,
    values: &[String],
    parent_path: &[String],
    rule: ValueRule,
) -> BTreeSet<String> {
    let mut canonical = BTreeSet::new();
    for (index, value) in values.iter().enumerate() {
        let mut value_path = parent_path.to_vec();
        value_path.extend(["values".to_owned(), format!("[{index}]")]);
        let value_span = context.value_span_at(&value_path, value);
        if !validate_non_empty_string(
            context.diagnostics,
            "schema value",
            value,
            value_span.clone(),
        ) {
            continue;
        }
        if rule == ValueRule::Name {
            context
                .diagnostics
                .extend(name_refused_later(value, || value_span.clone()));
        }
        if !canonical.insert(value.clone()) {
            context.diagnostics.push(manifest_contracts::VALUE.error(
                format!("{owner} repeats value '{value}'"),
                value_span,
                arguments::OwnerValue {
                    owner: owner.to_owned(),
                    value: value.clone(),
                },
            ));
        }
    }
    canonical
}

fn invalid_input_name(name: String, span: SourceSpan) -> Diagnostic {
    let help =
        suggest_placeholder_name(&name).map(|suggestion| match suggestion {
            PlaceholderSuggestion::Respelled(suggestion) => manifest_contracts::NAME_SUGGESTION
                .presentation(arguments::Suggestion { suggestion }),
            PlaceholderSuggestion::LooksTheSame(suggestion) => manifest_contracts::NAME_NORMALIZED
                .presentation(arguments::Suggestion { suggestion }),
        });
    let diagnostic = manifest_contracts::INVALID_INPUT_NAME.error(
        format!(
            "input `{name}` must start with a letter, then have letters, digits or `_`, with no capitals"
        ),
        span,
        arguments::Name { name },
    );
    match help {
        Some(help) => diagnostic.with_help_presentation(help),
        None => diagnostic,
    }
}
