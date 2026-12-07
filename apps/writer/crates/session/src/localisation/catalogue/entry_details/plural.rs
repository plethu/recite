//! Which counts each plural form covers, worked out from the catalogue's own gettext rule.
//!
//! Gettext numbers its forms and leaves what each means to the rule's expression. Writer walks the
//! rule over a bounded range of counts, so a translator sees the counts themselves, and names the
//! forms with their CLDR plural categories only where the catalogue's language is known and its
//! rule sorts every count in the walk exactly as CLDR does. A name that disagreed with the rule
//! would mislead more than a number.
use crate::messages::{MsgId, format as formatted, text as wording};
use icu_locale_core::Locale;
use icu_plurals::{PluralCategory, PluralRules};
use recite_core::{LocaleId, po::PluralRule};

/// The highest count walked. Arabic's forms repeat by hundreds, so the walk reaches past them.
const WALK: i64 = 1000;
/// Runs of counts shown per form; enough to show the exceptions in Slavic and Arabic rules.
const RUNS: usize = 3;

pub enum PluralGuide {
    Singular,
    Valid {
        rule: String,
        forms: Vec<PluralForm>,
    },
    Invalid {
        rule: Option<String>,
    },
}

/// One form of a valid rule: its CLDR category when the rule agrees with CLDR, and the counts it
/// covers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluralForm {
    pub category: Option<PluralCategory>,
    pub counts: Vec<Run>,
    /// The form covers more counts than `counts` shows.
    pub more: bool,
}

/// Consecutive counts in one form, `first..=last`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    pub first: i64,
    pub last: i64,
}

impl PluralGuide {
    pub fn valid(&self) -> bool {
        !matches!(self, Self::Invalid { .. })
    }
    pub fn is_plural(&self) -> bool {
        !matches!(self, Self::Singular)
    }
    pub fn rule(&self) -> Option<&str> {
        match self {
            Self::Singular => None,
            Self::Valid { rule, .. } => Some(rule),
            Self::Invalid { rule } => rule.as_deref(),
        }
    }

    /// The form's visible label, such as "One · 0, 1" or "Form 3 · 0, 5–20, 25–30, …". A rule
    /// with one form, as in Japanese, has nothing to tell apart, so it reads as a singular entry.
    pub fn form_caption(&self, index: usize) -> String {
        match self {
            Self::Singular => wording(MsgId::WriterTranslation),
            Self::Valid { forms, .. } if forms.len() == 1 => wording(MsgId::WriterTranslation),
            Self::Valid { forms, .. } => match forms.get(index) {
                Some(form) => format!(
                    "{} · {}",
                    form_title(form, index),
                    counts(form, Voice::Written)
                ),
                None => numbered(index),
            },
            Self::Invalid { .. } => numbered(index),
        }
    }

    /// The form's translation field name for assistive technology, such as "Translation, One: 0,
    /// 1", or "Translation" for a singular entry.
    pub fn field_name(&self, index: usize) -> String {
        let translation = wording(MsgId::WriterTranslation);
        match self.spoken_form(index) {
            Some(form) => format!("{translation}, {form}"),
            None => translation,
        }
    }

    /// A plural form as assistive technology reads it, "One: 0, 1" or "Many: 0, 5 to 20, 25 to 30
    /// and more", with words where the visible label has a dash or an ellipsis, which screen
    /// readers drop. None for a singular entry.
    pub fn spoken_form(&self, index: usize) -> Option<String> {
        match self {
            Self::Singular => None,
            Self::Valid { forms, .. } if forms.len() == 1 => None,
            Self::Valid { forms, .. } => Some(match forms.get(index) {
                Some(form) => format!(
                    "{}: {}",
                    form_title(form, index),
                    counts(form, Voice::Spoken)
                ),
                None => numbered(index),
            }),
            Self::Invalid { .. } => Some(numbered(index)),
        }
    }

    pub(super) fn prepare(rule: Option<&str>, forms: usize, language: Option<&LocaleId>) -> Self {
        let Some(text) = rule else {
            return Self::Invalid { rule: None };
        };
        let parsed = PluralRule::parse(text)
            .ok()
            .filter(|parsed| parsed.forms() == forms);
        let Some(parsed) = parsed else {
            return Self::Invalid {
                rule: Some(text.into()),
            };
        };
        match walk(&parsed, language) {
            Some(forms) => Self::Valid {
                rule: text.into(),
                forms,
            },
            None => Self::Invalid {
                rule: Some(text.into()),
            },
        }
    }
}

/// One bounded walk sorts every count into its form, records each form's runs and checks the
/// rule against CLDR's categories for the language.
fn walk(rule: &PluralRule, language: Option<&LocaleId>) -> Option<Vec<PluralForm>> {
    let cldr = language.and_then(cldr_rules);
    let mut forms = vec![
        Walked {
            runs: Vec::new(),
            categories: Vec::new(),
        };
        rule.forms()
    ];
    for count in 0..=WALK {
        let form = forms.get_mut(rule.form(count).ok()?)?;
        match form.runs.last_mut() {
            Some(run) if run.last + 1 == count => run.last = count,
            _ => form.runs.push(Run {
                first: count,
                last: count,
            }),
        }
        if let Some(cldr) = &cldr {
            let category = cldr.category_for(count as u64);
            if !form.categories.contains(&category) {
                form.categories.push(category);
            }
        }
    }
    let named = cldr.is_some() && agrees_with_cldr(&forms);
    Some(
        forms
            .into_iter()
            .map(|form| PluralForm {
                category: named.then(|| form.categories[0]),
                more: form.runs.len() > RUNS
                    || form.runs.last().is_some_and(|run| run.last == WALK),
                counts: form.runs.into_iter().take(RUNS).collect(),
            })
            .collect(),
    )
}

#[derive(Clone)]
struct Walked {
    runs: Vec<Run>,
    categories: Vec<PluralCategory>,
}

/// Every form maps to exactly one category, and no two forms share one.
fn agrees_with_cldr(forms: &[Walked]) -> bool {
    forms.iter().all(|form| form.categories.len() == 1)
        && forms.iter().enumerate().all(|(index, form)| {
            forms[..index]
                .iter()
                .all(|earlier| earlier.categories != form.categories)
        })
}

fn cldr_rules(language: &LocaleId) -> Option<PluralRules> {
    let locale = Locale::try_from_str(language.as_str()).ok()?;
    PluralRules::try_new_cardinal((&locale).into()).ok()
}

fn form_title(form: &PluralForm, index: usize) -> String {
    match form.category {
        Some(category) => formatted(
            MsgId::WriterPluralCategory,
            [("category", category_key(category))],
        ),
        None => numbered(index),
    }
}

fn numbered(index: usize) -> String {
    format!("{} {}", wording(MsgId::WriterPluralForm), index + 1)
}

fn category_key(category: PluralCategory) -> &'static str {
    match category {
        PluralCategory::Zero => "zero",
        PluralCategory::One => "one",
        PluralCategory::Two => "two",
        PluralCategory::Few => "few",
        PluralCategory::Many => "many",
        PluralCategory::Other => "other",
    }
}

#[derive(Clone, Copy)]
enum Voice {
    /// "0, 5–20, 25–30, …", the list's own ellipsis, which Writer's truncation never follows a
    /// comma with.
    Written,
    /// "0, 5 to 20, 25 to 30 and more"
    Spoken,
}

/// A run of three or more counts is a range, except an open run, which lists its first three
/// counts before the ellipsis, as "2, 3, 4, …".
fn counts(form: &PluralForm, voice: Voice) -> String {
    let mut parts = Vec::new();
    for run in &form.counts {
        let open = run.last == WALK;
        match run.last - run.first {
            _ if open => parts.extend((run.first..=run.last).take(3).map(|n| n.to_string())),
            0 => parts.push(run.first.to_string()),
            1 => parts.extend([run.first.to_string(), run.last.to_string()]),
            _ => parts.push(match voice {
                Voice::Written => format!("{}–{}", run.first, run.last),
                Voice::Spoken => formatted(
                    MsgId::WriterPluralRange,
                    [("first", run.first), ("last", run.last)],
                ),
            }),
        }
    }
    let counts = parts.join(", ");
    match (form.more, voice) {
        (false, _) => counts,
        (true, Voice::Written) => format!("{counts}, …"),
        (true, Voice::Spoken) => format!("{counts} {}", wording(MsgId::WriterPluralAndMore)),
    }
}

#[cfg(test)]
mod tests;
