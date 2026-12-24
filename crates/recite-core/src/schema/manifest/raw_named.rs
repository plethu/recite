//! Tables whose keys are names, read with repeated keys kept so lowering can report them.

use std::fmt;
use std::marker::PhantomData;

use serde::Deserialize;
use serde::de::{Deserializer, MapAccess, Visitor};

#[derive(Debug)]
pub(crate) struct Named<T> {
    pub(crate) name: String,
    pub(crate) value: T,
}

pub(crate) fn deserialize_optional_non_null<'de, D, T>(
    deserializer: D,
) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

pub(super) fn deserialize_named_entries<'de, D, T>(
    deserializer: D,
) -> Result<Vec<Named<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    struct NamedEntriesVisitor<T> {
        marker: PhantomData<T>,
    }

    impl<'de, T> Visitor<'de> for NamedEntriesVisitor<T>
    where
        T: Deserialize<'de>,
    {
        type Value = Vec<Named<T>>;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("a JSON object")
        }

        fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
        where
            A: MapAccess<'de>,
        {
            let mut entries = Vec::new();
            while let Some((name, value)) = map.next_entry::<String, T>()? {
                entries.push(Named { name, value });
            }
            Ok(entries)
        }
    }

    deserializer.deserialize_map(NamedEntriesVisitor {
        marker: PhantomData,
    })
}

pub(super) fn deserialize_optional_named_entries<'de, D, T>(
    deserializer: D,
) -> Result<Option<Vec<Named<T>>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    deserialize_named_entries(deserializer).map(Some)
}
