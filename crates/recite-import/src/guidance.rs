//! Typed guidance for script passages left for manual conversion.
use std::borrow::Cow;

/// A script finding associated with a passage left to migrate.
/// Available on freshly imported items. The report's serialized form retains the diagnostic
/// and construct fields.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MigrationFinding {
    pub kind: MigrationFindingKind,
    pub(crate) remedy: Option<MigrationRemedy>,
    pub(crate) choice_remedy: Option<MigrationRemedy>,
}

impl MigrationFinding {
    /// The suggested rewrites applicable to this finding.
    pub fn remedies(self) -> impl Iterator<Item = MigrationRemedy> {
        [self.remedy, self.choice_remedy].into_iter().flatten()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum MigrationFindingKind {
    Unread,
    HeldBack,
}

impl MigrationFindingKind {
    pub(crate) const fn construct(self) -> &'static str {
        match self {
            Self::Unread => "unread",
            Self::HeldBack => "held_back",
        }
    }
}

/// A suggested rewrite for an unsupported construct.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
#[non_exhaustive]
pub enum MigrationRemedy {
    Visited,
    Once,
    Sequence,
    Calculation,
    Option,
    Choice,
    LineGroup,
    When,
    Detour,
    Tunnel,
    Thread,
    KnotWithParameters,
    ComputedJump,
    Random,
    Link,
    ComputedLink,
    Included,
    Media,
    Question,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Advice {
    pub(crate) detail: Cow<'static, str>,
    pub(crate) remedy: Option<MigrationRemedy>,
}

impl Advice {
    pub(crate) fn calculation(detail: impl Into<Cow<'static, str>>) -> Self {
        Self::with(detail, MigrationRemedy::Calculation)
    }

    pub(crate) fn with(detail: impl Into<Cow<'static, str>>, remedy: MigrationRemedy) -> Self {
        Self {
            detail: detail.into(),
            remedy: Some(remedy),
        }
    }
}

impl From<&'static str> for Advice {
    fn from(detail: &'static str) -> Self {
        Cow::Borrowed(detail).into()
    }
}

impl From<String> for Advice {
    fn from(detail: String) -> Self {
        Cow::<str>::Owned(detail).into()
    }
}

impl From<Cow<'static, str>> for Advice {
    fn from(detail: Cow<'static, str>) -> Self {
        Self {
            detail,
            remedy: None,
        }
    }
}
