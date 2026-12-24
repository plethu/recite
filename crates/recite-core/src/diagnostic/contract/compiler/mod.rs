pub mod asset;
pub mod call_arguments;
pub mod conditions;
pub mod effects;
pub mod ids;
pub mod lookalikes;
pub mod markup;
pub mod match_arms;
pub mod metadata;
pub mod names;
pub mod project;

use super::{DiagnosticAuxiliaryPresentationContract, DiagnosticPresentationContract};

pub(super) fn contracts() -> impl Iterator<Item = &'static DiagnosticPresentationContract> {
    asset::contracts()
        .chain(call_arguments::contracts())
        .chain(conditions::contracts())
        .chain(effects::contracts())
        .chain(ids::contracts())
        .chain(lookalikes::contracts())
        .chain(markup::contracts())
        .chain(match_arms::contracts())
        .chain(metadata::contracts())
        .chain(names::contracts())
        .chain(project::contracts())
}

pub(super) fn auxiliary_contracts()
-> impl Iterator<Item = &'static DiagnosticAuxiliaryPresentationContract> {
    asset::auxiliary_contracts()
        .chain(call_arguments::auxiliary_contracts())
        .chain(conditions::auxiliary_contracts())
        .chain(effects::auxiliary_contracts())
        .chain(ids::auxiliary_contracts())
        .chain(lookalikes::auxiliary_contracts())
        .chain(markup::auxiliary_contracts())
        .chain(match_arms::auxiliary_contracts())
        .chain(metadata::auxiliary_contracts())
        .chain(names::auxiliary_contracts())
        .chain(project::auxiliary_contracts())
}
