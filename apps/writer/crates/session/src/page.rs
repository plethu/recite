use std::ops::Range;

/// One page of something shown a page at a time.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PageIndex(usize);

impl PageIndex {
    pub const FIRST: Self = Self(0);

    pub const fn new(index: usize) -> Self {
        Self(index)
    }

    /// The page that shows the item at `item_index` when each holds `size`.
    pub const fn holding(item_index: usize, size: usize) -> Self {
        Self(item_index / size)
    }

    pub const fn index(self) -> usize {
        self.0
    }

    /// The page's number as a reader counts, from one.
    pub const fn number(self) -> usize {
        self.0 + 1
    }

    pub const fn is_first(self) -> bool {
        self.0 == 0
    }

    pub const fn is_last_of(self, pages: usize) -> bool {
        self.0 + 1 >= pages
    }

    /// This page, or the last when there are only `pages`.
    pub fn within(self, pages: usize) -> Self {
        Self(self.0.min(pages.saturating_sub(1)))
    }

    /// The first page stays where it is.
    pub const fn previous(self) -> Self {
        Self(self.0.saturating_sub(1))
    }

    pub const fn next(self) -> Self {
        Self(self.0 + 1)
    }

    /// How many items come before this page when each holds `size`.
    pub const fn first_item(self, size: usize) -> usize {
        self.0 * size
    }

    /// The items this page shows of `total`, when each holds `size`.
    pub fn items(self, size: usize, total: usize) -> Range<usize> {
        self.first_item(size)..self.next().first_item(size).min(total)
    }
}

#[cfg(test)]
mod tests;
