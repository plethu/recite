use super::super::ast::{Comparison, Expr, Unary};
use super::range::{CountDomain, ValueRange};

pub(super) fn comparison_range(operator: Comparison, left: &Expr, right: &Expr) -> ValueRange {
    if left == right {
        ValueRange::exact(i64::from(holds_for_equal_operands(operator)))
    } else {
        ValueRange { min: 0, max: 1 }
    }
}

pub(super) fn refine_domain(
    condition: &Expr,
    domain: CountDomain,
    desired: bool,
) -> Option<CountDomain> {
    if let Some(known) = known_condition(condition) {
        return (known == desired).then_some(domain);
    }
    let Expr::Comparison(operator, left, right) = condition else {
        return None;
    };
    let (operator, value) = count_comparison(*operator, left, right)?;
    let operator = if desired {
        operator
    } else {
        negate_comparison(operator)
    };
    match operator {
        Comparison::Eq => {
            (domain.min <= value && value <= domain.max).then_some(CountDomain::exact(value))
        }
        Comparison::Ne => exclude_value(domain, value),
        Comparison::Le => upper_bound(domain, value),
        Comparison::Ge => lower_bound(domain, value),
        Comparison::Lt => value
            .checked_sub(1)
            .and_then(|max| upper_bound(domain, max)),
        Comparison::Gt => value
            .checked_add(1)
            .and_then(|min| lower_bound(domain, min)),
    }
}

fn exclude_value(domain: CountDomain, value: i64) -> Option<CountDomain> {
    if domain.min == domain.max && domain.min == value {
        None
    } else if value == domain.min {
        value.checked_add(1).map(|min| CountDomain {
            min,
            max: domain.max,
        })
    } else if value == domain.max {
        value.checked_sub(1).map(|max| CountDomain {
            min: domain.min,
            max,
        })
    } else {
        Some(domain)
    }
}

fn upper_bound(domain: CountDomain, max: i64) -> Option<CountDomain> {
    (max >= domain.min).then_some(CountDomain {
        min: domain.min,
        max: domain.max.min(max),
    })
}

fn lower_bound(domain: CountDomain, min: i64) -> Option<CountDomain> {
    (min <= domain.max).then_some(CountDomain {
        min: domain.min.max(min),
        max: domain.max,
    })
}

const fn negate_comparison(operator: Comparison) -> Comparison {
    match operator {
        Comparison::Eq => Comparison::Ne,
        Comparison::Ne => Comparison::Eq,
        Comparison::Le => Comparison::Gt,
        Comparison::Ge => Comparison::Lt,
        Comparison::Lt => Comparison::Ge,
        Comparison::Gt => Comparison::Le,
    }
}

fn known_condition(expression: &Expr) -> Option<bool> {
    let Expr::Comparison(operator, left, right) = expression else {
        return None;
    };
    (left == right).then(|| holds_for_equal_operands(*operator))
}

/// Whether a comparison holds when both operands are the same expression.
const fn holds_for_equal_operands(operator: Comparison) -> bool {
    match operator {
        Comparison::Eq | Comparison::Le | Comparison::Ge => true,
        Comparison::Ne | Comparison::Lt | Comparison::Gt => false,
    }
}

fn count_comparison(operator: Comparison, left: &Expr, right: &Expr) -> Option<(Comparison, i64)> {
    match (left, right) {
        (Expr::N, literal) => integer_literal(literal).map(|value| (operator, value)),
        (literal, Expr::N) => {
            integer_literal(literal).map(|value| (reverse_comparison(operator), value))
        }
        _ => None,
    }
}

fn integer_literal(expression: &Expr) -> Option<i64> {
    match expression {
        Expr::Number(value) => Some(*value),
        Expr::Unary(Unary::Plus, expression) => integer_literal(expression),
        Expr::Unary(Unary::Minus, expression) => {
            integer_literal(expression).and_then(i64::checked_neg)
        }
        _ => None,
    }
}

const fn reverse_comparison(operator: Comparison) -> Comparison {
    match operator {
        Comparison::Le => Comparison::Ge,
        Comparison::Ge => Comparison::Le,
        Comparison::Lt => Comparison::Gt,
        Comparison::Gt => Comparison::Lt,
        Comparison::Eq | Comparison::Ne => operator,
    }
}
