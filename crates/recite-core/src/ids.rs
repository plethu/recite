use std::{borrow::Borrow, fmt};

use crate::CoreValueError;
use compact_str::CompactString;

macro_rules! define_id {
    ($name:ident) => {
        #[derive(Clone, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
        pub struct $name(CompactString);

        impl $name {
            pub fn new(value: impl Into<String>) -> Result<Self, CoreValueError> {
                let value = value.into();
                Self::validate(&value)?;
                Ok(Self(CompactString::from(value)))
            }

            #[inline]
            fn validate(value: &str) -> Result<(), CoreValueError> {
                if !matches!(value.as_bytes().first(), Some(b'!'..=b'~'))
                    && value.trim_start().is_empty()
                {
                    return Err(CoreValueError::EmptyId {
                        kind: stringify!($name),
                    });
                }

                Ok(())
            }

            #[must_use]
            pub fn as_str(&self) -> &str {
                self.0.as_str()
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(self.as_str())
            }
        }

        impl Borrow<str> for $name {
            fn borrow(&self) -> &str {
                self.as_str()
            }
        }

        impl TryFrom<&str> for $name {
            type Error = CoreValueError;

            #[inline]
            fn try_from(value: &str) -> Result<Self, Self::Error> {
                Self::validate(value)?;
                Ok(Self(CompactString::new(value)))
            }
        }

        impl TryFrom<String> for $name {
            type Error = CoreValueError;

            fn try_from(value: String) -> Result<Self, Self::Error> {
                Self::new(value)
            }
        }
    };
}

define_id!(LineId);
define_id!(ChoiceId);
define_id!(BlockId);
define_id!(EffectId);
define_id!(SpeakerId);
define_id!(AvailabilityReasonId);
