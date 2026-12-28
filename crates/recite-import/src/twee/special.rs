//! The passages that a story format uses for something other than the story.
use super::Read;
use super::format::Format;
use super::passage::Passage;
use super::story::Story;
use super::syntax::{ItemKind, visit};
use crate::script::syntax::{Node, Problem, Script, Statement, StatementKind};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Special {
    /// It's about the whole story, which Recite keeps in the project.
    Story,
    /// It plays before the story starts.
    Startup,
    Script,
    Style,
    /// It shows around the other passages.
    Interface,
}

impl Special {
    pub(super) fn of(format: Format, passage: &Passage<'_>) -> Option<Self> {
        let has = |tag: &str| passage.tags.iter().any(|own| own.eq_ignore_ascii_case(tag));
        let title = &*passage.title;
        Some(match title {
            "StoryTitle" | "StoryData" | "StoryAuthor" | "StorySettings" | "StoryIncludes" => {
                Self::Story
            }
            "StoryInit" => Self::Startup,
            "PassageDone" | "PassageFooter" | "PassageHeader" | "PassageReady" | "StoryBanner"
            | "StoryCaption" | "StoryDisplayTitle" | "StoryInterface" | "StoryMenu"
            | "StoryShare" | "StorySubtitle" => Self::Interface,
            _ if has("script") || has("widget") => Self::Script,
            _ if has("stylesheet") => Self::Style,
            _ if format != Format::Harlowe => return None,
            _ if has("startup") => Self::Startup,
            _ if has("header") || has("footer") => Self::Interface,
            _ => return None,
        })
    }

    pub(super) const fn is_read(self) -> bool {
        matches!(self, Self::Startup)
    }

    pub(super) fn add<'a>(self, read: Read<'a>, story: &Story<'a>, script: &mut Script<'a>) {
        let Read { passage, items, .. } = read;
        let Passage {
            at, title, body, ..
        } = passage;
        let detail = match self {
            Self::Story => return,
            Self::Startup => {
                let mut statements = Vec::new();
                visit(&items, &mut |item| {
                    let detail = match &item.kind {
                        ItemKind::Logic(source) => {
                            let kind = StatementKind::Declare(story.declaration(&title, source));
                            match kind {
                                StatementKind::Declare(Err(detail)) => detail,
                                kind => {
                                    statements.push(Statement::on(item.at, kind));
                                    return;
                                }
                            }
                        }
                        ItemKind::If(_) | ItemKind::Effect(_) | ItemKind::Unsupported(_) => {
                            "Do this in your game before the dialogue starts.".to_owned()
                        }
                        _ => return,
                    };
                    script.losses.push(Problem::new(item.at, detail));
                });
                if !statements.is_empty() {
                    script.nodes.push(Node {
                        title,
                        at,
                        headers: Vec::new(),
                        conditions: Vec::new(),
                        lines: body.lines,
                        body: statements,
                        problems: Vec::new(),
                    });
                }
                return;
            }
            Self::Script => "Recite doesn't run scripts. Do what this passage does in your game.",
            Self::Style => "Recite leaves out stylesheets. Style the dialogue in your game.",
            Self::Interface => {
                "Twine shows this passage around other passages. Show it in your game instead."
            }
        };
        if !body.text.trim().is_empty() {
            script.losses.push(Problem::new(at, detail));
        }
    }
}
