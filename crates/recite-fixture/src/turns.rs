use std::collections::BTreeMap;

use crate::fixture::Answers;

/// How far a run has got through each list, so each check or visit uses the next entry.
#[derive(Debug, Default)]
pub(crate) struct Turns {
    taken: BTreeMap<String, usize>,
}

impl Turns {
    /// The entry for this use of `key`. A used-up list gives back how many entries it held.
    pub(crate) fn next<'a, T>(
        &mut self,
        key: &str,
        answers: &'a Answers<T>,
    ) -> Result<&'a T, usize> {
        let list = match answers {
            Answers::Always(answer) => return Ok(answer),
            Answers::InTurn(list) => list,
        };
        let taken = match self.taken.get_mut(key) {
            Some(taken) => taken,
            None => self.taken.entry(key.to_owned()).or_default(),
        };
        let answer = list.get(*taken).ok_or(list.len())?;
        *taken += 1;
        Ok(answer)
    }
}
