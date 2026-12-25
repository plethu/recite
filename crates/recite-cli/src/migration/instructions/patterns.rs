//! What to write in Recite for something it doesn't have.

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Pattern {
    Visited,
    Once,
    Detour,
    Calculation,
    LineGroup,
    When,
    ComputedJump,
}

impl Pattern {
    /// The one for the Yarn Spinner statement in `line`, if there's one.
    pub(super) fn of(line: &str) -> Option<Self> {
        let command = line.strip_prefix("<<").map(str::trim_start);
        let is = |name: &str| command.is_some_and(|command| command.starts_with(name));
        if line.contains("visited(") || line.contains("visited_count(") {
            Some(Self::Visited)
        } else if is("once") || line.contains("<<once") {
            Some(Self::Once)
        } else if is("detour") || is("return") {
            Some(Self::Detour)
        } else if line.starts_with("=>") {
            Some(Self::LineGroup)
        } else if line.starts_with("when:") {
            Some(Self::When)
        } else if is("jump") {
            line.contains('{').then_some(Self::ComputedJump)
        } else if is("set")
            || is("if")
            || is("elseif")
            || line.contains("<<if")
            || line.contains('{')
        {
            Some(Self::Calculation)
        } else {
            None
        }
    }

    pub(super) const fn example(self) -> &'static str {
        match self {
            Self::Visited => include_str!("patterns/visited.md"),
            Self::Once => include_str!("patterns/once.md"),
            Self::Detour => include_str!("patterns/detour.md"),
            Self::Calculation => include_str!("patterns/calculation.md"),
            Self::LineGroup => include_str!("patterns/line-group.md"),
            Self::When => include_str!("patterns/when.md"),
            Self::ComputedJump => include_str!("patterns/computed-jump.md"),
        }
    }

    pub(super) const fn title(self) -> &'static str {
        match self {
            Self::Visited => "Visited nodes",
            Self::Once => "Once",
            Self::Detour => "Detours",
            Self::Calculation => "Calculations",
            Self::LineGroup => "Line groups",
            Self::When => "When",
            Self::ComputedJump => "Computed jumps",
        }
    }

    /// Where Markdown links to its title.
    pub(super) const fn anchor(self) -> &'static str {
        match self {
            Self::Visited => "visited-nodes",
            Self::Once => "once",
            Self::Detour => "detours",
            Self::Calculation => "calculations",
            Self::LineGroup => "line-groups",
            Self::When => "when",
            Self::ComputedJump => "computed-jumps",
        }
    }
}
