use super::{Serialize, SerializeTuple, Tagged, compiled};

pub(crate) struct WireAvailabilityReason<'a> {
    pub(crate) id: &'a str,
    pub(crate) template: &'a str,
}

impl Serialize for WireAvailabilityReason<'_> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let mut tuple = serializer.serialize_tuple(2)?;
        tuple.serialize_element(&self.id)?;
        tuple.serialize_element(&self.template)?;
        tuple.end()
    }
}

pub(crate) struct WireConditionAvailabilityReason<'a> {
    pub(crate) function: &'a str,
    pub(crate) reason: &'a str,
    pub(crate) args: Vec<WireAvailabilityReasonArgBinding<'a>>,
}

impl Serialize for WireConditionAvailabilityReason<'_> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let mut tuple = serializer.serialize_tuple(3)?;
        tuple.serialize_element(&self.function)?;
        tuple.serialize_element(&self.reason)?;
        tuple.serialize_element(&self.args)?;
        tuple.end()
    }
}

pub(crate) struct WireAvailabilityReasonArgBinding<'a> {
    pub(crate) name: &'a str,
    pub(crate) value: WireAvailabilityReasonArgValue<'a>,
}

impl Serialize for WireAvailabilityReasonArgBinding<'_> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let mut tuple = serializer.serialize_tuple(2)?;
        tuple.serialize_element(&self.name)?;
        tuple.serialize_element(&self.value)?;
        tuple.end()
    }
}

pub(crate) enum WireAvailabilityReasonArgValue<'a> {
    ConditionArg(u32),
    LiteralString(&'a str),
    LiteralInt(i64),
    LiteralFloat(f64),
    LiteralBool(bool),
}

impl Serialize for WireAvailabilityReasonArgValue<'_> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let mut tuple = serializer.serialize_tuple(2)?;
        match self {
            Self::ConditionArg(value) => {
                tuple.serialize_element("ConditionArg")?;
                tuple.serialize_element(value)?;
            }
            Self::LiteralString(value) => {
                tuple.serialize_element("LiteralString")?;
                tuple.serialize_element(value)?;
            }
            Self::LiteralInt(value) => {
                tuple.serialize_element("LiteralInt")?;
                tuple.serialize_element(value)?;
            }
            Self::LiteralFloat(value) => {
                tuple.serialize_element("LiteralFloat")?;
                tuple.serialize_element(value)?;
            }
            Self::LiteralBool(value) => {
                tuple.serialize_element("LiteralBool")?;
                tuple.serialize_element(value)?;
            }
        }
        tuple.end()
    }
}

pub(crate) enum WireConditionExpression<'a> {
    Call(WireConditionCall<'a>),
    EmptyAnd,
    EmptyOr,
    Unknown(u8),
}

impl Serialize for WireConditionExpression<'_> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        match self {
            Self::Call(call) => {
                Tagged::payload(compiled::V0_CONDITION_TAG_CALL, call).serialize(serializer)
            }
            Self::EmptyAnd => Tagged::payload(compiled::V0_CONDITION_TAG_AND, Vec::<Self>::new())
                .serialize(serializer),
            Self::EmptyOr => Tagged::payload(compiled::V0_CONDITION_TAG_OR, Vec::<Self>::new())
                .serialize(serializer),
            Self::Unknown(tag) => Tagged::<u8>::nil(*tag).serialize(serializer),
        }
    }
}

pub(crate) struct WireConditionCall<'a> {
    pub(crate) function: &'a str,
    pub(crate) args: Vec<Tagged<&'a str>>,
}

impl Serialize for WireConditionCall<'_> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let mut tuple = serializer.serialize_tuple(2)?;
        tuple.serialize_element(&self.function)?;
        tuple.serialize_element(&self.args)?;
        tuple.end()
    }
}
