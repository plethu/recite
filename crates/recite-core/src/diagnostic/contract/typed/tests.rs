use super::super::arguments::TypeKind;
use super::super::parser::PARSE001;
use super::super::schema::manifest::TYPE_KIND;
use super::DiagnosticContractArguments;
use crate::diagnostic_argument::DiagnosticArgumentValue;
use crate::diagnostic_presentation_record::DiagnosticPresentation;
use crate::{DiagnosticSeverity, SourcePosition, SourceSpan, explain_diagnostic_code};

fn type_kind() -> TypeKind {
    TypeKind {
        r#type: "Mood".to_owned(),
        kind: "enum".to_owned(),
    }
}

#[test]
fn raw_identifier_fields_declare_unprefixed_argument_names() {
    let names: Vec<_> = TypeKind::SPECS.iter().map(|spec| spec.name()).collect();

    assert_eq!(names, ["type", "kind"]);
}

#[test]
fn typed_presentation_satisfies_the_untyped_contract() {
    let checked = DiagnosticPresentation::from_contract(
        TYPE_KIND.untyped(),
        [
            ("type", DiagnosticArgumentValue::String("Mood".to_owned())),
            ("kind", DiagnosticArgumentValue::String("enum".to_owned())),
        ],
    )
    .expect("typed arguments match the declared signature");

    assert_eq!(TYPE_KIND.presentation(type_kind()), checked);
}

#[test]
fn diagnostic_carries_the_contract_code_and_presentation() {
    let position = SourcePosition::new(1, 1).expect("one-based position");
    let span = SourceSpan::point("schema.toml", position);
    let diagnostic = TYPE_KIND.error("unsupported type", span, type_kind());

    assert_eq!(&diagnostic.code, TYPE_KIND.code());
    assert_eq!(diagnostic.severity, DiagnosticSeverity::Error);
    assert_eq!(
        diagnostic.presentation,
        Some(TYPE_KIND.presentation(type_kind()))
    );
}

#[test]
fn explained_families_attach_the_registered_explanation() {
    let position = SourcePosition::new(1, 1).expect("one-based position");
    let span = SourceSpan::point("dialogue.recite", position);
    let explained = PARSE001.error("expected a statement", span.clone(), ());
    let unexplained = TYPE_KIND.error("unsupported type", span, type_kind());

    let explanation = explain_diagnostic_code(PARSE001.code()).expect("PARSE001 is explained");
    assert_eq!(
        explained.explanation_presentation,
        Some(explanation.presentation())
    );
    assert_eq!(unexplained.explanation_presentation, None);
}
