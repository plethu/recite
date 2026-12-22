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

use recite_core::BlockId;
use recite_core::compiled::{BlockIndex, CompiledDialogue};
use recite_core::schema::ProjectSchema;

use super::inventory::{InventoryItem, Place, inventory};
use super::{CoverageError, CoverageUnit};
use conditions::Conditions;
use layout::Point;
use walk::{Walked, walk};

pub use conditions::PlayAnswer;
pub use plays::{PlayLeg, ScenePlay};

/// Every way through one scene.
pub struct ScenePaths<'a> {
    dialogue: &'a CompiledDialogue,
    conditions: Conditions<'a>,
    entry: BlockIndex,
    start: Point,
    items: Vec<InventoryItem>,
    places: BTreeMap<CoverageUnit, Place>,
    /// Which of `items` is at each place.
    indices: BTreeMap<Place, usize>,
    walked: Walked,
}

impl<'a> ScenePaths<'a> {
    /// Follows the scene that starts at `entry`. `schema` settles which variants a `:match` can
    /// meet, and is ignored unless `dialogue` was compiled with it.
    pub fn new(
        dialogue: &'a CompiledDialogue,
        entry: &BlockId,
        schema: Option<&'a ProjectSchema>,
    ) -> Result<Self, CoverageError> {
        let (entry, _) = (0..)
            .map(BlockIndex::new)
            .zip(&dialogue.blocks)
            .find(|(_, block)| &block.id == entry)
            .ok_or_else(|| CoverageError::UnknownEntryBlock(entry.clone()))?;
        let conditions = Conditions::new(dialogue, schema);
        let (start, walked) = walk(dialogue, &conditions, entry);
        let items = inventory(dialogue);
        Ok(Self {
            dialogue,
            conditions,
            entry,
            start,
            places: items
                .iter()
                .map(|item| (item.unit.clone(), item.place))
                .collect(),
            indices: items
                .iter()
                .enumerate()
                .map(|(index, item)| (item.place, index))
                .collect(),
            items,
            walked,
        })
    }

    /// Whether some state of the game may reach `unit`. When false, none does.
    #[must_use]
    pub fn reaches(&self, unit: &CoverageUnit) -> bool {
        self.places
            .get(unit)
            .is_some_and(|place| self.walked.reached.contains(place))
    }

    fn item(&self, place: Place) -> Option<&InventoryItem> {
        self.indices.get(&place).map(|index| &self.items[*index])
    }
}
