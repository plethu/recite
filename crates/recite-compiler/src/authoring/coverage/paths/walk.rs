//! Follows every way through a scene from one event to the next.
//!
//! The game's state can only change while the game is handling an event, and conditions only read
//! it, so between two events a condition keeps its answer. Across an event it may change.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use recite_core::ast::EffectMode;
use recite_core::compiled::{
    BlockIndex, BranchArm, ChoiceIndex, CompiledDialogue, CompiledDivertTarget,
    CompiledStatementKind, MatchArmIndex, StatementIndex,
};

use super::super::inventory::Place;
use super::conditions::Conditions;
use super::layout::{Layout, Point, enter};
use super::solver::Verdict;
use super::trail::{Step, Trail, Way, back};

/// How many legs are kept from one event before a prompt only adds those that show something new.
const FULL_LEGS: usize = 1_024;

/// A trail, by its place among those a walk keeps.
#[derive(Clone, Copy)]
struct TrailId(usize);

/// One way from an event, or the start, to the next, that some state of the game is known to take.
pub(super) struct Leg {
    pub(super) from: Point,
    pub(super) to: Point,
    trail: TrailId,
    last_index: Option<usize>,
}

/// A way round to the same block without an event, which some state of the game is known to take
/// and which play then never leaves.
pub(super) struct SilentLoop {
    from: Point,
    pub(super) block: BlockIndex,
    pub(super) places: Vec<Place>,
}

/// What a walk through a scene found.
#[derive(Default)]
pub(super) struct Walked {
    pub(super) legs: Vec<Leg>,
    pub(super) reached: BTreeSet<Place>,
    /// Places play came to but could never pass, with what it had passed that ruled them out.
    pub(super) blocked: BTreeMap<Place, BTreeSet<Place>>,
    /// The blocks each block leads to; none for the end of the scene.
    pub(super) exits: BTreeSet<(BlockIndex, Option<BlockIndex>)>,
    pub(super) loops: Vec<SilentLoop>,
    /// Blocks that some play is known to enter. The rest of those reached only might be.
    pub(super) entered: BTreeSet<BlockIndex>,
    trails: Vec<Vec<Step>>,
}

impl Walked {
    /// What `leg` passes, last first.
    pub(super) fn places(&self, leg: &Leg) -> impl Iterator<Item = Place> {
        back(&self.trails[leg.trail.0], leg.last_index).map(|step| step.place)
    }
}

struct Walk<'a> {
    dialogue: &'a CompiledDialogue,
    conditions: &'a Conditions<'a>,
    layout: &'a Layout,
    found: Walked,
    /// Where an event has left play.
    arrivals: Vec<Point>,
    /// The statements followed without telling apart the ways of reaching them. What follows is
    /// the same from wherever play came.
    merged: BTreeSet<StatementIndex>,
    /// The blocks that ways known to be open enter, with the event each comes from.
    entries: Vec<(Point, BlockIndex)>,
}

/// Walks the scene that starts at `entry`, and gives the point it starts from.
pub(super) fn walk(
    dialogue: &CompiledDialogue,
    conditions: &Conditions<'_>,
    layout: &Layout,
    entry: BlockIndex,
) -> (Point, Walked) {
    conditions.start_scene();
    let mut walk = Walk {
        dialogue,
        conditions,
        layout,
        found: Walked::default(),
        arrivals: Vec::new(),
        merged: BTreeSet::new(),
        entries: Vec::new(),
    };
    let start = walk.enter_block(entry);
    let mut seen = BTreeSet::from([start]);
    let mut pending = VecDeque::from([start]);
    while let Some(from) = pending.pop_front() {
        walk.follow(from);
        for to in std::mem::take(&mut walk.arrivals) {
            if to != Point::End && seen.insert(to) {
                pending.push_back(to);
            }
        }
    }
    let Walked {
        reached, blocked, ..
    } = &mut walk.found;
    blocked.retain(|place, _| !reached.contains(place));
    walk.keep_what_starts(entry, start);
    (start, walk.found)
}

impl Walk<'_> {
    /// The first statement of `block`. An empty block leads straight to the end.
    fn enter_block(&mut self, block: BlockIndex) -> Point {
        self.found.reached.insert(Place::Block(block));
        let start = enter(
            self.dialogue.blocks[block.as_u32() as usize].statements,
            Point::End,
        );
        self.runs_on(block, start);
        start
    }

    /// Records that `block` can end the scene when nothing in it follows.
    fn runs_on(&mut self, block: BlockIndex, next: Point) {
        if next == Point::End {
            self.found.exits.insert((block, None));
        }
    }

    /// Drops legs and loops that start where play may never be.
    fn keep_what_starts(&mut self, entry: BlockIndex, start: Point) {
        let mut onward = BTreeMap::<_, Vec<_>>::new();
        for leg in &self.found.legs {
            onward.entry(leg.from).or_default().push(leg.to);
        }
        let mut visited = BTreeSet::from([start]);
        let mut pending = vec![start];
        while let Some(from) = pending.pop() {
            for to in onward.remove(&from).unwrap_or_default() {
                if visited.insert(to) {
                    pending.push(to);
                }
            }
        }
        let Walked {
            legs,
            loops,
            entered,
            ..
        } = &mut self.found;
        legs.retain(|leg| visited.contains(&leg.from));
        loops.retain(|found| visited.contains(&found.from));
        entered.insert(entry);
        entered.extend(
            self.entries
                .iter()
                .filter(|(from, _)| visited.contains(from))
                .map(|(_, block)| *block),
        );
    }

    fn follow(&mut self, from: Point) {
        let mut trail = Trail {
            from,
            steps: Vec::new(),
            ways: vec![Way {
                at: from,
                last_index: None,
                certain: true,
            }],
            statement_count: 0,
            legs: 0,
            taken: BTreeSet::new(),
        };
        while let Some(way) = trail.ways.pop() {
            let Point::Statement(statement) = way.at else {
                self.arrive(&mut trail, way, Point::End);
                continue;
            };
            trail.statement_count += 1;
            if trail.exact() || self.merged.insert(statement) {
                self.statement(&mut trail, statement, way);
            }
        }
        self.found.trails.push(trail.steps);
    }

    fn statement(&mut self, trail: &mut Trail, statement: StatementIndex, way: Way) {
        let dialogue = self.dialogue;
        let way = trail.pass(Place::Statement(statement), None, way);
        self.found.reached.insert(Place::Statement(statement));
        let after = self.layout.after(statement);
        let block = self.layout.block(statement);
        match &dialogue.statements[statement.as_u32() as usize].kind {
            CompiledStatementKind::Line(_) => {
                self.runs_on(block, after);
                self.arrive(trail, way, after);
            }
            CompiledStatementKind::Effect(effect) => {
                self.runs_on(block, after);
                match dialogue.effects[effect.as_u32() as usize].mode {
                    EffectMode::Deferred => trail.ways.push(Way { at: after, ..way }),
                    EffectMode::Immediate | EffectMode::Blocking => {
                        self.arrive(trail, way, after);
                    }
                }
            }
            CompiledStatementKind::End
            | CompiledStatementKind::Divert(CompiledDivertTarget::End) => {
                self.found.exits.insert((block, None));
                self.arrive(trail, way, Point::End);
            }
            CompiledStatementKind::Divert(CompiledDivertTarget::Block(target)) => {
                self.found.exits.insert((block, Some(*target)));
                self.divert(trail, way, *target);
            }
            CompiledStatementKind::Prompt { choices, .. } => {
                let first = choices.start.as_u32();
                let mut shown = false;
                for choice in first..first + choices.len {
                    let choice = ChoiceIndex::new(choice);
                    if trail.legs < FULL_LEGS || !shown || !trail.taken.contains(&choice) {
                        shown |= self.choice(trail, way, block, choice);
                    }
                }
            }
            CompiledStatementKind::If {
                then_statements,
                else_statements,
                ..
            } => {
                for (arm, range) in [
                    (BranchArm::Else, else_statements),
                    (BranchArm::Then, then_statements),
                ] {
                    self.branch(trail, way, statement, arm, enter(*range, after));
                }
            }
            CompiledStatementKind::Match { arms, .. } => {
                let first = arms.start.as_u32();
                for arm in (first..first + arms.len).rev() {
                    let range = dialogue.match_arms[arm as usize].statements;
                    let arm = BranchArm::Match(MatchArmIndex::new(arm));
                    self.branch(trail, way, statement, arm, enter(range, after));
                }
            }
        }
    }

    fn divert(&mut self, trail: &mut Trail, way: Way, target: BlockIndex) {
        let start = self.enter_block(target);
        if trail.exact() {
            let mut passed = trail.places(way);
            let entered = passed
                .iter()
                .rposition(|place| *place == Place::Block(target))
                .or((start == trail.from).then_some(0));
            if let Some(entered) = entered {
                if way.certain {
                    self.found.loops.push(SilentLoop {
                        from: trail.from,
                        block: target,
                        places: passed.split_off(entered),
                    });
                }
                return;
            }
        }
        let way = self.enter(trail, way, target);
        trail.ways.push(Way { at: start, ..way });
    }

    fn enter(&mut self, trail: &mut Trail, way: Way, block: BlockIndex) -> Way {
        if way.certain && trail.exact() {
            self.entries.push((trail.from, block));
        }
        trail.pass(Place::Block(block), None, way)
    }

    fn branch(
        &mut self,
        trail: &mut Trail,
        way: Way,
        statement: StatementIndex,
        arm: BranchArm,
        at: Point,
    ) {
        let place = Place::Arm(statement, arm);
        let Some(need) = self.conditions.need(place) else {
            return;
        };
        let passed = trail.needs(way);
        let verdict = self.conditions.check(&passed, need);
        if verdict == Verdict::Impossible {
            if !self.found.reached.contains(&place) {
                let conflict = self.conditions.conflict(&passed, need);
                self.found.blocked.entry(place).or_default().extend(
                    conflict
                        .into_iter()
                        .map(|other| self.conditions.place(other)),
                );
            }
            return;
        }
        self.runs_on(self.layout.block(statement), at);
        self.found.reached.insert(place);
        let way = trail.pass(place, Some(need), way);
        trail.ways.push(Way {
            at,
            certain: way.certain && trail.exact() && verdict == Verdict::Possible,
            ..way
        });
    }

    /// Whether some state of the game is known to come this way and take `choice`.
    fn choice(
        &mut self,
        trail: &mut Trail,
        way: Way,
        block: BlockIndex,
        choice: ChoiceIndex,
    ) -> bool {
        let place = Place::Choice(choice);
        let need = self.conditions.need(place);
        // The game can ask for a waiting prompt's choices to be checked again after its state
        // changes, so only the requirement itself can rule a choice out.
        if need.is_some_and(|need| self.conditions.check(&[], need) == Verdict::Impossible) {
            self.found.blocked.entry(place).or_default();
            return false;
        }
        self.found.reached.insert(place);
        let offered = need
            .is_none_or(|need| self.conditions.check(&trail.needs(way), need) == Verdict::Possible);
        let mut way = trail.pass(place, need, way);
        way.certain &= offered;
        let to = match self.dialogue.choices[choice.as_u32() as usize].target {
            CompiledDivertTarget::End => {
                self.found.exits.insert((block, None));
                Point::End
            }
            CompiledDivertTarget::Block(target) => {
                self.found.exits.insert((block, Some(target)));
                way = self.enter(trail, way, target);
                self.enter_block(target)
            }
        };
        self.arrive(trail, way, to);
        let known = way.certain && trail.exact();
        if known {
            trail.taken.insert(choice);
        }
        known
    }

    fn arrive(&mut self, trail: &mut Trail, way: Way, to: Point) {
        self.arrivals.push(to);
        if way.certain && trail.exact() {
            trail.legs += 1;
            self.found.legs.push(Leg {
                from: trail.from,
                to,
                trail: TrailId(self.found.trails.len()),
                last_index: way.last_index,
            });
        }
    }
}
