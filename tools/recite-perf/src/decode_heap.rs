use std::collections::BTreeMap;
use std::io::Read;
use std::num::NonZeroU64;

use serde::Deserialize;

const DECODE_BLOCKS_PER_KIB: u128 = 57;

type Error = Box<dyn std::error::Error>;

/// Actual compiled asset lengths reported by the candidate's compiler allocation probe.
#[derive(Default)]
pub struct DecodeAssetSizes(BTreeMap<String, NonZeroU64>);

#[derive(Deserialize)]
struct EncodedAsset {
    fixture: String,
    asset_bytes: NonZeroU64,
}

impl DecodeAssetSizes {
    pub fn read(reader: impl Read) -> Result<Self, Error> {
        let assets: Vec<EncodedAsset> = serde_json::from_reader(reader)?;
        let mut sizes = BTreeMap::new();
        for asset in assets {
            if sizes
                .insert(asset.fixture.clone(), asset.asset_bytes)
                .is_some()
            {
                return Err(format!("duplicate asset length for {}", asset.fixture).into());
            }
        }
        Ok(Self(sizes))
    }

    pub(super) fn check(&self, id: &str, blocks: u64) -> Result<(), Error> {
        let fixture = if id == "realistic" {
            "realistic:v1-pack"
        } else {
            id
        };
        let bytes = self
            .0
            .get(fixture)
            .ok_or_else(|| format!("encoded asset length missing for {fixture}"))?
            .get();
        if u128::from(blocks) * 1024 > u128::from(bytes) * DECODE_BLOCKS_PER_KIB {
            return Err(format!(
                "{blocks} scoped DHAT blocks for {bytes} encoded bytes exceed the {DECODE_BLOCKS_PER_KIB} blocks/KiB ceiling"
            )
            .into());
        }
        Ok(())
    }
}
