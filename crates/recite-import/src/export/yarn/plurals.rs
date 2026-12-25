//! Which text each of a language's plural categories takes. Yarn Spinner picks a text by category,
//! and gettext picks one by rule.
use std::collections::BTreeMap;

use icu_locale_core::LanguageIdentifier;
use icu_plurals::{PluralCategory, PluralRules};
use recite_core::po::PluralRule;

/// How a source line picks between its two texts.
const SOURCE_RULE: &str = "nplurals=2; plural=(n != 1);";
/// A million, because some languages have a category for whole millions.
const COUNTS: [i64; 2] = [1_000, 1_000_000];

const CATEGORIES: [PluralCategory; 6] = [
    PluralCategory::Zero,
    PluralCategory::One,
    PluralCategory::Two,
    PluralCategory::Few,
    PluralCategory::Many,
    PluralCategory::Other,
];

/// One of a rule's texts.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct PluralForm(usize);

impl PluralForm {
    fn of(rule: &PluralRule, count: i64) -> Self {
        Self(rule.form(count).unwrap_or_default())
    }

    /// The text for this form, or the last when there are fewer.
    pub(super) fn pick<T>(self, texts: &[T]) -> Option<&T> {
        texts.get(self.0).or(texts.last())
    }
}

/// How a language's plural lines can read differently in Yarn Spinner.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Doubt {
    /// Two counts have their own texts, and Yarn has one for both.
    Merged { count: i64, reads_as: i64 },
    /// Yarn may not know the language, and would then use one text for every count.
    Unknown,
}

impl Doubt {
    pub(super) fn detail(self, language: &str) -> String {
        match self {
            Self::Merged { count, reads_as } => format!(
                "In `{language}`, Yarn Spinner uses the same plural text for {count} and \
                 {reads_as}."
            ),
            Self::Unknown => format!(
                "In `{language}`, Yarn Spinner may use the same plural text for every count."
            ),
        }
    }
}

#[derive(Debug)]
pub(super) struct Categories {
    /// Each category's name in Yarn, with its text.
    names: Vec<(&'static str, PluralForm)>,
    /// Taken by whoever reports it, so each language is reported once.
    pub(super) doubt: Option<Doubt>,
}

impl Categories {
    pub(super) fn of_source(language: &str) -> Self {
        let rule = PluralRule::parse(SOURCE_RULE)
            .unwrap_or_else(|error| unreachable!("the rule is well formed: {error}"));
        Self::new(language, &rule)
    }

    pub(super) fn new(language: &str, rule: &PluralRule) -> Self {
        let known = plural_rules(language).filter(|rules| rules.categories().count() > 1);
        let Some(rules) = known else {
            let examples = CATEGORIES
                .map(|category| (name(category), PluralForm::of(rule, example(category))));
            return Self {
                names: examples.into(),
                doubt: (rule.forms() > 1).then_some(Doubt::Unknown),
            };
        };
        let mut counts = BTreeMap::<PluralCategory, Vec<(i64, PluralForm)>>::new();
        for count in (0..=200).chain(COUNTS) {
            let form = PluralForm::of(rule, count);
            counts
                .entry(rules.category_for(count))
                .or_default()
                .push((count, form));
        }
        let mut doubt = None;
        let mut names = Vec::new();
        for category in CATEGORIES {
            let form = if let Some(counts) = counts.get(&category) {
                let form = most_common(counts);
                doubt = doubt.or_else(|| merged(counts, form));
                form
            } else if rules.categories().any(|used| used == category) {
                PluralForm::of(rule, example(category))
            } else {
                continue;
            };
            names.push((name(category), form));
        }
        Self { names, doubt }
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = (&'static str, PluralForm)> {
        self.names.iter().copied()
    }
}

/// Languages that ICU has plural rules for and Yarn Spinner doesn't.
const UNKNOWN_TO_YARN: [&str; 8] = ["blo", "csw", "cv", "ie", "kok", "lld", "tg", "vi"];

/// The rules Yarn has for `language`. It ignores a region, and knows no language with a script.
fn plural_rules(language: &str) -> Option<PluralRules> {
    let identifier = language.parse::<LanguageIdentifier>().ok()?;
    let language = identifier.language;
    if identifier.script.is_some() || UNKNOWN_TO_YARN.contains(&language.as_str()) {
        return None;
    }
    PluralRules::try_new_cardinal(LanguageIdentifier::from(language).into()).ok()
}

/// The text most of a category's counts take, or the largest count's when it's a tie.
fn most_common(counts: &[(i64, PluralForm)]) -> PluralForm {
    let uses = |form| counts.iter().filter(|(_, other)| *other == form).count();
    counts
        .iter()
        .max_by_key(|(count, form)| (uses(*form), *count))
        .map_or(PluralForm(0), |(_, form)| *form)
}

fn merged(counts: &[(i64, PluralForm)], chosen: PluralForm) -> Option<Doubt> {
    let first = |takes_chosen: bool| {
        counts
            .iter()
            .find(|(_, form)| (*form == chosen) == takes_chosen)
            .map(|(count, _)| *count)
    };
    Some(Doubt::Merged {
        count: first(false)?,
        reads_as: first(true)?,
    })
}

const fn example(category: PluralCategory) -> i64 {
    match category {
        PluralCategory::Zero => 0,
        PluralCategory::One => 1,
        PluralCategory::Two => 2,
        PluralCategory::Few => 3,
        PluralCategory::Many => 11,
        PluralCategory::Other => 100,
    }
}

const fn name(category: PluralCategory) -> &'static str {
    match category {
        PluralCategory::Zero => "zero",
        PluralCategory::One => "one",
        PluralCategory::Two => "two",
        PluralCategory::Few => "few",
        PluralCategory::Many => "many",
        PluralCategory::Other => "other",
    }
}
