//! A plural line's texts as an Ink conditional, which picks between them as gettext does.
use recite_core::po::PluralRule;
use recite_core::po::plural_expression::{Arithmetic, Comparison, Expr, Logical, Unary};

/// How a source line picks between its two texts.
const SOURCE_RULE: &str = "nplurals=2; plural=(n == 1 ? 0 : 1);";

pub(super) fn source_rule() -> PluralRule {
    PluralRule::parse(SOURCE_RULE)
        .unwrap_or_else(|error| unreachable!("the rule is well formed: {error}"))
}

/// The text of `forms` that `rule` picks for the variable `count`.
pub(super) fn pick(rule: &PluralRule, count: &str, forms: &[String]) -> String {
    let form = |index: usize| {
        forms
            .get(index)
            .or(forms.last())
            .map_or("", String::as_str)
            .to_owned()
    };
    choose(rule.expression(), count, rule.forms(), &form)
}

fn choose(expression: &Expr, count: &str, forms: usize, form: &impl Fn(usize) -> String) -> String {
    match expression {
        Expr::Number(number) => form(usize::try_from(*number).unwrap_or(usize::MAX)),
        Expr::Conditional(condition, met, otherwise) => either(
            &written(condition, count),
            &choose(met, count, forms, form),
            &choose(otherwise, count, forms, form),
        ),
        Expr::Logical(..) | Expr::Comparison(..) | Expr::Unary(Unary::Not, _) => {
            either(&written(expression, count), &form(1), &form(0))
        }
        Expr::Unary(Unary::Plus, inner) => choose(inner, count, forms, form),
        Expr::N | Expr::Unary(..) | Expr::Arithmetic(..) => {
            let last = forms.saturating_sub(1);
            (0..last).rev().fold(form(last), |otherwise, index| {
                let condition = format!("{} == {index}", operand(expression, count));
                either(&condition, &form(index), &otherwise)
            })
        }
    }
}

fn either(condition: &str, met: &str, otherwise: &str) -> String {
    format!("{{{condition}:{met}|{otherwise}}}")
}

/// `expression` in Ink, with brackets wherever an operand has an operator of its own, since Ink's
/// precedence isn't C's.
fn written(expression: &Expr, count: &str) -> String {
    let binary = |operator: &str, left: &Expr, right: &Expr| {
        format!(
            "{} {operator} {}",
            operand(left, count),
            operand(right, count)
        )
    };
    match expression {
        Expr::Number(number) => number.to_string(),
        Expr::N => count.to_owned(),
        Expr::Unary(Unary::Not, inner) => format!("not {}", operand(inner, count)),
        Expr::Unary(Unary::Plus, inner) => written(inner, count),
        Expr::Unary(Unary::Minus, inner) => format!("-{}", operand(inner, count)),
        Expr::Logical(Logical::Or, left, right) => binary("or", left, right),
        Expr::Logical(Logical::And, left, right) => binary("and", left, right),
        Expr::Comparison(operator, left, right) => {
            let operator = match operator {
                Comparison::Eq => "==",
                Comparison::Ne => "!=",
                Comparison::Le => "<=",
                Comparison::Ge => ">=",
                Comparison::Lt => "<",
                Comparison::Gt => ">",
            };
            binary(operator, left, right)
        }
        Expr::Arithmetic(operator, left, right) => {
            let operator = match operator {
                Arithmetic::Add => "+",
                Arithmetic::Sub => "-",
                Arithmetic::Mul => "*",
                Arithmetic::Div => "/",
                Arithmetic::Rem => "%",
            };
            binary(operator, left, right)
        }
        // Ink has no conditional expression, but it counts a true condition as one.
        Expr::Conditional(condition, met, otherwise) => {
            let condition = operand(condition, count);
            format!(
                "(({condition} != 0) * {}) + (({condition} == 0) * {})",
                operand(met, count),
                operand(otherwise, count)
            )
        }
    }
}

fn operand(expression: &Expr, count: &str) -> String {
    match expression {
        Expr::Number(_) | Expr::N => written(expression, count),
        Expr::Unary(Unary::Plus, inner) => operand(inner, count),
        _ => format!("({})", written(expression, count)),
    }
}

#[cfg(test)]
mod tests;
