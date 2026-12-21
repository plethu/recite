use std::collections::BTreeMap;

use crate::fixture::Supplied;

/// How far a run has got through each list, so each check or visit uses the next entry.
#[derive(Debug, Default)]
pub(crate) struct Turns {
    taken: BTreeMap<String, usize>,
}

impl Turns {
    pub(crate) fn taken(&self, key: &str) -> usize {
        self.taken.get(key).copied().unwrap_or_default()
    }

    /// The entry for this use of `key`. A used-up list gives back how many entries it held.
    pub(crate) fn next<'a, T>(
        &mut self,
        key: &str,
        supplied: &'a Supplied<T>,
    ) -> Result<&'a T, usize> {
        let list = match supplied {
            Supplied::Always(value) => return Ok(value),
            Supplied::InTurn(list) => list,
        };
        let taken = match self.taken.get_mut(key) {
            Some(taken) => taken,
            None => self.taken.entry(key.to_owned()).or_default(),
        };
        let entry = list.get(*taken).ok_or(list.len())?;
        *taken += 1;
        Ok(entry)
    }
}
