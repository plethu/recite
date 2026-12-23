//! Edits stage atomically through the shared Workbench owner.
use super::*;
impl Writer {
    pub(super) fn stage_rules(&mut self, structural: bool, edit: impl FnOnce(&mut ReplyRules)) {
        if !self.rules_editable() {
            self.status =
                "Finish the current action, then refresh reply controls if needed.".into();
            return;
        }
        let Some(reply) = &mut self.rules else { return };
        let rules = &mut reply.projection;
        self.status = match self
            .session
            .edit(|model| model.stage_reply_rules(rules, edit))
        {
            Ok(()) => {
                if structural {
                    reply.controls.revision.advance();
                    reply.controls.rows = rows::project(rules);
                    reply.controls.expanded = None;
                }
                match rules.validate_draft(self.session.model().document()) {
                    Ok(_) => "Reply draft updated. Apply or Save when ready.".into(),
                    Err(error) => format!("Reply draft kept · {error}"),
                }
            }
            Err(error) => error.to_string(),
        };
    }
    pub fn edit_rule_argument(&mut self, target: ArgumentTarget, value: String) {
        self.stage_rules(false, move |rules| {
            if let Some(argument) = target.get_mut(rules) {
                argument.value = value;
            }
        });
    }
    pub fn remove_condition(&mut self, path: &ConditionPath) {
        self.stage_rules(true, |rules| {
            rules.condition = rules.condition.take().and_then(|root| root.remove_at(path));
        });
    }
    pub fn group_condition(&mut self, path: &ConditionPath, grouping: Grouping) {
        self.stage_rules(true, |rules| {
            if let Some(node) = rules.condition.as_mut().and_then(|root| root.at_mut(path)) {
                let old = node.clone();
                *node = match grouping {
                    Grouping::All => match old {
                        RuleExpression::Any(items) => RuleExpression::All(items),
                        old => RuleExpression::All(vec![old]),
                    },
                    Grouping::Any => match old {
                        RuleExpression::All(items) => RuleExpression::Any(items),
                        old => RuleExpression::Any(vec![old]),
                    },
                    Grouping::Not => match old {
                        RuleExpression::Not(inner) => *inner,
                        old => RuleExpression::Not(Box::new(old)),
                    },
                };
            }
        });
    }
    pub fn remove_effect(&mut self, index: EffectIndex) {
        let index = index.index();
        self.stage_rules(true, |rules| {
            if rules.effect_order_editable && index < rules.effects.len() {
                rules.effects.remove(index);
            }
        });
    }
    pub fn move_effect(&mut self, index: EffectIndex, forward: bool) {
        let index = index.index();
        self.stage_rules(true, |rules| {
            let next = if forward {
                index.checked_add(1)
            } else {
                index.checked_sub(1)
            };
            if rules.effect_order_editable
                && index < rules.effects.len()
                && let Some(next) = next.filter(|next| *next < rules.effects.len())
            {
                rules.effects.swap(index, next);
            }
        });
    }
    pub fn effect_mode(&mut self, index: EffectIndex, mode: EffectMode) {
        self.stage_rules(false, |rules| {
            if let Some(effect) = rules.effects.get_mut(index.index())
                && effect.allowed_modes.contains(&mode)
            {
                effect.mode = mode;
            }
        });
    }
}
