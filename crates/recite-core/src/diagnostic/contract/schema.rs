use super::DiagnosticPresentationContract;

pub mod availability;
pub mod manifest;
pub mod projection;
pub mod source;

pub(super) fn contracts() -> impl Iterator<Item = &'static DiagnosticPresentationContract> {
    source::contracts()
        .chain(manifest::contracts())
        .chain(availability::contracts())
        .chain(projection::contracts())
}
