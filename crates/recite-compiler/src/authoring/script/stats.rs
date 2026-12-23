//! Word counts for budgeting a script, and the longest runs of lines the player sits through
//! without a choice.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::mem;

use unicode_segmentation::UnicodeSegmentation;

mod loops;

use loops::LoopId;

use super::{Script, ScriptEntry, ScriptLine, ScriptSpeaker, ScriptTarget, Wording};

/// Words a minute read aloud: the average for oral reading of English text in Brysbaert, "How
/// many words do we read per minute?", Journal of Memory and Language 109 (2019).
pub const READ_ALOUD_WORDS_PER_MINUTE: u32 = 183;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct WordCount {
    pub lines: usize,
    pub words: usize,
}

impl WordCount {
    fn add(self, other: Self) -> Self {
        Self {
            lines: self.lines + other.lines,
            words: self.words + other.words,
        }
    }

    /// Words first, then lines: how stretches are compared.
    fn length(self) -> (usize, usize) {
        (self.words, self.lines)
    }

    /// Seconds to read the words aloud at `words_per_minute`, rounded up.
    #[must_use]
    pub fn seconds_at(self, words_per_minute: u32) -> usize {
        let pace = usize::try_from(words_per_minute.max(1)).unwrap_or(usize::MAX);
        self.words.saturating_mul(60).div_ceil(pace)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct SpeakerWords {
    /// `None` for lines without a speaker.
    pub speaker: Option<ScriptSpeaker>,
    pub count: WordCount,
}

/// A run of lines between a conversation's start or a choice and the next choice or end.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct Stretch {
    /// The block the run starts in: a conversation's start or a choice's target.
    pub block: String,
    pub first: String,
    pub last: String,
    pub count: WordCount,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct ScriptStats {
    /// Most words first.
    pub speakers: Vec<SpeakerWords>,
    /// The words of the player's choices.
    pub choices: WordCount,
    /// Lines and choices together.
    pub total: WordCount,
    /// The longest stretch from each place one can start, most words first.
    pub stretches: Vec<Stretch>,
}

impl Script {
    /// Word counts per speaker, and the `longest` longest stretches without a choice.
    ///
    /// A stretch is measured along its longest path: through the longer arm of each branch and
    /// on through jumps. A stretch starts at each choice's target and at each block nothing
    /// jumps to.
    #[must_use]
    pub fn stats(&self, longest: usize) -> ScriptStats {
        let mut speakers = BTreeMap::<Option<&str>, SpeakerWords>::new();
        let mut choices = WordCount::default();
        for block in &self.blocks {
            visit(&block.entries, &mut |entry| match entry {
                Visited::Line(line) => {
                    let tally = speakers
                        .entry(line.speaker.as_ref().map(|speaker| speaker.id.as_str()))
                        .or_insert_with(|| SpeakerWords {
                            speaker: line.speaker.clone(),
                            count: WordCount::default(),
                        });
                    tally.count = tally.count.add(line_count(line));
                }
                Visited::Choice(wording) => {
                    choices = choices.add(WordCount {
                        lines: 1,
                        words: words(wording),
                    });
                }
            });
        }
        let mut speakers = speakers.into_values().collect::<Vec<_>>();
        speakers.sort_by_key(|tally| Reverse(tally.count.words));
        let total = speakers
            .iter()
            .fold(choices, |total, speaker| total.add(speaker.count));
        ScriptStats {
            speakers,
            choices,
            total,
            stretches: self.longest_stretches(longest),
        }
    }

    fn longest_stretches(&self, longest: usize) -> Vec<Stretch> {
        let blocks = self
            .blocks
            .iter()
            .map(|block| (block.id.as_str(), block.entries.as_slice()))
            .collect::<BTreeMap<_, _>>();
        let mut jumped_to = BTreeSet::new();
        let mut chosen = BTreeSet::new();
        for block in &self.blocks {
            targets(&block.entries, &mut jumped_to, &mut chosen);
        }
        let jumps = self
            .blocks
            .iter()
            .map(|block| {
                let mut jumps = BTreeSet::new();
                targets(&block.entries, &mut jumps, &mut BTreeSet::new());
                (block.id.as_str(), jumps)
            })
            .collect();
        let mut walker = Walker {
            blocks,
            loops: loops::loops(&jumps),
            within: None,
            memo: BTreeMap::new(),
        };
        let mut seen = BTreeSet::new();
        let mut stretches = self
            .blocks
            .iter()
            .map(|block| block.id.as_str())
            .filter(|id| chosen.contains(id) || !jumped_to.contains(id))
            .filter_map(|id| {
                let path = walker.block(id)?;
                Some(Stretch {
                    block: id.to_owned(),
                    first: path.first?.to_owned(),
                    last: path.last?.to_owned(),
                    count: path.count,
                })
            })
            .filter(|stretch| seen.insert((stretch.first.clone(), stretch.last.clone())))
            .collect::<Vec<_>>();
        stretches.sort_by_key(|stretch| Reverse(stretch.count.length()));
        stretches.truncate(longest);
        stretches
    }
}

enum Visited<'a> {
    Line(&'a ScriptLine),
    Choice(&'a Wording),
}

fn visit<'a>(entries: &'a [ScriptEntry], each: &mut impl FnMut(Visited<'a>)) {
    for entry in entries {
        match entry {
            ScriptEntry::Line(line) => each(Visited::Line(line)),
            ScriptEntry::Prompt { line, choices } => {
                if let Some(line) = line {
                    each(Visited::Line(line));
                }
                for choice in choices {
                    each(Visited::Choice(&choice.wording));
                }
            }
            ScriptEntry::If {
                then, otherwise, ..
            } => {
                visit(then, each);
                visit(otherwise, each);
            }
            ScriptEntry::Match { arms, .. } => {
                for arm in arms {
                    visit(&arm.entries, each);
                }
            }
            ScriptEntry::Effect { .. } | ScriptEntry::Jump(_) => {}
        }
    }
}

fn targets<'a>(
    entries: &'a [ScriptEntry],
    jumped_to: &mut BTreeSet<&'a str>,
    chosen: &mut BTreeSet<&'a str>,
) {
    for entry in entries {
        match entry {
            ScriptEntry::Jump(ScriptTarget::Block(id)) => {
                jumped_to.insert(id);
            }
            ScriptEntry::Prompt { choices, .. } => {
                for choice in choices {
                    if let ScriptTarget::Block(id) = &choice.target {
                        chosen.insert(id);
                    }
                }
            }
            ScriptEntry::If {
                then, otherwise, ..
            } => {
                targets(then, jumped_to, chosen);
                targets(otherwise, jumped_to, chosen);
            }
            ScriptEntry::Match { arms, .. } => {
                for arm in arms {
                    targets(&arm.entries, jumped_to, chosen);
                }
            }
            ScriptEntry::Line(_)
            | ScriptEntry::Effect { .. }
            | ScriptEntry::Jump(ScriptTarget::End) => {}
        }
    }
}

fn words(wording: &Wording) -> usize {
    wording
        .forms
        .first()
        .map_or(0, |form| form.unicode_words().count())
}

fn line_count(line: &ScriptLine) -> WordCount {
    WordCount {
        lines: 1,
        words: words(&line.wording),
    }
}

/// Lines along one path, in order.
#[derive(Clone, Copy, Debug, Default)]
struct Path<'a> {
    count: WordCount,
    first: Option<&'a str>,
    last: Option<&'a str>,
}

impl<'a> Path<'a> {
    fn then(self, next: Self) -> Self {
        Self {
            count: self.count.add(next.count),
            first: self.first.or(next.first),
            last: next.last.or(self.last),
        }
    }

    fn line(line: &'a ScriptLine) -> Self {
        Self {
            count: line_count(line),
            first: Some(&line.id),
            last: Some(&line.id),
        }
    }
}

fn longer<'a>(a: Option<Path<'a>>, b: Option<Path<'a>>) -> Option<Path<'a>> {
    match (a, b) {
        (Some(a), Some(b)) => Some(if b.count.length() > a.count.length() {
            b
        } else {
            a
        }),
        (a, b) => a.or(b),
    }
}

/// The longest paths through a run of entries: one that stops inside it, at a choice, a jump's
/// destination stopping or the end, and one that carries on past its last entry.
struct Walk<'a> {
    stopped: Option<Path<'a>>,
    open: Option<Path<'a>>,
}

/// Walks each block once. A jump back into the loop being walked adds nothing more, so every
/// block in a loop counts the same way whichever block the walk starts from.
struct Walker<'a> {
    blocks: BTreeMap<&'a str, &'a [ScriptEntry]>,
    loops: BTreeMap<&'a str, LoopId>,
    /// The loop of the block being walked.
    within: Option<LoopId>,
    memo: BTreeMap<&'a str, Option<Path<'a>>>,
}

impl<'a> Walker<'a> {
    /// The longest path from the start of block `id` to a choice or the end of the conversation.
    fn block(&mut self, id: &'a str) -> Option<Path<'a>> {
        if let Some(path) = self.memo.get(id) {
            return *path;
        }
        let entries = self.blocks.get(id).copied()?;
        let within = mem::replace(&mut self.within, self.loops.get(id).copied());
        let walk = self.entries(entries);
        self.within = within;
        // Running off a block's last entry ends the conversation.
        let path = longer(walk.stopped, walk.open);
        self.memo.insert(id, path);
        path
    }

    fn entries(&mut self, entries: &'a [ScriptEntry]) -> Walk<'a> {
        let mut stopped = None;
        let mut open = Some(Path::default());
        for entry in entries {
            let Some(before) = open else { break };
            match entry {
                ScriptEntry::Line(line) => open = Some(before.then(Path::line(line))),
                ScriptEntry::Prompt { line, .. } => {
                    let asked = line
                        .as_ref()
                        .map_or(before, |line| before.then(Path::line(line)));
                    stopped = longer(stopped, Some(asked));
                    open = None;
                }
                ScriptEntry::Jump(ScriptTarget::End) => {
                    stopped = longer(stopped, Some(before));
                    open = None;
                }
                ScriptEntry::Jump(ScriptTarget::Block(id)) => {
                    let onward = if self.within.is_some()
                        && self.loops.get(id.as_str()).copied() == self.within
                    {
                        Path::default()
                    } else {
                        self.block(id).unwrap_or_default()
                    };
                    stopped = longer(stopped, Some(before.then(onward)));
                    open = None;
                }
                ScriptEntry::If {
                    then, otherwise, ..
                } => {
                    let arms = [self.entries(then), self.entries(otherwise)];
                    (stopped, open) = branch(before, stopped, &arms);
                }
                ScriptEntry::Match { arms, .. } => {
                    let arms = arms
                        .iter()
                        .map(|arm| self.entries(&arm.entries))
                        .collect::<Vec<_>>();
                    (stopped, open) = branch(before, stopped, &arms);
                }
                ScriptEntry::Effect { .. } => {}
            }
        }
        Walk { stopped, open }
    }
}

fn branch<'a>(
    before: Path<'a>,
    stopped: Option<Path<'a>>,
    arms: &[Walk<'a>],
) -> (Option<Path<'a>>, Option<Path<'a>>) {
    arms.iter().fold((stopped, None), |(stopped, open), arm| {
        (
            longer(stopped, arm.stopped.map(|path| before.then(path))),
            longer(open, arm.open.map(|path| before.then(path))),
        )
    })
}
