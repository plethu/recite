use std::fmt;

use serde::{Deserialize, Serialize};

/// One of a locale's plural forms: the `N` of `msgstr[N]`.
#[derive(Clone, Copy, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct PluralArm(usize);

impl PluralArm {
    /// `msgstr[0]`, which every locale has.
    pub const FIRST: Self = Self(0);

    #[must_use]
    pub const fn new(index: usize) -> Self {
        Self(index)
    }

    /// Its place among the locale's forms, from zero.
    #[must_use]
    pub const fn index(self) -> usize {
        self.0
    }
}

impl fmt::Display for PluralArm {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, formatter)
    }
}

/// The bare number, since PO diagnostics show the field they refuse with `Debug`.
impl fmt::Debug for PluralArm {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, formatter)
    }
}
