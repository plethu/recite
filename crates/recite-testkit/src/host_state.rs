//! Host state for a generated run: condition values, the interpolated
//! `$count` value and a deterministic choice policy.

use proptest::prelude::*;

use crate::program::{Actor, Mood, Stage};

/// One fixed assignment of every generated condition, so conditions stay
/// pure: the same call returns the same value for the whole run.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HostState {
    pub flags: [bool; 2],
    pub ready: bool,
    pub mood: Mood,
    pub stages: [Stage; 2],
    pub count: i64,
    /// Seeds the choice policy.
    pub decisions: u64,
}

/// A condition value.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HostValue {
    Bool(bool),
    Variant(&'static str),
}

impl HostState {
    /// The value of `function(args)`, or `None` for a call the schema does
    /// not declare.
    #[must_use]
    pub fn value(&self, function: &str, args: &[&str]) -> Option<HostValue> {
        let actor = |args: &[&str]| match args {
            ["player"] => Some(Actor::Player),
            ["rhea"] => Some(Actor::Rhea),
            _ => None,
        };
        match function {
            "flag" => actor(args).map(|actor| HostValue::Bool(self.flags[actor.index()])),
            "ready" if args.is_empty() => Some(HostValue::Bool(self.ready)),
            "mood" if args.is_empty() => Some(HostValue::Variant(self.mood.name())),
            "stage" => {
                actor(args).map(|actor| HostValue::Variant(self.stages[actor.index()].name()))
            }
            _ => None,
        }
    }

    /// The choice a player takes among `available` choice IDs. The policy
    /// depends only on the IDs, so the same prompt gets the same choice in a
    /// baseline and a patched program.
    #[must_use]
    pub fn pick<'a>(&self, available: &[&'a str]) -> Option<&'a str> {
        available
            .iter()
            .copied()
            .min_by_key(|id| fnv1a(self.decisions, id.as_bytes()))
    }
}

fn fnv1a(seed: u64, bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64 ^ seed;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

pub fn host_states() -> impl Strategy<Value = HostState> {
    (
        any::<[bool; 2]>(),
        any::<bool>(),
        (0_usize..3).prop_map(|index| Mood::ALL[index]),
        [0_usize..2, 0_usize..2].prop_map(|indices| indices.map(|index| Stage::ALL[index])),
        0_i64..5,
        any::<u64>(),
    )
        .prop_map(|(flags, ready, mood, stages, count, decisions)| HostState {
            flags,
            ready,
            mood,
            stages,
            count,
            decisions,
        })
}
