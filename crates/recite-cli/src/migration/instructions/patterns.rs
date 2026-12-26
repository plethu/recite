//! What to write in Recite for something it doesn't have.

/// Each has a section in the instructions, in this order.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Pattern {
    Visited,
    Once,
    Calculation,
    Option,
    LineGroup,
    When,
    Detour,
    ComputedJump,
}

impl Pattern {
    /// The ones for a line of a Yarn Spinner script. `is_problem` is whether the line itself can't
    /// be converted, and isn't only part of something that can't.
    pub(super) fn of(line: &str, is_problem: bool) -> impl Iterator<Item = Self> {
        let command = line.strip_prefix("<<").map(str::trim_start);
        let is = |name: &str| command.is_some_and(|command| command.starts_with(name));
        let is_visited = line.contains("visited(") || line.contains("visited_count(");
        let is_group = line.starts_with("=>");
        let is_once = !is_group && line.contains("<<once");
        let is_when = is_problem && line.starts_with("when:");
        let is_computed_jump = is("jump") && line.contains('{');
        let is_calculation = is_problem
            && !(is_visited || is_group || is_once || is_when || is("jump"))
            && (is("set") || line.contains("<<if") || is("elseif") || line.contains('{'));
        [
            (is_visited, Self::Visited),
            (is_once, Self::Once),
            (is_calculation, Self::Calculation),
            (line.starts_with("->"), Self::Option),
            (is_group, Self::LineGroup),
            (is_when, Self::When),
            (is("detour") || is("return"), Self::Detour),
            (is_computed_jump, Self::ComputedJump),
        ]
        .into_iter()
        .filter_map(|(is_used, pattern)| is_used.then_some(pattern))
    }

    /// The heading of its section.
    pub(super) const fn title(self) -> &'static str {
        match self {
            Self::Visited => "Visited nodes",
            Self::Once => "Once",
            Self::Calculation => "Calculations",
            Self::Option => "Options",
            Self::LineGroup => "Line groups",
            Self::When => "When",
            Self::Detour => "Detours",
            Self::ComputedJump => "Computed jumps",
        }
    }
}
