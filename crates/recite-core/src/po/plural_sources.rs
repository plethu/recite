use super::PluralArm;

/// The two texts that a plural line is written with.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PluralSources<'a> {
    pub singular: &'a str,
    pub plural: &'a str,
}

impl PluralSources<'_> {
    /// Checks the translation for `arm` with `check`, which gets a text to compare it with.
    ///
    /// Any translation can match the plural: Russian has one form for 1, 21 and 31, so it shows the
    /// count. The first can match the singular instead, and so can one that `is_for_one_count`, such
    /// as Arabic's for 2. The error is from the text it would usually match.
    ///
    /// # Errors
    ///
    /// When `check` refuses each text that the translation can match.
    pub fn check<E>(
        self,
        arm: PluralArm,
        is_for_one_count: impl FnOnce() -> bool,
        mut check: impl FnMut(&str) -> Result<(), E>,
    ) -> Result<(), E> {
        if arm == PluralArm::FIRST {
            return check(self.singular).or_else(|error| check(self.plural).map_err(|_| error));
        }
        check(self.plural).or_else(|error| {
            if is_for_one_count() {
                check(self.singular).map_err(|_| error)
            } else {
                Err(error)
            }
        })
    }
}
