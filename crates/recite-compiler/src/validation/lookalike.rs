//! Known names that read the same on screen as an unknown one, by Unicode's table of lookalikes.

use std::cell::OnceCell;
use std::collections::BTreeMap;

use unicode_security::confusable_detection::skeleton;

/// Names by what they look like. The first in name order stands for any that look the same.
type Shapes<'c> = BTreeMap<String, &'c str>;

/// ASCII pairs such as `rn` and `m` don't count: a reader can tell those apart.
pub(crate) struct Lookalikes<'c> {
    ascii: Vec<&'c str>,
    ascii_shapes: OnceCell<Shapes<'c>>,
    other_shapes: Shapes<'c>,
}

impl<'c> Lookalikes<'c> {
    pub(crate) fn new(names: impl IntoIterator<Item = &'c str>) -> Self {
        let (ascii, others): (Vec<_>, Vec<_>) = names.into_iter().partition(|name| name.is_ascii());
        Self {
            ascii,
            ascii_shapes: OnceCell::new(),
            other_shapes: shapes(others),
        }
    }

    /// The name that looks the same as `name` and isn't it.
    pub(crate) fn find(&self, name: &str) -> Option<&'c str> {
        if name.is_ascii() && self.other_shapes.is_empty() {
            return None;
        }
        let shape = shape(name);
        let other = self.other_shapes.get(&shape).copied();
        other.filter(|other| *other != name).or_else(|| {
            let ascii = (!name.is_ascii()).then(|| {
                self.ascii_shapes
                    .get_or_init(|| shapes(self.ascii.iter().copied()))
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
