use std::fmt;
use std::str::FromStr;

use crate::SourceSpan;
use crate::lexical::UnknownSpelling;

use super::Argument;

/// A standalone effect request statement.
#[derive(Clone, Debug, PartialEq)]
pub struct Effect {
    pub mode: EffectMode,
    pub mode_span: Option<SourceSpan>,
    pub function: String,
    pub function_span: Option<SourceSpan>,
    pub args: Vec<Argument>,
    pub arg_spans: Vec<SourceSpan>,
    pub call_span: Option<SourceSpan>,
    pub span: SourceSpan,
}

impl Effect {
    #[must_use]
    pub fn new(
        mode: EffectMode,
        function: impl Into<String>,
        args: Vec<Argument>,
        span: SourceSpan,
    ) -> Self {
        Self {
            mode,
            mode_span: None,
            function: function.into(),
            function_span: None,
            args,
            arg_spans: Vec::new(),
            call_span: None,
            span,
        }
    }

    #[must_use]
    pub fn with_source_spans(
        mut self,
        mode_span: SourceSpan,
        call_span: SourceSpan,
        function_span: SourceSpan,
        arg_spans: Vec<SourceSpan>,
    ) -> Self {
        self.mode_span = Some(mode_span);
        self.call_span = Some(call_span);
        self.function_span = Some(function_span);
        self.arg_spans = arg_spans;
        self
    }
}

/// Effect emission mode.
///
/// This one type serves source, compiled and runtime models. Its source
/// spelling is owned by [`EffectMode::as_str`] and its [`FromStr`] impl.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum EffectMode {
    Deferred,
    Immediate,
    Blocking,
}

impl EffectMode {
    /// Every mode, in declaration order.
    pub const ALL: [Self; 3] = [Self::Deferred, Self::Immediate, Self::Blocking];

    /// The canonical source and schema spelling of this mode.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Deferred => "deferred",
            Self::Immediate => "immediate",
            Self::Blocking => "blocking",
        }
    }
}

impl fmt::Display for EffectMode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl FromStr for EffectMode {
    type Err = UnknownSpelling;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|mode| mode.as_str() == value)
            .ok_or_else(|| UnknownSpelling::new("effect mode", value))
    }
}
