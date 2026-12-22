//! Whether true-or-false conditions can hold together.

use std::cell::Cell;
use std::collections::BTreeMap;

use recite_core::compiled::{CompiledConditionCall, CompiledConditionExpression};

use crate::authoring::script::conditions::call_text;

/// How many parts of conditions one search looks at before it gives up.
const SEARCH_LIMIT: usize = 20_000;
/// The same for every search in a scene together.
const SCENE_LIMIT: usize = 20_000_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Verdict {
    Possible,
    Impossible,
    /// The search gave up, so nothing is proved either way.
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) struct CallId(usize);

#[derive(Clone, Copy, Debug)]
pub(super) struct FormulaId(usize);

enum Formula {
    Call(CallId),
    Not(Box<Self>),
    /// Any one part with the value `decisive` gives the whole that value.
    Join {
        parts: Vec<Self>,
        decisive: bool,
    },
}

/// The conditions of a scene, with each distinct call numbered.
pub(super) struct Solver<'a> {
    calls: Vec<&'a CompiledConditionCall>,
    numbers: BTreeMap<String, Vec<CallId>>,
    formulas: Vec<Formula>,
    left: Cell<usize>,
}

impl<'a> Solver<'a> {
    pub(super) fn new() -> Self {
        Self {
            calls: Vec::new(),
            numbers: BTreeMap::new(),
            formulas: Vec::new(),
            left: Cell::new(SCENE_LIMIT),
        }
    }

    /// Gives the next scene its whole allowance.
    pub(super) fn start_scene(&self) {
        self.left.set(SCENE_LIMIT);
    }

    pub(super) fn call(&mut self, call: &'a CompiledConditionCall) -> CallId {
        // Text tells `0.0` from `-0.0`, and equality tells `1` from `1.0`.
        let same_text = self
            .numbers
            .entry(call_text(&call.function, &call.args))
            .or_default();
        if let Some(known) = same_text.iter().find(|id| self.calls[id.0] == call) {
            return *known;
        }
        let id = CallId(self.calls.len());
        self.calls.push(call);
        same_text.push(id);
        id
    }

    /// Adds `expression`, and gives the calls in it.
    pub(super) fn formula(
        &mut self,
        expression: &'a CompiledConditionExpression,
    ) -> (FormulaId, Vec<CallId>) {
        let mut calls = Vec::new();
        let formula = self.build(expression, &mut calls);
        calls.sort_unstable();
        calls.dedup();
        self.formulas.push(formula);
        (FormulaId(self.formulas.len() - 1), calls)
    }

    fn build(
        &mut self,
        expression: &'a CompiledConditionExpression,
        calls: &mut Vec<CallId>,
    ) -> Formula {
        let mut join = |operands: &'a [CompiledConditionExpression], decisive| Formula::Join {
            parts: operands
                .iter()
                .map(|operand| self.build(operand, calls))
                .collect(),
            decisive,
        };
        match expression {
            CompiledConditionExpression::And(operands) => join(operands, false),
            CompiledConditionExpression::Or(operands) => join(operands, true),
            CompiledConditionExpression::Not(operand) => {
                Formula::Not(Box::new(self.build(operand, calls)))
            }
            CompiledConditionExpression::Call(call) => {
                let id = self.call(call);
                calls.push(id);
                Formula::Call(id)
            }
        }
    }

    /// Whether every formula can have the value it's paired with.
    pub(super) fn check(&self, wanted: &[(FormulaId, bool)]) -> Verdict {
        let left = self.left.get();
        let mut search = Search::new(self, wanted, SEARCH_LIMIT.min(left));
        let verdict = search.run();
        self.left.set(left.saturating_sub(search.looked));
        verdict
    }

    /// Calls that give every formula the value it's paired with. Finds some whenever
    /// [`Self::check`] calls the same formulas possible.
    pub(super) fn answers(
        &self,
        wanted: &[(FormulaId, bool)],
    ) -> Option<Vec<(&'a CompiledConditionCall, bool)>> {
        let mut search = Search::new(self, wanted, SEARCH_LIMIT);
        (search.run() == Verdict::Possible).then(|| {
            search
                .order
                .iter()
                .map(|id| (self.calls[id.0], search.known[id]))
                .collect()
        })
    }
}

struct Conflict;

struct Search<'s> {
    wanted: Vec<(&'s Formula, bool)>,
    known: BTreeMap<CallId, bool>,
    order: Vec<CallId>,
    looked: usize,
    limit: usize,
}

impl<'s> Search<'s> {
    fn new(solver: &'s Solver<'_>, wanted: &[(FormulaId, bool)], limit: usize) -> Self {
        Self {
            wanted: wanted
                .iter()
                .map(|(id, value)| (&solver.formulas[id.0], *value))
                .collect(),
            known: BTreeMap::new(),
            order: Vec::new(),
            looked: 0,
            limit,
        }
    }

    /// Extends what's known until every wanted formula has its value, trying `false` first.
    fn run(&mut self) -> Verdict {
        let call = loop {
            let before = self.order.len();
            let mut open = None;
            for index in 0..self.wanted.len() {
                if self.looked >= self.limit {
                    return Verdict::Unknown;
                }
                let (formula, value) = self.wanted[index];
                match self.force(formula, value) {
                    Ok(call) => open = open.or(call),
                    Err(Conflict) => return Verdict::Impossible,
                }
            }
            let Some(call) = open else {
                return Verdict::Possible;
            };
            if self.order.len() == before {
                break call;
            }
        };
        let before = self.order.len();
        let mut verdict = Verdict::Impossible;
        for value in [false, true] {
            self.learn(call, value);
            match self.run() {
                Verdict::Possible => return Verdict::Possible,
                Verdict::Unknown => verdict = Verdict::Unknown,
                Verdict::Impossible => {}
            }
            for call in self.order.drain(before..) {
                self.known.remove(&call);
            }
        }
        verdict
    }

    fn learn(&mut self, call: CallId, value: bool) {
        self.known.insert(call, value);
        self.order.push(call);
    }

    /// Learns what `formula` having `value` settles. Gives a call to try when that isn't enough.
    fn force(&mut self, formula: &'s Formula, value: bool) -> Result<Option<CallId>, Conflict> {
        self.looked += 1;
        match formula {
            Formula::Call(call) => match self.known.get(call) {
                Some(known) if *known == value => Ok(None),
                Some(_) => Err(Conflict),
                None => {
                    self.learn(*call, value);
                    Ok(None)
                }
            },
            Formula::Not(part) => self.force(part, !value),
            Formula::Join { parts, decisive } if value != *decisive => {
                let mut open = None;
                for part in parts {
                    open = open.or(self.force(part, value)?);
                }
                Ok(open)
            }
            Formula::Join { parts, decisive } => {
                let mut open = None;
                for part in parts {
                    match self.evaluate(part) {
                        Ok(found) if found == *decisive => return Ok(None),
                        Ok(_) => {}
                        Err(call) if open.is_none() => open = Some((part, call, true)),
                        Err(_) => open = open.map(|(part, call, _)| (part, call, false)),
                    }
                }
                match open {
                    None => Err(Conflict),
                    Some((part, _, true)) => self.force(part, value),
                    Some((_, call, false)) => Ok(Some(call)),
                }
            }
        }
    }

    /// The formula's value, or a call it still depends on.
    fn evaluate(&mut self, formula: &Formula) -> Result<bool, CallId> {
        self.looked += 1;
        match formula {
            Formula::Call(call) => self.known.get(call).copied().ok_or(*call),
            Formula::Not(part) => self.evaluate(part).map(|value| !value),
            Formula::Join { parts, decisive } => {
                let mut open = None;
                for part in parts {
                    match self.evaluate(part) {
                        Ok(value) if value == *decisive => return Ok(value),
                        Ok(_) => {}
                        Err(call) => open = open.or(Some(call)),
                    }
                }
                open.map_or(Ok(!decisive), Err)
            }
        }
    }
}
