//! One level of nesting in `.recite` source.

use std::fmt;

use serde::de::{self, Deserialize, Deserializer, Visitor};

/// What one level of nesting is written as, by the formatter and by every tool that writes
/// statements into a body. The parser accepts any indentation; this is only what tools write.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[non_exhaustive]
pub enum Indent {
    #[default]
    TwoSpaces,
    FourSpaces,
    Tab,
}

impl Indent {
    /// One level.
    #[must_use]
    pub const fn unit(self) -> &'static str {
        match self {
            Self::TwoSpaces => "  ",
            Self::FourSpaces => "    ",
            Self::Tab => "\t",
        }
    }

    /// `depth` levels.
    #[must_use]
    pub fn levels(self, depth: usize) -> String {
        self.unit().repeat(depth)
    }
}

/// The spaces and tabs `line` starts with, which the parser reads as its nesting.
#[must_use]
pub fn indentation(line: &str) -> &str {
    &line[..line.len() - line.trim_start_matches([' ', '\t']).len()]
}

const EXPECTED: &str = "2, 4 or \"tab\"";

/// Reads `indent = 2`, `indent = 4` or `indent = "tab"`.
impl<'de> Deserialize<'de> for Indent {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct IndentVisitor;

        impl Visitor<'_> for IndentVisitor {
            type Value = Indent;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(EXPECTED)
            }

            fn visit_i64<E: de::Error>(self, width: i64) -> Result<Indent, E> {
                match width {
                    2 => Ok(Indent::TwoSpaces),
                    4 => Ok(Indent::FourSpaces),
                    _ => Err(E::invalid_value(de::Unexpected::Signed(width), &EXPECTED)),
                }
            }

            fn visit_u64<E: de::Error>(self, width: u64) -> Result<Indent, E> {
                i64::try_from(width).map_or_else(
                    |_| Err(E::invalid_value(de::Unexpected::Unsigned(width), &EXPECTED)),
                    |width| self.visit_i64(width),
                )
            }

            fn visit_str<E: de::Error>(self, name: &str) -> Result<Indent, E> {
                match name {
                    "tab" => Ok(Indent::Tab),
                    _ => Err(E::invalid_value(de::Unexpected::Str(name), &EXPECTED)),
                }
            }
        }

        deserializer.deserialize_any(IndentVisitor)
    }
}
