//! Whether branches and requirements can hold together, and what the game would answer if so.

use std::collections::{BTreeMap, BTreeSet};

use recite_core::compiled::{
    BranchArm, ChoiceIndex, CompiledConditionCall, CompiledConditionExpression, CompiledDialogue,
    CompiledMatchArm, CompiledMatchPattern, CompiledStatementKind, MatchArmIndex, StatementIndex,
};
use recite_core::schema::{ConditionReturnType, ProjectSchema, SchemaTypeDefinition};

use super::super::inventory::Place;
use super::solver::{CallId, FormulaId, Solver, Verdict};
use crate::authoring::script::conditions::{call_text, expression_text, negated_text};

/// What a game answers one condition.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PlayAnswer {
    Bool(bool),
    Variant(String),
}

pub(super) type Answered<'a> = (&'a CompiledConditionCall, PlayAnswer);

pub(super) struct Conditions<'a> {
    /// The schema the dialogue was compiled with; another one's variants prove nothing.
    schema: Option<&'a ProjectSchema>,
    solver: Solver<'a>,
    needs: Vec<Need<'a>>,
    numbers: BTreeMap<Place, NeedId>,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) struct NeedId(usize);

/// What must be true for play to pass through a place.
struct Need<'a> {
    place: Place,
    calls: Vec<CallId>,
    kind: NeedKind<'a>,
}

enum NeedKind<'a> {
    Holds {
        expression: &'a CompiledConditionExpression,
        formula: FormulaId,
        value: bool,
    },
    Variant {
        call: &'a CompiledConditionCall,
        arms: &'a [CompiledMatchArm],
        pattern: &'a CompiledMatchPattern,
    },
}

impl<'a> Conditions<'a> {
    pub(super) fn new(dialogue: &'a CompiledDialogue, schema: Option<&'a ProjectSchema>) -> Self {
        let mut conditions = Self {
            schema: schema.filter(|schema| {
                schema.canonical_fingerprint() == dialogue.header.schema_fingerprint
            }),
            solver: Solver::new(),
            needs: Vec::new(),
            numbers: BTreeMap::new(),
        };
        for (choice, row) in (0..).map(ChoiceIndex::new).zip(&dialogue.choices) {
            if let Some(requirement) = &row.availability_requirement {
                conditions.holds(requirement, [(Place::Choice(choice), true)]);
            }
        }
        for (statement, row) in (0..).map(StatementIndex::new).zip(&dialogue.statements) {
            match &row.kind {
                CompiledStatementKind::If { condition, .. } => conditions.holds(
                    condition,
                    [
                        (Place::Arm(statement, BranchArm::Then), true),
                        (Place::Arm(statement, BranchArm::Else), false),
                    ],
                ),
                CompiledStatementKind::Match { scrutinee, arms } => {
                    let first = arms.start.as_u32();
                    let rows = first as usize..first as usize + arms.len as usize;
                    let arms = &dialogue.match_arms[rows];
                    let id = conditions.solver.call(scrutinee);
                    for (index, arm) in (first..).map(MatchArmIndex::new).zip(arms) {
                        conditions.add(Need {
                            place: Place::Arm(statement, BranchArm::Match(index)),
                            calls: vec![id],
                            kind: NeedKind::Variant {
                                call: scrutinee,
                                arms,
                                pattern: &arm.pattern,
                            },
                        });
                    }
                }
                _ => {}
            }
        }
        conditions
    }

    fn holds<const N: usize>(
        &mut self,
        expression: &'a CompiledConditionExpression,
        places: [(Place, bool); N],
    ) {
        let (formula, calls) = self.solver.formula(expression);
        for (place, value) in places {
            self.add(Need {
                place,
                calls: calls.clone(),
                kind: NeedKind::Holds {
                    expression,
                    formula,
                    value,
                },
            });
        }
    }

    fn add(&mut self, need: Need<'a>) {
        self.numbers.insert(need.place, NeedId(self.needs.len()));
        self.needs.push(need);
    }

    pub(super) fn start_scene(&self) {
        self.solver.start_scene();
    }

    pub(super) fn need(&self, place: Place) -> Option<NeedId> {
        self.numbers.get(&place).copied()
    }

    pub(super) fn place(&self, need: NeedId) -> Place {
        self.needs[need.0].place
    }

    /// Whether `need` can be met once `passed` have been, all without the game's state changing
    /// between them. `passed` must be able to hold together already.
    pub(super) fn check(&self, passed: &[NeedId], need: NeedId) -> Verdict {
        let group = self.group(passed, need);
        match &self.needs[need.0].kind {
            NeedKind::Holds { .. } => self.solver.check(&self.wanted(&group)),
            NeedKind::Variant { call, .. } => match self.variant(call, &group) {
                Some(_) => Verdict::Possible,
                None => Verdict::Impossible,
            },
        }
    }

    /// The fewest of `passed` that still rule `need` out.
    pub(super) fn conflict(&self, passed: &[NeedId], need: NeedId) -> Vec<NeedId> {
        let mut conflict = self.group(passed, need);
        conflict.pop();
        let mut index = 0;
        while index < conflict.len() {
            let kept = conflict.remove(index);
            if self.check(&conflict, need) != Verdict::Impossible {
                conflict.insert(index, kept);
                index += 1;
            }
        }
        conflict
    }

    /// Answers that meet all of `needs`, for the conditions that decide it. Finds some whenever
    /// each was possible after the ones before it.
    pub(super) fn answers(&self, needs: &[NeedId]) -> Option<Vec<Answered<'a>>> {
        let mut answers = Vec::new();
        let mut left = needs.to_vec();
        while let Some(last) = left.pop() {
            let group = self.group(&left, last);
            left.retain(|need| !group.contains(need));
            if let NeedKind::Variant { call, .. } = &self.needs[last.0].kind {
                answers.push((*call, PlayAnswer::Variant(self.variant(call, &group)?)));
            } else {
                let known = self.solver.answers(&self.wanted(&group))?;
                answers.extend(
                    known
                        .into_iter()
                        .map(|(call, value)| (call, PlayAnswer::Bool(value))),
                );
            }
        }
        Some(answers)
    }

    /// `need`, after those of `passed` whose answers bear on it, directly or through others.
    fn group(&self, passed: &[NeedId], need: NeedId) -> Vec<NeedId> {
        let kind = std::mem::discriminant(&self.needs[need.0].kind);
        let mut calls = self.needs[need.0].calls.clone();
        let mut group = BTreeSet::new();
        loop {
            let known = group.len();
            for (index, other) in passed.iter().enumerate() {
                let other = &self.needs[other.0];
                if std::mem::discriminant(&other.kind) == kind
                    && other.calls.iter().any(|call| calls.contains(call))
                    && group.insert(index)
                {
                    calls.extend(&other.calls);
                }
            }
            if group.len() == known {
                break;
            }
        }
        group
            .into_iter()
            .map(|index| passed[index])
            .chain([need])
            .collect()
    }

    fn wanted(&self, needs: &[NeedId]) -> Vec<(FormulaId, bool)> {
        needs
            .iter()
            .filter_map(|need| match self.needs[need.0].kind {
                NeedKind::Holds { formula, value, .. } => Some((formula, value)),
                NeedKind::Variant { .. } => None,
            })
            .collect()
    }

    /// The condition that must hold at `place`, as an author would write it.
    pub(super) fn text(&self, place: Place) -> Option<String> {
        match &self.needs[self.need(place)?.0].kind {
            NeedKind::Holds {
                expression, value, ..
            } => Some(if *value {
                expression_text(expression)
            } else {
                negated_text(expression)
            }),
            NeedKind::Variant {
                call,
                arms,
                pattern,
            } => {
                let call = call_text(&call.function, &call.args);
                match pattern {
                    CompiledMatchPattern::Variant(variant) => Some(format!("{call} = {variant}")),
                    CompiledMatchPattern::Wildcard => {
                        let others = named(arms).collect::<Vec<_>>();
                        (!others.is_empty()).then(|| format!("{call} != {}", others.join(", ")))
                    }
                }
            }
        }
    }

    /// The function whose variants the schema lists in full, for a `:case _` they leave empty.
    pub(super) fn exhausted(&self, place: Place) -> Option<&'a str> {
        match &self.needs[self.need(place)?.0].kind {
            NeedKind::Variant {
                call,
                pattern: CompiledMatchPattern::Wildcard,
                ..
            } if self.variants(call).is_some() => Some(&call.function),
            _ => None,
        }
    }

    /// A variant of `call` that takes every arm that `needs`, all about `call`, pass through.
    fn variant(&self, call: &CompiledConditionCall, needs: &[NeedId]) -> Option<String> {
        let taken = needs
            .iter()
            .filter_map(|need| match self.needs[need.0].kind {
                NeedKind::Variant { arms, pattern, .. } => Some((arms, pattern)),
                NeedKind::Holds { .. } => None,
            })
            .collect::<Vec<_>>();
        let fits = |variant: &str| {
            taken.iter().all(|(arms, pattern)| match pattern {
                CompiledMatchPattern::Variant(name) => name == variant,
                CompiledMatchPattern::Wildcard => named(arms).all(|name| name != variant),
            })
        };
        let chosen = taken.iter().find_map(|(_, pattern)| match pattern {
            CompiledMatchPattern::Variant(name) => Some(name),
            CompiledMatchPattern::Wildcard => None,
        });
        if let Some(chosen) = chosen {
            return fits(chosen).then(|| chosen.clone());
        }
        match self.variants(call) {
            Some(variants) => variants.iter().find(|variant| fits(variant)).cloned(),
            None => std::iter::once("other".to_owned())
                .chain((2..).map(|number| format!("other_{number}")))
                .find(|variant| fits(variant)),
        }
    }

    fn variants(&self, call: &CompiledConditionCall) -> Option<&'a BTreeSet<String>> {
        let schema = self.schema?;
        let ConditionReturnType::Enum(name) = &schema.conditions.get(&call.function)?.returns
        else {
            return None;
        };
        let SchemaTypeDefinition::Enum(definition) = schema.types.get(name)?;
        Some(&definition.values)
    }
}

fn named(arms: &[CompiledMatchArm]) -> impl Iterator<Item = &str> {
    arms.iter().filter_map(|arm| match &arm.pattern {
        CompiledMatchPattern::Variant(variant) => Some(variant.as_str()),
        CompiledMatchPattern::Wildcard => None,
    })
}
