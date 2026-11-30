use super::super::model::ConfigAuthority;

/// The source selected for a resolved field, including in-memory defaults.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum FieldProvenance {
    /// No authority supplied a value; the field default was selected.
    Default,
    /// An explicit authority supplied a value.
    Authority(ConfigAuthority),
}

/// A selected field value and its deterministic provenance.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ResolvedField<T> {
    value: T,
    provenance: FieldProvenance,
}

impl<T> ResolvedField<T> {
    /// Selects the user's explicit value, or the field default.
    pub(super) fn user_owned(default: T, user: Option<T>) -> Self {
        match user {
            Some(value) => Self::from_authority(ConfigAuthority::User, value),
            None => Self {
                value: default,
                provenance: FieldProvenance::Default,
            },
        }
    }

    /// Selects an invocation override, then the user's explicit value, then
    /// the default. Only fields whose override is settled call this.
    pub(super) fn invocation_overridable(
        default: T,
        user: Option<T>,
        invocation: Option<T>,
    ) -> Self {
        match invocation {
            Some(value) => Self::from_authority(ConfigAuthority::Invocation, value),
            None => Self::user_owned(default, user),
        }
    }

    const fn from_authority(authority: ConfigAuthority, value: T) -> Self {
        Self {
            value,
            provenance: FieldProvenance::Authority(authority),
        }
    }

    /// Returns the selected value.
    #[must_use]
    pub const fn value(&self) -> &T {
        &self.value
    }

    /// Returns the selected value's provenance.
    #[must_use]
    pub const fn provenance(&self) -> FieldProvenance {
        self.provenance
    }
}
