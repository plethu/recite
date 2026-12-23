//! Accepted workspace locations only; failed preparation never advances the cursor.
use super::Location;
use std::collections::VecDeque;
const LIMIT: usize = 128;

#[derive(Default)]
pub struct History {
    entries: VecDeque<Location>,
    current_index: usize,
}
pub struct Step {
    from_index: usize,
    to_index: usize,
    origin: Location,
    target: Location,
}
impl Step {
    pub fn location(&self) -> &Location {
        &self.target
    }
}
impl History {
    pub fn record(&mut self, location: Location) {
        if self
            .entries
            .get(self.current_index)
            .is_some_and(|current| current.same_place(&location))
        {
            self.entries[self.current_index] = location;
            return;
        }
        self.entries.truncate(self.current_index + 1);
        self.entries.push_back(location);
        if self.entries.len() > LIMIT {
            self.entries.pop_front();
        }
        self.current_index = self.entries.len() - 1;
    }
    pub fn step(&self, forward: bool) -> Option<Step> {
        let to_index = if forward {
            self.current_index.checked_add(1)?
        } else {
            self.current_index.checked_sub(1)?
        };
        Some(Step {
            from_index: self.current_index,
            to_index,
            origin: self.entries.get(self.current_index)?.clone(),
            target: self.entries.get(to_index)?.clone(),
        })
    }
    pub fn accept(&mut self, step: &Step, actual: Location) -> bool {
        if self.current_index != step.from_index
            || self.entries.get(step.from_index) != Some(&step.origin)
            || self.entries.get(step.to_index) != Some(&step.target)
        {
            return false;
        }
        self.current_index = step.to_index;
        self.entries[self.current_index] = actual;
        true
    }
}
