//! Deterministic field ownership and precedence for user-facing settings.

mod config;
mod field;
mod invocation;

pub use config::{ResolvedUiConfig, ResolvedUserConfig, resolve_user_config};
pub use field::{FieldProvenance, ResolvedField};
pub use invocation::InvocationOverrides;
