//! Property-test support for Recite: generated programs with a matching
//! schema, patches between program revisions, and a reference interpreter
//! that compiled traversal is checked against.
//!
//! [`program()`] generates valid programs, [`patch()`] edits them the way a
//! game patch edits dialogue, [`ReferenceProgram`] runs their lowered source
//! AST directly, and [`drive`] plays any [`Dialogue`] with a fixed choice
//! policy so runs of different implementations can be compared step by step.
//! This crate is not published.

mod host_state;
mod layout;
mod model_check;
mod normalize;
mod observation;
mod oracle;
mod patch;
mod position;
mod program;
mod render;
mod save_points;
mod strategy;

pub use host_state::{HostState, HostValue, host_states};
pub use layout::{Scramble, scramble};
pub use observation::{
    Action, ChoiceObservation, Dialogue, EffectObservation, LineObservation, Observation, Outcome,
    Rejection, Step, drive,
};
pub use oracle::{OracleSession, ReferenceProgram};
pub use patch::{PatchOp, Selector, apply_patch, patch};
pub use position::{HistoryItem, RangePosition};
pub use program::{
    ASSET_ID, Actor, ArmSpec, BlockPosition, BlockSpec, ChoiceSpec, Cond, CountSource, EffectMode,
    EffectSpec, FileIndex, FileSpec, LineSpec, Mood, Program, SCHEMA_JSON, SCHEMA_PATH, Scrutinee,
    Stage, Stmt, Target,
};
pub use render::{call, cond, line_text, plural_line_text, scrutinee_call};
pub use save_points::SavePointKey;
pub use strategy::program;
