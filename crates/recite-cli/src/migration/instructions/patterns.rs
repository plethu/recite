//! What to write in Recite for something it doesn't have.
use crate::migration::Family;

/// Each has a section in the instructions for the tools that have it.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Pattern {
    Visited,
    Once,
    Sequence,
    Calculation,
    Option,
    Choice,
    LineGroup,
    When,
    Detour,
    Tunnel,
    Thread,
    KnotWithParameters,
    ComputedJump,
}

impl Pattern {
    /// The ones for a line of a script from `family`. `is_problem` is whether the line itself
    /// can't be converted, and isn't only part of something that can't.
    pub(super) fn of(family: Family, line: &str, is_problem: bool) -> Vec<Self> {
        let patterns = match family {
            Family::Ink => ink(line, is_problem),
            _ => yarn(line, is_problem),
        };
        let used = patterns.into_iter().filter(|(is_used, _)| *is_used);
        used.map(|(_, pattern)| pattern).collect()
    }

    /// The heading of its section.
    pub(super) const fn title(self) -> &'static str {
        match self {
            Self::Visited => "Visited nodes",
            Self::Once => "Once",
            Self::Sequence => "Sequences",
            Self::Calculation => "Calculations",
            Self::Option => "Options",
            Self::Choice => "Choices",
            Self::LineGroup => "Line groups",
            Self::When => "When",
            Self::Detour => "Detours",
            Self::Tunnel => "Tunnels",
            Self::Thread => "Threads",
            Self::KnotWithParameters => "Knots with parameters",
            Self::ComputedJump => "Computed jumps",
        }
    }
}

fn yarn(line: &str, is_problem: bool) -> Vec<(bool, Pattern)> {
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
    vec![
        (is_visited, Pattern::Visited),
        (is_once, Pattern::Once),
        (is_calculation, Pattern::Calculation),
        (line.starts_with("->"), Pattern::Option),
        (is_group, Pattern::LineGroup),
        (is_when, Pattern::When),
        (is("detour") || is("return"), Pattern::Detour),
        (is_computed_jump, Pattern::ComputedJump),
    ]
}

fn ink(line: &str, is_problem: bool) -> Vec<(bool, Pattern)> {
    let is_choice = line.starts_with(['*', '+']);
    let is_thread = line.starts_with("<-");
    // A divert to a variable, or with values, or to somewhere that comes back.
    let (before, divert) = line.split_once("->").unwrap_or((line, ""));
    let is_tunnel = divert.contains("->");
    let is_divert = is_problem && line.contains("->") && !is_tunnel;
    let has_values = is_divert && divert.contains('(');
    let is_sequence = before.contains('{') && is_sequence(before);
    let has_braces = is_problem && before.contains('{') && !is_sequence;
    let is_calculation = has_braces || is_problem && line.starts_with('~');
    let is_computed_jump = is_divert && !(has_values || has_braces || is_sequence);
    vec![
        (is_sequence, Pattern::Sequence),
        (is_calculation && !is_choice, Pattern::Calculation),
        (is_choice, Pattern::Choice),
        (is_tunnel, Pattern::Tunnel),
        (is_thread, Pattern::Thread),
        (has_values, Pattern::KnotWithParameters),
        (is_computed_jump, Pattern::ComputedJump),
    ]
}

/// Whether any braces in `text` choose one text after another, not by a condition.
fn is_sequence(text: &str) -> bool {
    const WORDS: [&str; 4] = ["stopping", "shuffle", "cycle", "once"];
    text.split('{').skip(1).any(|inner| {
        let inner = inner.split_once('}').map_or(inner, |(inner, _)| inner);
        let inner = inner.trim_start();
        inner.starts_with(['&', '~', '!', '$'])
            || WORDS.iter().any(|word| inner.starts_with(word))
            || inner.contains('|') && !inner.contains(':')
    })
}
