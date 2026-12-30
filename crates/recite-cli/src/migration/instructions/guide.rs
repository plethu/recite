//! Format-specific presentation for migration guides.
use std::borrow::Cow;

use recite_import::MigrationRemedy;

use super::Family;

/// What depends on the tool that a script is from.
pub(super) struct Guide {
    pub(super) tool: &'static str,
    id_tag: Option<(&'static str, &'static str)>,
    /// Every pattern, each under its own heading.
    pub(super) patterns: &'static str,
}

impl Guide {
    pub(super) fn of(family: Family) -> Option<Self> {
        let (id_tag, patterns) = match family {
            Family::Ink => (Some(("an `#id:` tag", "#id:")), include_str!("ink.md")),
            Family::Twee => (None, include_str!("twine.md")),
            Family::Yarn => (Some(("a `#line:` tag", "#line:")), include_str!("yarn.md")),
            Family::Json | Family::Csv | Family::Articy => return None,
        };
        Some(Self {
            tool: family.tool(),
            id_tag,
            patterns,
        })
    }

    pub(super) fn ids(&self) -> Cow<'static, str> {
        match self.id_tag {
            Some((description, tag)) => ids_from(description, tag).into(),
            None => "Leave the ID out of each new line and choice.".into(),
        }
    }
}

/// How to give a line its ID from `a_tag`, which starts with `tag`.
fn ids_from(a_tag: &str, tag: &str) -> String {
    format!(
        "If a line has {a_tag}, use the tag as its ID, in lower case. If it starts with a digit,\n   \
         put `_` before it. `{tag}Loaf` becomes `@loaf`, and `{tag}0e3d` becomes `@_0e3d`.\n\
         5. If a line has no tag, or its ID is already taken, leave the ID out."
    )
}

pub(super) const fn heading(remedy: MigrationRemedy) -> Option<&'static str> {
    Some(match remedy {
        MigrationRemedy::Visited => "Visited nodes",
        MigrationRemedy::Once => "Once",
        MigrationRemedy::Sequence => "Sequences",
        MigrationRemedy::Calculation => "Calculations",
        MigrationRemedy::Option => "Options",
        MigrationRemedy::Choice => "Choices",
        MigrationRemedy::LineGroup => "Line groups",
        MigrationRemedy::When => "When",
        MigrationRemedy::Detour => "Detours",
        MigrationRemedy::Tunnel => "Tunnels",
        MigrationRemedy::Thread => "Threads",
        MigrationRemedy::KnotWithParameters => "Knots with parameters",
        MigrationRemedy::ComputedJump => "Computed jumps",
        MigrationRemedy::Random => "Random choices",
        MigrationRemedy::Link => "Links",
        MigrationRemedy::ComputedLink => "Links that depend on the story",
        MigrationRemedy::Included => "Included passages",
        MigrationRemedy::Media => "Sound and pictures",
        MigrationRemedy::Question => "Questions with typed answers",
        _ => return None,
    })
}
