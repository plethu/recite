//! The loops a script's jumps make: groups of blocks that can each jump, directly or through the
//! others, back to themselves.

use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct LoopId(usize);

/// The loop each block belongs to. A block in no loop is a loop of its own, so two blocks share an
/// ID exactly when each can reach the other.
pub(super) fn loops<'a>(jumps: &BTreeMap<&'a str, BTreeSet<&'a str>>) -> BTreeMap<&'a str, LoopId> {
    let mut search = Search {
        jumps,
        order: BTreeMap::new(),
        lowest: BTreeMap::new(),
        stack: Vec::new(),
        on_stack: BTreeSet::new(),
        loops: BTreeMap::new(),
        count: 0,
    };
    for &block in jumps.keys() {
        if !search.order.contains_key(block) {
            search.visit(block);
        }
    }
    search.loops
}

/// Tarjan's strongly connected components.
struct Search<'s, 'a> {
    jumps: &'s BTreeMap<&'a str, BTreeSet<&'a str>>,
    order: BTreeMap<&'a str, usize>,
    /// The earliest block on the stack each block reaches.
    lowest: BTreeMap<&'a str, usize>,
    stack: Vec<&'a str>,
    on_stack: BTreeSet<&'a str>,
    loops: BTreeMap<&'a str, LoopId>,
    count: usize,
}

impl<'a> Search<'_, 'a> {
    fn visit(&mut self, block: &'a str) {
        let order = self.order.len();
        self.order.insert(block, order);
        self.lowest.insert(block, order);
        self.stack.push(block);
        self.on_stack.insert(block);
        for &next in self.jumps.get(block).into_iter().flatten() {
            if !self.jumps.contains_key(next) {
                continue;
            }
            let reached = match self.order.get(next) {
                None => {
                    self.visit(next);
                    self.lowest[next]
                }
                Some(&order) if self.on_stack.contains(next) => order,
                Some(_) => continue,
            };
            if reached < self.lowest[block] {
                self.lowest.insert(block, reached);
            }
        }
        if self.lowest[block] == order {
            while let Some(member) = self.stack.pop() {
                self.on_stack.remove(member);
                self.loops.insert(member, LoopId(self.count));
                if member == block {
                    break;
                }
            }
            self.count += 1;
        }
    }
}
