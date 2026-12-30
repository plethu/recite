//! Shared local configuration and capability contracts for Recite tooling.
//!
//! This crate deliberately keeps the four configuration authorities separate:
//! invocation owns command-line overrides, project configuration owns dialogue
//! semantics, user configuration owns presentation preferences, and generated
//! data owns derived reports. User preference writes are explicit, atomic,
//! and preserve unrelated settings; loading never writes configuration.

mod capabilities;
#[cfg(feature = "host")]
mod path;
#[cfg(feature = "host")]
mod producer;
mod project;
#[cfg(feature = "host")]
pub mod publication;
#[cfg(feature = "host")]
pub use producer::{
    DeclarationSource, GeneratedSchema, PRODUCER_DEADLINE, PRODUCER_REGISTRATION_FILE,
    ProducerCommand, ProducerRegistration, ProducerRegistrationError, ProducerRunError,
    configured_process, generate_schema, producer_command,
};
#[cfg(feature = "host")]
mod user;

pub use capabilities::{
    CAPABILITY_REPORT_VERSION, Capability, CapabilityId, CapabilityName, CapabilityNameError,
    CapabilityReport, CapabilityReportError, CapabilityStatus,
};
#[cfg(feature = "host")]
pub use path::{
    CONFIG_ENVIRONMENT_VARIABLE, ConfigPathSource, PathResolutionError, Platform, PlatformRoots,
    ResolvedConfigPath, production_config_path, resolve_config_path,
};
pub use project::{
    Coverage, DeclaredSchema, DiscoveredDocument, DiscoveredFile, DiscoveredRoot,
    DiscoveryDiagnostic, DocumentKey, DocumentKeyError, GlobPattern, Incomplete,
    LoadedProjectSchema, MAX_PROJECT_NAME_BYTES, PROJECT_MANIFEST_FILE,
    PROJECT_MANIFEST_FORMAT_VERSION, ProjectCheck, ProjectDiscoveryError, ProjectDiscoveryReport,
    ProjectFiles, ProjectManifest, ProjectSchemaError, StarterProjectError,
    allows_unscoped_source_path, create_starter_project, discover_project,
    discover_unscoped_sources, find_project_root, is_excluded_source_name, project_format,
    starter_files, starter_slug,
};
#[cfg(feature = "host")]
pub use project::{ProjectSettings, ProjectSettingsError};
#[cfg(feature = "host")]
pub use user::{
    CONFIG_VERSION, ConfigAuthority, ConfigDiagnostic, ConfigError, ConfigFormat, ConfigProvenance,
    ConfigWriteError, FieldProvenance, InvocationOverrides, KeyHints, Keymap, LoadedUserConfig,
    PlayConfig, ResolvedField, ResolvedUiConfig, ResolvedUserConfig, ShortcutError,
    StateUpdateError, TextFileStore, TuiColorMode, TuiContrast, UiConfig, UiLocale, UiLocaleError,
    UserConfig, UserConfigEdit, UserConfigField, UserConfigStore, UserStateFile, WriterCommand,
    WriterConfig, WriterPaneSide, WriterPresentation, WriterPresentationError,
    WriterPresentationField, WriterShortcut, WriterShortcuts, WriterTheme, WriterView,
    load_user_config, load_user_config_from, load_user_config_path, resolve_user_config,
};

/// The existing core producer identity used by generated schema and capability
/// reports. Re-exporting it keeps this crate from inventing a second identity
/// type at the shared boundary.
pub use recite_core::{
    schema::ProducerIdentity, schema::ProducerIdentityError, schema::ProducerIdentityPart,
};
