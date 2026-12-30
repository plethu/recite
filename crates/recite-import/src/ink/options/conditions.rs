use crate::guidance::Advice;
use crate::script::expression::Expression;
use crate::script::syntax::Options;

pub(super) type Asked<'a> = Result<Expression<'a>, Advice>;

// An Ink fallback puts the prompt inside a branch. A lock guaranteed by that branch
// cannot hide the choice, even if other choices also require more specific conditions.
pub(super) fn prompt_guard<'a>(options: &mut Options<'a>, conditions: Vec<Asked<'a>>) -> Asked<'a> {
    let guard = combined(conditions, Expression::Any)?;
    for choice in &mut options.choices {
        if let Ok(said) = &mut choice.said
            && let Some(Ok(required)) = &said.condition
            && guarantees(&guard, required)
        {
            said.condition = None;
        }
    }
    Ok(guard)
}

fn guarantees(guard: &Expression<'_>, required: &Expression<'_>) -> bool {
    guard == required
        || match guard {
            Expression::All(parts) => parts.iter().any(|part| guarantees(part, required)),
            Expression::Any(parts) => parts.iter().all(|part| guarantees(part, required)),
            _ => false,
        }
}

/// One condition for all of `conditions`, which `join` puts together.
pub(super) fn combined<'a>(
    all: Vec<Asked<'a>>,
    join: impl FnOnce(Vec<Expression<'a>>) -> Expression<'a>,
) -> Asked<'a> {
    let mut conditions = Vec::with_capacity(all.len());
    for condition in all {
        if !conditions.contains(&condition) {
            conditions.push(condition);
        }
    }
    if conditions.len() == 1 {
        return conditions.remove(0);
    }
    let conditions = conditions.into_iter().collect::<Result<_, _>>();
    conditions.map(join)
}
