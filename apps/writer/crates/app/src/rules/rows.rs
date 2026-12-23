use super::*;
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    Condition(ConditionPath, String),
    Effect(EffectIndex, String),
    Argument(ArgumentTarget),
}
pub fn project(rules: &ReplyRules) -> Vec<Row> {
    let mut rows = Vec::new();
    if let Some(root) = &rules.condition {
        expression(root, ConditionPath::ROOT, &mut rows);
    }
    for (index, effect) in rules.effects.iter().enumerate() {
        let index = EffectIndex::new(index);
        rows.push(Row::Effect(index, effect.function.clone()));
        arguments(
            &CallTarget::Effect(index),
            effect.arguments.len(),
            &mut rows,
        );
    }
    rows
}
fn expression(node: &RuleExpression, path: ConditionPath, rows: &mut Vec<Row>) {
    if let RuleExpression::Group(inner) = node {
        expression(inner, path.child(0), rows);
        return;
    }
    let title = match node {
        RuleExpression::Call { function, .. } => function.clone(),
        RuleExpression::All(_) => "All of these".into(),
        RuleExpression::Any(_) => "Any of these".into(),
        RuleExpression::Not(_) => "Not".into(),
        RuleExpression::Group(_) => "Group".into(),
    };
    rows.push(Row::Condition(path.clone(), title));
    match node {
        RuleExpression::Call {
            arguments: args, ..
        } => {
            arguments(&CallTarget::Condition(path), args.len(), rows);
        }
        RuleExpression::All(items) | RuleExpression::Any(items) => {
            for (index, item) in items.iter().enumerate() {
                expression(item, path.clone().child(index), rows);
            }
        }
        RuleExpression::Group(inner) | RuleExpression::Not(inner) => {
            expression(inner, path.child(0), rows);
        }
    }
}
fn arguments(call: &CallTarget, count: usize, rows: &mut Vec<Row>) {
    rows.extend((0..count).map(|index| {
        Row::Argument(ArgumentTarget {
            call: call.clone(),
            index,
        })
    }));
}

/// Resolve cached addresses once at the list boundary. Components receive the
/// concrete node or argument they render, never an optional second lookup.
pub enum Resolved<'a> {
    Condition {
        path: &'a ConditionPath,
        title: &'a str,
        node: &'a RuleExpression,
    },
    Effect {
        index: EffectIndex,
        effect: &'a recite_writer_model::RuleEffect,
    },
    Argument {
        target: &'a ArgumentTarget,
        owner: &'a str,
        argument: &'a RuleArgument,
    },
}
impl Row {
    pub fn resolve<'a>(&'a self, rules: &'a ReplyRules) -> Option<Resolved<'a>> {
        match self {
            Self::Condition(path, title) => Some(Resolved::Condition {
                path,
                title,
                node: rules.condition.as_ref()?.at(path)?,
            }),
            Self::Effect(index, _) => Some(Resolved::Effect {
                index: *index,
                effect: rules.effects.get(index.index())?,
            }),
            Self::Argument(target) => {
                let owner = match &target.call {
                    CallTarget::Condition(path) => match rules.condition.as_ref()?.at(path)? {
                        RuleExpression::Call { function, .. } => function,
                        _ => return None,
                    },
                    CallTarget::Effect(index) => &rules.effects.get(index.index())?.function,
                };
                Some(Resolved::Argument {
                    target,
                    owner,
                    argument: target.get(rules)?,
                })
            }
        }
    }
}
