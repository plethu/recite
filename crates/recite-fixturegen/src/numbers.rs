//! The numbers generated blocks, speakers and shards are named by.
use std::fmt;

macro_rules! define_number {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Eq, PartialEq)]
        pub(crate) struct $name(u32);

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Display::fmt(&self.0, formatter)
            }
        }
    };
}

define_number!(
    /// A generated block, counted from zero across every shard.
    BlockNumber
);
define_number!(
    /// One of the schema's generated speakers.
    SpeakerNumber
);
define_number!(
    /// One of the generated source files.
    ShardNumber
);

impl BlockNumber {
    pub(crate) fn all(blocks: u32) -> impl Iterator<Item = Self> {
        (0..blocks).map(Self)
    }

    pub(crate) const fn index(self) -> u32 {
        self.0
    }

    /// The block `offset` further on, among `blocks`.
    pub(crate) fn after(self, offset: u32, blocks: u32) -> Option<Self> {
        self.0
            .checked_add(offset)
            .filter(|index| *index < blocks)
            .map(Self)
    }

    pub(crate) const fn speaker(self) -> SpeakerNumber {
        SpeakerNumber(self.0 % SpeakerNumber::COUNT)
    }

    pub(crate) const fn shard(self, blocks_per_shard: u32) -> ShardNumber {
        ShardNumber(self.0 / blocks_per_shard)
    }
}

impl SpeakerNumber {
    const COUNT: u32 = 8;

    pub(crate) fn all() -> impl Iterator<Item = Self> {
        (0..Self::COUNT).map(Self)
    }
}
