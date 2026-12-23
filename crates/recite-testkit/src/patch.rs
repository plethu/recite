//! Small patches to a generated program, of the kinds a game patch makes to
//! its dialogue between releases.

use proptest::collection::vec;
use proptest::prelude::*;

use crate::program::{BlockPosition, BlockSpec, ChoiceSpec, Cond, Program, Stmt, Target};
use crate::strategy::{body, cond, raw_block};

/// Picks one of however many candidates a program has, so every edit applies to
/// any program and shrinks toward the first.
#[derive(Clone, Copy, Debug)]
pub struct Selector(usize);

impl Selector {
    /// The place of the candidate it picks out of `count`, which isn't zero.
    fn of(self, count: usize) -> usize {
        self.0 % count
    }
}

/// One edit.
#[derive(Clone, Debug)]
pub enum PatchOp {
    EditLineText(Selector),
    EditChoiceText(Selector),
    InsertLine {
        list: Selector,
        position: Selector,
    },
    RemoveStatement {
        list: Selector,
        position: Selector,
    },
    SwapStatements {
        list: Selector,
        position: Selector,
    },
    ChangeEffect(Selector),
    ChangeCondition(Selector, Cond),
    /// Sets, replaces or removes a choice's `requires=`.
    ChangeRequirement(Selector, Option<Cond>),
    WrapInIf {
        list: Selector,
        position: Selector,
    },
    Retarget(Selector, Selector),
    /// Moves a choice to a different block or to `END`.
    RetargetChoice(Selector, Selector),
    AddChoice(Selector),
    RemoveChoice(Selector),
    RenameLine(Selector),
    AddBlock(Vec<Stmt>),
    RemoveBlock(Selector),
}

/// One or two edits.
pub fn patch() -> impl Strategy<Value = Vec<PatchOp>> {
    let site = (0_usize..64).prop_map(Selector);
    let target = any::<u8>().prop_map(|selector| Selector(usize::from(selector)));
    let op = prop_oneof![
        3 => site.clone().prop_map(PatchOp::EditLineText),
        1 => site.clone().prop_map(PatchOp::EditChoiceText),
        2 => (site.clone(), site.clone())
            .prop_map(|(list, position)| PatchOp::InsertLine { list, position }),
        2 => (site.clone(), site.clone())
            .prop_map(|(list, position)| PatchOp::RemoveStatement { list, position }),
        1 => (site.clone(), site.clone())
            .prop_map(|(list, position)| PatchOp::SwapStatements { list, position }),
        1 => site.clone().prop_map(PatchOp::ChangeEffect),
        1 => (site.clone(), cond()).prop_map(|(site, cond)| PatchOp::ChangeCondition(site, cond)),
        1 => (site.clone(), site.clone())
            .prop_map(|(list, position)| PatchOp::WrapInIf { list, position }),
        1 => (site.clone(), target.clone())
            .prop_map(|(site, target)| PatchOp::Retarget(site, target)),
        1 => (site.clone(), target)
            .prop_map(|(site, target)| PatchOp::RetargetChoice(site, target)),
        1 => site.clone().prop_map(PatchOp::AddChoice),
        1 => site.clone().prop_map(PatchOp::RemoveChoice),
        1 => site.clone().prop_map(PatchOp::RenameLine),
        1 => body(1).prop_map(PatchOp::AddBlock),
        1 => site.clone().prop_map(PatchOp::RemoveBlock),
        2 => (site, proptest::option::of(cond()))
            .prop_map(|(site, cond)| PatchOp::ChangeRequirement(site, cond)),
    ];
    vec(op, 1..=2)
}

/// Applies `ops` to a copy of `program` and makes the result valid again.
#[must_use]
pub fn apply_patch(program: &Program, ops: &[PatchOp]) -> Program {
    let mut patched = program.clone();
    for op in ops {
        patched.apply(op);
        patched.normalize();
    }
    patched
}

impl Program {
    fn apply(&mut self, op: &PatchOp) {
        match op {
            PatchOp::EditLineText(site) => self.edit_nth(*site, &mut |statement| match statement {
                Stmt::Line(line) => {
                    line.text = format!("{} Revised.", line.text);
                    true
                }
                _ => false,
            }),
            PatchOp::EditChoiceText(site) => {
                self.edit_nth_choice(*site, &mut |choice| {
                    choice.text = format!("{} Again.", choice.text)
                });
            }
            PatchOp::InsertLine { list, position } => {
                let line = Stmt::Line(self.fresh_line());
                self.edit_list(*list, &mut |statements| {
                    let at = position.of(statements.len() + 1);
                    statements.insert(at, line.clone());
                });
            }
            PatchOp::RemoveStatement { list, position } => {
                self.edit_list(*list, &mut |statements| {
                    if !statements.is_empty() {
                        statements.remove(position.of(statements.len()));
                    }
                })
            }
            PatchOp::SwapStatements { list, position } => {
                self.edit_list(*list, &mut |statements| {
                    let movable = statements
                        .iter()
                        .filter(|statement| !statement.is_terminal())
                        .count();
                    if movable >= 2 {
                        let at = position.of(movable - 1);
                        statements.swap(at, at + 1);
                    }
                })
            }
            PatchOp::ChangeEffect(site) => self.edit_nth(*site, &mut |statement| match statement {
                Stmt::Effect(effect) => {
                    *effect = match *effect {
                        crate::EffectSpec::Note(mode, actor) => {
                            crate::EffectSpec::Note(mode, other(actor))
                        }
                        crate::EffectSpec::Ping => crate::EffectSpec::Note(
                            crate::EffectMode::Immediate,
                            crate::Actor::Player,
                        ),
                        crate::EffectSpec::Grant(actor) => crate::EffectSpec::Grant(other(actor)),
                        crate::EffectSpec::Pass(from, to) => {
                            crate::EffectSpec::Pass(to, other(from))
                        }
                    };
                    true
                }
                _ => false,
            }),
            PatchOp::ChangeRequirement(site, requirement) => {
                self.edit_nth_choice(*site, &mut |choice| choice.requires.clone_from(requirement));
            }
            PatchOp::ChangeCondition(site, replacement) => {
                self.edit_nth(*site, &mut |statement| match statement {
                    Stmt::If { condition, .. } => {
                        *condition = replacement.clone();
                        true
                    }
                    _ => false,
                });
            }
            PatchOp::WrapInIf { list, position } => self.edit_list(*list, &mut |statements| {
                if !statements.is_empty() {
                    let at = position.of(statements.len());
                    let wrapped = statements.remove(at);
                    statements.insert(
                        at,
                        Stmt::If {
                            condition: Cond::Ready,
                            then: vec![wrapped],
                            otherwise: Vec::new(),
                        },
                    );
                }
            }),
            PatchOp::Retarget(site, target) => {
                // Moves a divert: from `END` to a later block, or from a block
                // to `END` or to another later block.
                let later = raw_block(target.0);
                self.edit_nth(*site, &mut |statement| match statement {
                    Stmt::Divert(divert) => {
                        *divert = match divert {
                            Target::Block(_) if target.of(2) == 0 => Target::End,
                            _ => later,
                        };
                        true
                    }
                    _ => false,
                });
            }
            PatchOp::RetargetChoice(site, target) => {
                let targets: Vec<_> = self
                    .block_positions()
                    .into_iter()
                    .map(Target::Block)
                    .chain([Target::End])
                    .collect();
                self.edit_nth_choice(*site, &mut |choice| {
                    let others: Vec<_> = targets
                        .iter()
                        .filter(|candidate| **candidate != choice.target)
                        .collect();
                    if let Some(next) = others.get(target.of(others.len().max(1))) {
                        choice.target = **next;
                    }
                });
            }
            PatchOp::AddChoice(site) => {
                let choice = ChoiceSpec {
                    id: self.fresh_id('c'),
                    text: "Added choice.".to_owned(),
                    requires: None,
                    target: Target::End,
                    comment_before: false,
                };
                self.edit_nth_prompt(*site, &mut |choices| choices.push(choice.clone()));
            }
            PatchOp::RemoveChoice(site) => self.edit_nth_prompt(*site, &mut |choices| {
                if choices.len() > 1 {
                    choices.remove(0);
                }
            }),
            PatchOp::RenameLine(site) => {
                let id = self.fresh_id('l');
                self.edit_nth(*site, &mut |statement| match statement {
                    Stmt::Line(line) => {
                        line.id.clone_from(&id);
                        true
                    }
                    _ => false,
                });
            }
            PatchOp::AddBlock(body) => {
                let id = format!("m{}", self.files[0].blocks.len() + 100);
                self.files[0].blocks.push(BlockSpec {
                    id,
                    body: body.clone(),
                });
            }
            PatchOp::RemoveBlock(site) => self.remove_block(*site),
        }
    }

    /// Edits the `site`-th statement (modulo the count) that `edit` accepts.
    fn edit_nth(&mut self, site: Selector, edit: &mut dyn FnMut(&mut Stmt) -> bool) {
        let mut probe = self.clone();
        let mut count = 0;
        probe.visit_mut(&mut |statement| count += usize::from(edit(statement)));
        if count == 0 {
            return;
        }
        let chosen = site.of(count);
        let mut seen = 0;
        self.visit_mut(&mut |statement| {
            let mut copy = statement.clone();
            if edit(&mut copy) {
                if seen == chosen {
                    *statement = copy;
                }
                seen += 1;
            }
        });
    }

    fn edit_nth_prompt(&mut self, site: Selector, edit: &mut dyn FnMut(&mut Vec<ChoiceSpec>)) {
        self.edit_nth(site, &mut |statement| match statement {
            Stmt::Line(line) if !line.choices.is_empty() => {
                edit(&mut line.choices);
                true
            }
            Stmt::Choices(choices) => {
                edit(choices);
                true
            }
            _ => false,
        });
    }

    fn edit_nth_choice(&mut self, site: Selector, edit: &mut dyn FnMut(&mut ChoiceSpec)) {
        let mut count = 0;
        self.visit(&mut |statement| count += choices(statement).len());
        if count == 0 {
            return;
        }
        let chosen = site.of(count);
        let mut seen = 0;
        self.visit_mut(&mut |statement| {
            let list = match statement {
                Stmt::Line(line) => &mut line.choices,
                Stmt::Choices(choices) => choices,
                _ => return,
            };
            for choice in list {
                if seen == chosen {
                    edit(choice);
                }
                seen += 1;
            }
        });
    }

    fn edit_list(&mut self, site: Selector, edit: &mut dyn FnMut(&mut Vec<Stmt>)) {
        let mut count = 0;
        self.visit_lists_mut(&mut |_| count += 1);
        let chosen = site.of(count.max(1));
        let mut seen = 0;
        self.visit_lists_mut(&mut |statements| {
            if seen == chosen {
                edit(statements);
            }
            seen += 1;
        });
    }

    /// A copy without the block named `id`, with its references sent to
    /// `END`, or `None` for the default block or an unknown ID.
    #[must_use]
    pub fn without_block(&self, id: &str) -> Option<Self> {
        let index = self
            .block_positions()
            .iter()
            .position(|&position| self.block(position).id == id)?;
        let site = Selector(index.checked_sub(1)?);
        let mut removed = self.clone();
        removed.remove_block(site);
        removed.normalize();
        Some(removed)
    }

    /// Removes a block other than the default, sending its references to
    /// `END`.
    fn remove_block(&mut self, site: Selector) {
        let positions = self.block_positions();
        if positions.len() < 2 {
            return;
        }
        let BlockPosition { file, index } = positions[1 + site.of(positions.len() - 1)];
        self.files[file.index()].blocks.remove(index);
        let remap = |target: &mut Target| {
            if let Target::Block(position) = target
                && position.file == file
            {
                if position.index == index {
                    *target = Target::End;
                } else if position.index > index {
                    position.index -= 1;
                }
            }
        };
        self.visit_mut(&mut |statement| match statement {
            Stmt::Divert(target) => remap(target),
            Stmt::Line(line) => line
                .choices
                .iter_mut()
                .for_each(|choice| remap(&mut choice.target)),
            Stmt::Choices(choices) => choices
                .iter_mut()
                .for_each(|choice| remap(&mut choice.target)),
            _ => {}
        });
        if self.files[file.index()].blocks.is_empty() {
            self.files.remove(file.index());
        }
    }
}

fn choices(statement: &Stmt) -> &[ChoiceSpec] {
    match statement {
        Stmt::Line(line) => &line.choices,
        Stmt::Choices(choices) => choices,
        _ => &[],
    }
}

fn other(actor: crate::Actor) -> crate::Actor {
    match actor {
        crate::Actor::Player => crate::Actor::Rhea,
        crate::Actor::Rhea => crate::Actor::Player,
    }
}
