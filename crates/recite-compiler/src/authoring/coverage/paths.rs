//! What a scene can reach, whatever the game's state, and how to get there.
//!
//! Unlike the rest of coverage this needs no fixture: it follows the compiled dialogue itself. A
//! unit it can't reach is proved out of reach for any game whose conditions keep their answers
//! until the next event, as `DialogueContext` asks of them.

mod conditions;
mod findings;
mod layout;
mod plays;
mod solver;
mod trail;
mod walk;

use std::collections::BTreeMap;
use std::ops::Range;

use recite_core::compiled::{BlockIndex, CompiledDialogue};
use recite_core::schema::ProjectSchema;
use recite_core::{BlockId, Diagnostic, SourceSpan};

use super::inventory::{InventoryItem, Place, inventory};
use super::report::{entry_index, report_on};
use super::{CoverageError, CoverageReport, CoverageUnit, FixtureRun};
use conditions::Conditions;
use layout::{Layout, Point};
use walk::{Walked, walk};

pub use conditions::PlayAnswer;
pub use plays::{PlayLeg, ScenePlay};

/// A dialogue's units and conditions, worked out once for every scene that starts in it.
pub struct DialoguePaths<'a> {
    dialogue: &'a CompiledDialogue,
    conditions: Conditions<'a>,
    layout: Layout,
    /// The blocks, then what's in each.
    items: Vec<InventoryItem>,
    inside: Vec<Range<usize>>,
    units: BTreeMap<CoverageUnit, usize>,
    places: BTreeMap<Place, usize>,
}

/// Every way through one scene.
pub struct ScenePaths<'p, 'a> {
    whole: &'p DialoguePaths<'a>,
    entry: BlockIndex,
    start: Point,
    walked: Walked,
}

/// How much of the dialogue a scene's report is about.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CoverageScope {
    Dialogue,
    /// The blocks the scene may enter, and all that's in them.
    Scene,
}

/// Something a scene can never do.
#[derive(Clone, Debug)]
pub struct SceneFinding {
    /// What the finding rules out. Another scene may still reach it.
    pub unit: Option<CoverageUnit>,
    pub diagnostic: Diagnostic,
}

impl<'a> DialoguePaths<'a> {
    /// `schema` settles which variants a `:match` can meet, and is ignored unless `dialogue` was
    /// compiled with it.
    #[must_use]
    pub fn new(dialogue: &'a CompiledDialogue, schema: Option<&'a ProjectSchema>) -> Self {
        let items = inventory(dialogue);
        let mut inside = vec![0..0; dialogue.blocks.len()];
        for (index, item) in items.iter().enumerate().skip(dialogue.blocks.len()) {
            let range = &mut inside[item.block.as_u32() as usize];
            if range.start == range.end {
                range.start = index;
            }
            range.end = index + 1;
        }
        Self {
            dialogue,
            conditions: Conditions::new(dialogue, schema),
            layout: Layout::new(dialogue),
            inside,
            units: items
                .iter()
                .enumerate()
                .map(|(index, item)| (item.unit.clone(), index))
                .collect(),
            places: items
                .iter()
                .enumerate()
                .map(|(index, item)| (item.place, index))
                .collect(),
            items,
        }
    }

    pub fn scene(&self, entry: &BlockId) -> Result<ScenePaths<'_, 'a>, CoverageError> {
        let entry = entry_index(self.dialogue, entry)?;
        let (start, walked) = walk(self.dialogue, &self.conditions, &self.layout, entry);
        Ok(ScenePaths {
            whole: self,
            entry,
            start,
            walked,
        })
    }

    #[must_use]
    pub fn contains(&self, unit: &CoverageUnit) -> bool {
        self.units.contains_key(unit)
    }

    pub fn blocks(&self) -> impl Iterator<Item = (&CoverageUnit, &SourceSpan)> {
        self.items[..self.dialogue.blocks.len()]
            .iter()
            .map(|item| (&item.unit, &item.location))
    }

    fn item(&self, place: Place) -> Option<&InventoryItem> {
        self.places.get(&place).map(|index| &self.items[*index])
    }
}

impl ScenePaths<'_, '_> {
    /// Whether some state of the game may reach `unit`. When false, none does.
    #[must_use]
    pub fn reaches(&self, unit: &CoverageUnit) -> bool {
        self.whole.units.get(unit).is_some_and(|index| {
            self.walked
                .reached
                .contains(&self.whole.items[*index].place)
        })
    }

    /// Everything some state of the game may reach.
    pub fn reached(&self) -> impl Iterator<Item = &CoverageUnit> {
        self.walked
            .reached
            .iter()
            .filter_map(|place| self.whole.item(*place))
            .map(|item| &item.unit)
    }

    /// Aggregates `runs`, which all started where the scene does, into one report.
    pub fn report(
        &self,
        runs: &[FixtureRun],
        scope: CoverageScope,
    ) -> Result<CoverageReport, CoverageError> {
        let DialoguePaths {
            dialogue,
            items,
            inside,
            ..
        } = self.whole;
        match scope {
            CoverageScope::Dialogue => report_on(dialogue, self.entry, runs, items),
            CoverageScope::Scene => {
                let blocks = self.walked.reached.iter().filter_map(|place| match place {
                    Place::Block(block) => Some(block.as_u32() as usize),
                    _ => None,
                });
                let within = blocks
                    .clone()
                    .flat_map(|block| &items[inside[block].clone()]);
                let blocks = blocks.map(|block| &items[block]);
                report_on(dialogue, self.entry, runs, blocks.chain(within))
            }
        }
    }
}
