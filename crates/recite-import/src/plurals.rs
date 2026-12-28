//! Which of a language's plural categories each of gettext's plural texts is for.
use icu_locale_core::LanguageIdentifier;
use icu_plurals::{PluralCategory, PluralRules};
use recite_core::po::PluralRule;

pub(crate) const CATEGORIES: [PluralCategory; 6] = [
    PluralCategory::Zero,
    PluralCategory::One,
    PluralCategory::Two,
    PluralCategory::Few,
    PluralCategory::Many,
    PluralCategory::Other,
];

pub(crate) const fn name(category: PluralCategory) -> &'static str {
    match category {
        PluralCategory::Zero => "zero",
        PluralCategory::One => "one",
        PluralCategory::Two => "two",
        PluralCategory::Few => "few",
        PluralCategory::Many => "many",
        PluralCategory::Other => "other",
    }
}

/// Between them, how gettext catalogues pick a plural's text in every language that ICU groups the
/// same way.
const HEADERS: [&str; 17] = [
    "nplurals=1; plural=0;",
    "nplurals=2; plural=(n != 1);",
    "nplurals=2; plural=(n > 1);",
    "nplurals=2; plural=(n%10!=1 || n%100==11);",
    "nplurals=2; plural=(n%10==4 || n%10==6 || n%10==9);",
    "nplurals=3; plural=(n==1 ? 0 : n>=2 && n<=4 ? 1 : 2);",
    "nplurals=3; plural=(n%10==1 && n%100!=11 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) \
     ? 1 : 2);",
    "nplurals=3; plural=(n==1 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2);",
    "nplurals=3; plural=(n%10==1 && n%100!=11 ? 0 : n%10>=2 && (n%100<10 || n%100>=20) ? 1 : 2);",
    "nplurals=3; plural=(n==1 ? 0 : n==0 || n%100>0 && n%100<20 ? 1 : 2);",
    "nplurals=3; plural=(n==1 ? 0 : n==2 ? 1 : 2);",
    "nplurals=3; plural=(n==0 ? 0 : n==1 ? 1 : 2);",
    "nplurals=4; plural=(n%100==1 ? 0 : n%100==2 ? 1 : n%100==3 || n%100==4 ? 2 : 3);",
    "nplurals=5; plural=(n==1 ? 0 : n==2 ? 1 : n>=3 && n<=6 ? 2 : n>=7 && n<=10 ? 3 : 4);",
    "nplurals=5; plural=(n==1 ? 0 : n==2 ? 1 : n==0 || n%100>=3 && n%100<=10 ? 2 : n%100>=11 && \
     n%100<=19 ? 3 : 4);",
    "nplurals=6; plural=(n==0 ? 0 : n==1 ? 1 : n==2 ? 2 : n%100>=3 && n%100<=10 ? 3 : n%100>=11 ? \
     4 : 5);",
    "nplurals=6; plural=(n==0 ? 0 : n==1 ? 1 : n==2 ? 2 : n==3 ? 3 : n==6 ? 4 : 5);",
];

/// How a language's catalogue picks a plural's text.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Forms {
    /// For its `Plural-Forms` header.
    pub(crate) header: &'static str,
    /// The category that each text is for.
    pub(crate) categories: Vec<&'static str>,
}

impl Forms {
    /// Those of `language`, a BCP 47 tag, if they're known.
    pub(crate) fn of(language: &str) -> Option<Self> {
        let mut locale = language.parse::<LanguageIdentifier>().ok()?;
        // ICU has no rules for a language written in one of its scripts, such as `sr-Latn`.
        locale.script = None;
        let rules = PluralRules::try_new_cardinal(locale.into()).ok()?;
        HEADERS.into_iter().find_map(|header| {
            let rule = PluralRule::parse(header).ok()?;
            let mut categories = vec![None; rule.forms()];
            for count in 0..=200 {
                let category = rules.category_for(count);
                let known = categories.get_mut(rule.form(count).ok()?)?;
                if known.get_or_insert(category) != &category {
                    return None;
                }
            }
            let categories = categories.into_iter().collect::<Option<Vec<_>>>()?;
            let is_shared = |category| categories.iter().filter(|other| *other == category).count();
            categories
                .iter()
                .all(|category| is_shared(category) == 1)
                .then(|| Self {
                    header,
                    categories: categories.into_iter().map(name).collect(),
                })
        })
    }
}

#[cfg(test)]
mod tests;
