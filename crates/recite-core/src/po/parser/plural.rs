//! Bounded gettext plural expression parsing and evaluation.
//!
//! Catalogue loading and runtime providers share these modules so arm
//! selection stays deterministic and bounded.

pub mod ast;
mod evaluate;
mod parse;
mod validation;

use crate::po::PluralArm;

#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum PluralRuleError {
    #[error("invalid Plural-Forms header")]
    InvalidHeader,
    #[error("plural count must be non-negative")]
    NegativeCount,
    #[error("plural expression arithmetic overflowed")]
    ArithmeticOverflow,
    #[error("plural expression divided by zero")]
    DivisionByZero,
    #[error("plural expression selected arm {arm}, but nplurals is {nplurals}")]
    ArmOutOfRange {
        // ast-grep-ignore: rust-numeric-identities — compatibility: a published error field
        arm: i64,
        nplurals: usize,
    },
}

/// No language needs more than six. A catalogue lists every form of each plural entry, so an
/// unbounded count would let one header make it any size.
const MAX_FORMS: usize = 32;

pub(super) fn validate_header(value: &str) -> Result<(usize, String), PluralRuleError> {
    parse_validated(value).map(|(nplurals, expression, _)| (nplurals, expression))
}

/// The one parse-then-validate path, so a parsed rule refuses exactly what validation refuses.
fn parse_validated(value: &str) -> Result<(usize, String, ast::Expr), PluralRuleError> {
    let (nplurals, expression, parsed) =
        parse_header_parts(value).ok_or(PluralRuleError::InvalidHeader)?;
    parsed.validate(nplurals)?;
    Ok((nplurals, expression, parsed))
}

fn parse_header_parts(value: &str) -> Option<(usize, String, ast::Expr)> {
    let mut nplurals = None;
    let mut plural = None;
    let mut parsed_plural = None;
    let mut seen_nplurals = false;
    let mut seen_plural = false;
    for part in value.split(';') {
        let Some((key, value)) = part.trim().split_once('=') else {
            continue;
        };
        match key.trim() {
            "nplurals" => {
                if seen_nplurals {
                    return None;
                }
                seen_nplurals = true;
                nplurals = Some(
                    value
                        .trim()
                        .parse()
                        .ok()
                        .filter(|forms| (1..=MAX_FORMS).contains(forms))?,
                );
            }
            "plural" => {
                if seen_plural {
                    return None;
                }
                seen_plural = true;
                let expression = value.trim();
                let parsed = parse::parse_expression(expression).ok()?;
                plural = Some(expression.to_owned());
                parsed_plural = Some(parsed);
            }
            _ => {}
        }
    }
    Some((nplurals?, plural?, parsed_plural?))
}

pub fn evaluate_plural_form(value: &str, count: i64) -> Result<usize, PluralRuleError> {
    let (nplurals, _, expression) =
        parse_header_parts(value).ok_or(PluralRuleError::InvalidHeader)?;
    select_form(nplurals, &expression, count)
}

fn select_form(
    nplurals: usize,
    expression: &ast::Expr,
    count: i64,
) -> Result<usize, PluralRuleError> {
    if count < 0 {
        return Err(PluralRuleError::NegativeCount);
    }
    let arm = expression.evaluate(count)?;
    usize::try_from(arm)
        .ok()
        .filter(|index| *index < nplurals)
        .ok_or(PluralRuleError::ArmOutOfRange { arm, nplurals })
}

/// A validated gettext `Plural-Forms` rule, parsed once so it can pick the form for many counts,
/// as when showing which counts each form covers.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PluralRule {
    forms: usize,
    expression: ast::Expr,
}

impl PluralRule {
    /// Parses and validates `value` as [`validate_plural_rule`] does.
    pub fn parse(value: &str) -> Result<Self, PluralRuleError> {
        parse_validated(value).map(|(forms, _, expression)| Self { forms, expression })
    }

    /// The number of forms, `nplurals`.
    pub fn forms(&self) -> usize {
        self.forms
    }

    /// How the form is worked out from the count.
    pub fn expression(&self) -> &ast::Expr {
        &self.expression
    }

    /// The zero-based form a non-negative `count` takes.
    pub fn form(&self, count: i64) -> Result<usize, PluralRuleError> {
        select_form(self.forms, &self.expression, count)
    }

    /// Whether `arm` is only for one count, as Arabic's form for 2 is.
    #[must_use]
    pub fn is_for_one_count(&self, arm: PluralArm) -> bool {
        // Languages' rules look at a count's last two digits, so a form for more than one count has
        // two of them by here.
        const COUNTS: i64 = 200;
        let mut covered = (0..COUNTS).filter(|count| self.form(*count) == Ok(arm.index()));
        covered.next().is_some() && covered.next().is_none()
    }
}

/// Validates a gettext `Plural-Forms` header for every non-negative `i64`
/// count represented by the bounded expression validator.
///
/// Runtime lookup still uses [`evaluate_plural_form`] for one count, while
/// catalogue owners should call this function when accepting a rule so an
/// invalid arm, overflow, or arithmetic fault cannot be deferred to a rare
/// runtime count.
pub fn validate_plural_rule(value: &str) -> Result<usize, PluralRuleError> {
    validate_header(value).map(|(nplurals, _)| nplurals)
}
