use std::fmt;

/// An item's number in a list someone reads, counted from 1.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct ItemNumber(usize);

impl ItemNumber {
    pub(crate) const FIRST: Self = Self(1);

    pub(crate) const fn of_index(index: usize) -> Self {
        Self(index + 1)
    }
}

impl fmt::Display for ItemNumber {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}
