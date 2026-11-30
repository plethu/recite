use super::PluralRuleError;
use super::ast::{Arithmetic, Comparison, Expr, Logical, Unary};

impl Expr {
    pub(super) fn evaluate(&self, n: i64) -> Result<i64, PluralRuleError> {
        match self {
            Self::Number(value) => Ok(*value),
            Self::N => Ok(n),
            Self::Unary(Unary::Not, expression) => Ok((expression.evaluate(n)? == 0) as i64),
            Self::Unary(Unary::Plus, expression) => expression.evaluate(n),
            Self::Unary(Unary::Minus, expression) => expression
                .evaluate(n)?
                .checked_neg()
                .ok_or(PluralRuleError::ArithmeticOverflow),
            Self::Conditional(condition, when_true, when_false) => {
                if condition.evaluate(n)? != 0 {
                    when_true.evaluate(n)
                } else {
                    when_false.evaluate(n)
                }
            }
            Self::Logical(Logical::And, left, right) => {
                if left.evaluate(n)? == 0 {
                    Ok(0)
                } else {
                    Ok((right.evaluate(n)? != 0) as i64)
                }
            }
            Self::Logical(Logical::Or, left, right) => {
                if left.evaluate(n)? != 0 {
                    Ok(1)
                } else {
                    Ok((right.evaluate(n)? != 0) as i64)
                }
            }
            Self::Comparison(operator, left, right) => {
                let left = left.evaluate(n)?;
                let right = right.evaluate(n)?;
                let holds = match operator {
                    Comparison::Eq => left == right,
                    Comparison::Ne => left != right,
                    Comparison::Le => left <= right,
                    Comparison::Ge => left >= right,
                    Comparison::Lt => left < right,
                    Comparison::Gt => left > right,
                };
                Ok(holds as i64)
            }
            Self::Arithmetic(operator, left, right) => {
                let left = left.evaluate(n)?;
                let right = right.evaluate(n)?;
                if matches!(operator, Arithmetic::Div | Arithmetic::Rem) && right == 0 {
                    return Err(PluralRuleError::DivisionByZero);
                }
                match operator {
                    Arithmetic::Add => left.checked_add(right),
                    Arithmetic::Sub => left.checked_sub(right),
                    Arithmetic::Mul => left.checked_mul(right),
                    Arithmetic::Div => left.checked_div(right),
                    Arithmetic::Rem => left.checked_rem(right),
                }
                .ok_or(PluralRuleError::ArithmeticOverflow)
            }
        }
    }
}
