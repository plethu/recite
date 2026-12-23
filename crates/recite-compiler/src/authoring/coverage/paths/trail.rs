//! The ways play can go after one event.

use std::collections::BTreeSet;

use recite_core::compiled::ChoiceIndex;

use super::super::inventory::Place;
use super::conditions::NeedId;
use super::layout::Point;

/// How many statements are followed between two events before the walk stops telling apart the
/// ways of reaching each. It then takes every branch that could hold on its own, so it can call
/// something reachable that isn't, and never the reverse.
const EXACT_STEPS: usize = 256;

/// A place passed since an event, pointing at the one before so that ways share a start.
pub(super) struct Step {
    pub(super) place: Place,
    pub(super) need: Option<NeedId>,
    pub(super) before_index: Option<usize>,
}

pub(super) fn back(steps: &[Step], last_index: Option<usize>) -> impl Iterator<Item = &Step> {
    std::iter::successors(last_index.map(|index| &steps[index]), |step| {
        step.before_index.map(|index| &steps[index])
    })
}

/// Play partway between two events.
#[derive(Clone, Copy)]
pub(super) struct Way {
    pub(super) at: Point,
    /// The last of the places passed so far, in the walk's trail.
    pub(super) last_index: Option<usize>,
    /// Whether some state of the game is known to come this way.
    pub(super) certain: bool,
}

/// The ways on from one event.
pub(super) struct Trail {
    pub(super) from: Point,
    pub(super) steps: Vec<Step>,
    pub(super) ways: Vec<Way>,
    pub(super) statement_count: usize,
    pub(super) legs: usize,
    /// The choices that a leg takes.
    pub(super) taken: BTreeSet<ChoiceIndex>,
}

impl Trail {
    pub(super) fn exact(&self) -> bool {
        self.statement_count <= EXACT_STEPS
    }

    pub(super) fn pass(&mut self, place: Place, need: Option<NeedId>, way: Way) -> Way {
        if !self.exact() {
            return way;
        }
        self.steps.push(Step {
            place,
            need,
            before_index: way.last_index,
        });
        Way {
            last_index: Some(self.steps.len() - 1),
            ..way
        }
    }

    pub(super) fn places(&self, way: Way) -> Vec<Place> {
        let mut places = back(&self.steps, way.last_index)
            .map(|step| step.place)
            .collect::<Vec<_>>();
        places.reverse();
        places
    }

    /// What the ways told apart so far have needed; nothing once they no longer are.
    pub(super) fn needs(&self, way: Way) -> Vec<NeedId> {
        if !self.exact() {
            return Vec::new();
        }
        let mut needs = back(&self.steps, way.last_index)
            .filter_map(|step| step.need)
            .collect::<Vec<_>>();
        needs.reverse();
        needs
    }
}
