use recite_core::{
    DiagnosticArgumentType, DiagnosticAuxiliaryPresentationContract, DiagnosticExplanation,
    DiagnosticPresentation, DiagnosticPresentationContract, DiagnosticPresentationId,
    known_diagnostic_explanations, migrated_diagnostic_auxiliary_presentation_contracts,
    migrated_diagnostic_presentation_contracts,
};

use super::{Client, ResourceId, ResourceSpec};
use crate::UiArgType;

/// Build active localised diagnostic resources and explanation inventory from
/// the core's stable diagnostic families.
pub(super) fn resource_specs() -> Vec<ResourceSpec> {
    migrated_diagnostic_presentation_contracts()
        .flat_map(resource_spec_for_contract)
        .chain(
            migrated_diagnostic_auxiliary_presentation_contracts()
                .flat_map(resource_spec_for_auxiliary_contract),
        )
        .chain(known_diagnostic_explanations().flat_map(resource_specs_for_explanation))
        .collect()
}

fn resource_spec_for_contract(
    contract: &'static DiagnosticPresentationContract,
) -> Vec<ResourceSpec> {
    let mut resource = ResourceSpec::new(ResourceId::from(contract.presentation_id()));
    for argument in contract.arguments() {
        resource = resource.argument(argument.name(), argument_type(argument.argument_type()));
    }
    vec![
        resource
            .client(Client::Cli)
            .client(Client::Tui)
            .client(Client::Lsp)
            .client(Client::VsCode)
            .client(Client::VsCodium)
            .client(Client::Neovim),
    ]
}

fn resource_spec_for_auxiliary_contract(
    contract: &'static DiagnosticAuxiliaryPresentationContract,
) -> Vec<ResourceSpec> {
    let mut resource = ResourceSpec::new(ResourceId::from(contract.presentation_id()));
    for argument in contract.arguments() {
        resource = resource.argument(argument.name(), argument_type(argument.argument_type()));
    }
    vec![
        resource
            .client(Client::Cli)
            .client(Client::Tui)
            .client(Client::Lsp)
            .client(Client::VsCode)
            .client(Client::VsCodium)
            .client(Client::Neovim),
    ]
}

fn argument_type(argument_type: DiagnosticArgumentType) -> UiArgType {
    match argument_type {
        DiagnosticArgumentType::String => UiArgType::String,
        DiagnosticArgumentType::Integer => UiArgType::Integer,
        DiagnosticArgumentType::Float => UiArgType::Float,
        DiagnosticArgumentType::Boolean => UiArgType::Boolean,
    }
}

fn resource_specs_for_explanation(
    explanation: &'static DiagnosticExplanation,
) -> Vec<ResourceSpec> {
    let presentation = explanation.presentation();
    std::iter::once(presentation.meaning)
        .chain(presentation.common_causes)
        .chain(presentation.remediation)
        .map(|presentation| resource_spec(&presentation))
        .collect()
}

/// The one explicit compatibility resource for producers that still only
/// provide the legacy English `message` field. It is not diagnostic inventory
/// coverage and must not be used as a translated primary presentation.
pub(super) fn legacy_resource_spec() -> ResourceSpec {
    const LEGACY_ID: DiagnosticPresentationId =
        DiagnosticPresentationId::new_static(crate::LEGACY_DIAGNOSTIC_RESOURCE);
    ResourceSpec::new(ResourceId::from(&LEGACY_ID))
        .argument("message", UiArgType::String)
        .client(Client::Cli)
        .client(Client::Tui)
        .client(Client::Lsp)
        .client(Client::VsCode)
        .client(Client::VsCodium)
        .client(Client::Neovim)
}

fn resource_spec(presentation: &DiagnosticPresentation) -> ResourceSpec {
    ResourceSpec::new(ResourceId::from(presentation.id()))
        .client(Client::Cli)
        .client(Client::Tui)
        .client(Client::Lsp)
        .client(Client::VsCode)
        .client(Client::VsCodium)
        .client(Client::Neovim)
}
