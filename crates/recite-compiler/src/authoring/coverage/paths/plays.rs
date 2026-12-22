//! Plays of a scene that between them go everywhere asked for.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use recite_core::ChoiceId;
use recite_core::compiled::CompiledConditionCall;

use super::super::CoverageUnit;
use super::super::inventory::Place;
use super::ScenePaths;
use super::conditions::PlayAnswer;
use super::layout::Point;
use super::walk::{Leg, Walked};

/// A play from the start of a scene to its end.
#[derive(Clone, Debug, PartialEq)]
pub struct ScenePlay<'a> {
    /// What it reaches that was asked for and that no play before it does, in play order.
    pub reaches: Vec<CoverageUnit>,
    /// One for each event: a line, a prompt, an effect the game is told of at once, or the end.
    pub legs: Vec<PlayLeg<'a>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlayLeg<'a> {
    /// What the game answers on the way to the event. Any other condition may be answered either
    /// way.
    pub answers: Vec<(&'a CompiledConditionCall, PlayAnswer)>,
    /// The choice to take when the event is a prompt.
    pub choice: Option<ChoiceId>,
}

impl<'a> ScenePaths<'_, 'a> {
    /// Plays that between them reach each of `units` that some play can reach and then end, worked
    /// out one at a time. Each goes on for as long as there's a way to another.
    pub fn plays<'u>(
        &self,
        units: impl IntoIterator<Item = &'u CoverageUnit>,
    ) -> impl Iterator<Item = ScenePlay<'a>> {
        let planner = Planner::new(self);
        let mut wanted = units
            .into_iter()
            .filter_map(|unit| self.whole.units.get(unit))
            .map(|index| self.whole.items[*index].place)
            .collect::<BTreeSet<_>>();
        std::iter::from_fn(move || {
            let legs = planner.play(&wanted)?;
            self.play(&legs, &mut wanted)
        })
    }

    /// The play that goes by `legs`, which takes what it reaches out of `wanted`.
    fn play(&self, legs: &[&Leg], wanted: &mut BTreeSet<Place>) -> Option<ScenePlay<'a>> {
        let mut reached = Vec::new();
        let mut take = |place: Place| {
            if wanted.remove(&place) {
                reached.push(place);
            }
        };
        take(Place::Block(self.entry));
        let legs = legs
            .iter()
            .map(|leg| {
                let mut places = self.walked.places(leg).collect::<Vec<_>>();
                places.reverse();
                places.iter().copied().for_each(&mut take);
                self.leg(&places)
            })
            .collect::<Option<Vec<_>>>()?;
        Some(ScenePlay {
            reaches: reached
                .iter()
                .filter_map(|place| self.whole.item(*place))
                .map(|item| item.unit.clone())
                .collect(),
            legs,
        })
    }

    fn leg(&self, places: &[Place]) -> Option<PlayLeg<'a>> {
        let needs = places
            .iter()
            .filter_map(|place| self.whole.conditions.need(*place))
            .collect::<Vec<_>>();
        Some(PlayLeg {
            answers: self.whole.conditions.answers(&needs)?,
            choice: places.iter().find_map(|place| match place {
                Place::Choice(choice) => Some(
                    self.whole.dialogue.choices[choice.as_u32() as usize]
                        .id
                        .clone(),
                ),
                _ => None,
            }),
        })
    }
}

struct Planner<'p> {
    walked: &'p Walked,
    entry: Place,
    start: Point,
    /// The legs from each point that can go on to the end, those that end soonest first.
    onward: BTreeMap<Point, Vec<&'p Leg>>,
}

impl<'p> Planner<'p> {
    fn new(paths: &'p ScenePaths<'_, '_>) -> Self {
        let mut arriving = BTreeMap::<_, Vec<_>>::new();
        for leg in &paths.walked.legs {
            arriving.entry(leg.to).or_default().push(leg);
        }
        let mut onward = BTreeMap::<_, Vec<_>>::new();
        let mut pending = VecDeque::from([Point::End]);
        while let Some(to) = pending.pop_front() {
            for leg in arriving.remove(&to).unwrap_or_default() {
                pending.push_back(leg.from);
                onward.entry(leg.from).or_default().push(leg);
            }
        }
        Self {
            walked: &paths.walked,
            entry: Place::Block(paths.entry),
            start: paths.start,
            onward,
        }
    }

    /// The next play that passes anything `wanted`.
    fn play(&self, wanted: &BTreeSet<Place>) -> Option<Vec<&'p Leg>> {
        let mut wanted = wanted.clone();
        let mut legs = Vec::new();
        let mut at = self.start;
        while let Some(way) = self.nearest(at, &wanted) {
            for leg in way {
                for place in self.walked.places(leg) {
                    wanted.remove(&place);
                }
                legs.push(leg);
                at = leg.to;
            }
        }
        if legs.is_empty() && !wanted.contains(&self.entry) {
            return None;
        }
        while at != Point::End {
            let leg = self.onward.get(&at)?.first()?;
            legs.push(leg);
            at = leg.to;
        }
        Some(legs)
    }

    /// The shortest way from `at` that passes something `wanted`.
    fn nearest(&self, at: Point, wanted: &BTreeSet<Place>) -> Option<Vec<&'p Leg>> {
        if wanted.is_empty() {
            return None;
        }
        let mut arrived = BTreeMap::<Point, &Leg>::new();
        let mut pending = VecDeque::from([at]);
        while let Some(point) = pending.pop_front() {
            let legs = self.onward.get(&point).map_or(&[][..], Vec::as_slice);
            // The play goes on for as long as it can, by the leg that skips least.
            let found = legs
                .iter()
                .rev()
                .map(|leg| {
                    let (mut gained, mut passed) = (0_usize, 0_usize);
                    for place in self.walked.places(leg) {
                        gained += usize::from(wanted.contains(&place));
                        passed += 1;
                    }
                    (*leg, gained, passed)
                })
                .filter(|(_, gained, _)| *gained > 0)
                .min_by_key(|(leg, gained, passed)| {
                    (leg.to == Point::End, Reverse(*gained), *passed)
                });
            if let Some((leg, ..)) = found {
                let mut way = vec![leg];
                let mut from = leg.from;
                while let Some(before) = arrived.get(&from) {
                    way.push(before);
                    from = before.from;
                }
                way.reverse();
                return Some(way);
            }
            for leg in legs {
                if leg.to != at && !arrived.contains_key(&leg.to) {
                    arrived.insert(leg.to, leg);
                    pending.push_back(leg.to);
                }
            }
        }
        None
    }
}
