//! Known names that read the same on screen as an unknown one, by Unicode's table of lookalikes.

use std::cell::OnceCell;
use std::collections::BTreeMap;

use unicode_security::confusable_detection::skeleton;

/// Names by what they look like. The first in name order stands for any that look the same.
type Shapes<'c> = BTreeMap<String, &'c str>;

/// ASCII pairs such as `rn` and `m` don't count: a reader can tell those apart.
pub(crate) struct Lookalikes<'c> {
    ascii: OnceCell<Shapes<'c>>,
    others: Shapes<'c>,
}

impl<'c> Lookalikes<'c> {
    /// Keeps only the names that aren't ASCII, because most projects have none.
    pub(crate) fn new(names: impl IntoIterator<Item = &'c str>) -> Self {
        Self {
            ascii: OnceCell::new(),
            others: shapes(names.into_iter().filter(|name| !name.is_ascii())),
        }
    }

    /// The name that looks the same as `name` and isn't it. `names` are those given to
    /// [`Self::new`], read only when an ASCII one could match.
    pub(crate) fn find(
        &self,
        name: &str,
        names: impl IntoIterator<Item = &'c str>,
    ) -> Option<&'c str> {
        if name.is_ascii() && self.others.is_empty() {
            return None;
        }
        let shape = shape(name);
        let other = self.others.get(&shape).copied();
        other.filter(|other| *other != name).or_else(|| {
            let ascii = (!name.is_ascii()).then(|| {
                self.ascii
                    .get_or_init(|| shapes(names.into_iter().filter(|name| name.is_ascii())))
            });
            ascii?.get(&shape).copied()
        })
    }
}

fn shapes<'c>(names: impl IntoIterator<Item = &'c str>) -> Shapes<'c> {
    let mut shapes = Shapes::new();
    for name in names {
        shapes
            .entry(shape(name))
            .and_modify(|first| *first = name.min(first))
            .or_insert(name);
    }
    shapes
}

fn shape(name: &str) -> String {
    skeleton(name).collect()
}

#[cfg(test)]
mod tests;
