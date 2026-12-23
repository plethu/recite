//! Structural condition edits shared by native presentation adapters.
use super::{ReplyRules, RuleExpression};

/// Where a condition sits in its rule: the child taken at each level from the root.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ConditionPath(Vec<usize>);

impl ConditionPath {
    pub const ROOT: Self = Self(Vec::new());

    #[must_use]
    pub fn child(mut self, index: usize) -> Self {
        self.0.push(index);
        self
    }
}

/// An effect, by its place in its reply's delivery order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EffectIndex(usize);

impl EffectIndex {
    #[must_use]
    pub const fn new(index: usize) -> Self {
        Self(index)
    }

    #[must_use]
    pub const fn index(self) -> usize {
        self.0
    }
}

impl RuleExpression {
    pub fn at(&self, path: &ConditionPath) -> Option<&Self> {
        self.descendant(&path.0)
    }
    pub fn at_mut(&mut self, path: &ConditionPath) -> Option<&mut Self> {
        self.descendant_mut(&path.0)
    }
    pub fn remove_at(self, path: &ConditionPath) -> Option<Self> {
        self.without(&path.0)
    }
    fn descendant(&self, path: &[usize]) -> Option<&Self> {
        let Some((first, rest)) = path.split_first() else {
            return Some(self);
        };
        match self {
            Self::All(items) | Self::Any(items) => items.get(*first)?.descendant(rest),
            Self::Not(inner) | Self::Group(inner) if *first == 0 => inner.descendant(rest),
            _ => None,
        }
    }
    fn descendant_mut(&mut self, path: &[usize]) -> Option<&mut Self> {
        let Some((first, rest)) = path.split_first() else {
            return Some(self);
        };
        match self {
            Self::All(items) | Self::Any(items) => items.get_mut(*first)?.descendant_mut(rest),
            Self::Not(inner) | Self::Group(inner) if *first == 0 => inner.descendant_mut(rest),
            _ => None,
        }
    }
    fn without(mut self, path: &[usize]) -> Option<Self> {
        let (index, rest) = path.split_first()?;
        match &mut self {
            Self::All(items) | Self::Any(items) if *index < items.len() => {
                let child = items.remove(*index);
                if let Some(child) = child.without(rest) {
                    items.insert(*index, child);
                }
                if items.is_empty() {
                    return None;
                }
            }
            Self::Group(inner) | Self::Not(inner) if *index == 0 => {
                **inner = inner.as_ref().clone().without(rest)?;
            }
            _ => {}
        }
        Some(self)
    }
}
impl ReplyRules {
    /// Stale picker indices or paths leave the current condition unchanged.
    pub fn add_condition(&mut self, index: usize, path: Option<&ConditionPath>) {
        let Some(condition) = self.available_conditions.get(index).cloned() else {
            return;
        };
        if let Some(path) = path {
            if let Some(root) = &mut self.condition
                && let Some(RuleExpression::All(items) | RuleExpression::Any(items)) =
                    root.at_mut(path)
            {
                items.push(condition);
            }
            return;
        }
        self.condition = Some(match self.condition.take() {
            None => condition,
            Some(RuleExpression::All(mut items)) => {
                items.push(condition);
                RuleExpression::All(items)
            }
            Some(existing) => RuleExpression::All(vec![existing, condition]),
        });
    }
    pub fn add_effect(&mut self, index: usize) {
        if self.effect_order_editable
            && let Some(effect) = self.available_effects.get(index)
        {
            self.effects.push(effect.clone());
        }
    }
}
