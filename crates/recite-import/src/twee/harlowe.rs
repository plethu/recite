//! Harlowe's macros and markup.
use super::builtin::{HarloweMacro, harlowe as builtin};
use super::reader::{Items, Reader, Until};
use super::scan::{outside, parts, quoted, variable_len};
use super::sugarcube::{STAYS, picked};
use super::syntax::{Asks, Branch, Item, ItemKind, Link};
use crate::script::syntax::{Problem, SourceLine};

pub(super) const STYLES: &[(&str, &str)] = &[
    ("''", "b"),
    ("//", "i"),
    ("**", "b"),
    ("*", "i"),
    ("~~", "s"),
    ("^^", "sup"),
];

pub(super) struct Macro<'a> {
    kind: HarloweMacro,
    name: &'a str,
    args: &'a str,
    len: usize,
}

impl<'a> Macro<'a> {
    fn read(text: &'a str) -> Option<Self> {
        let inner = text.strip_prefix('(')?;
        let is_name =
            |character: char| character.is_ascii_alphanumeric() || "-_".contains(character);
        let (name, after) = inner.split_at(inner.find(|character| !is_name(character))?);
        if !after.starts_with(':') {
            return None;
        }
        let kind = builtin(&name.replace(['-', '_'], "").to_ascii_lowercase())?;
        let args = &inner[name.len() + 1..];
        let end = outside(args, |rest| rest.starts_with(')'))?;
        Some(Self {
            kind,
            name,
            args: args[..end].trim(),
            len: "(:)".len() + name.len() + end,
        })
    }

    /// What it's given, without the commas between.
    fn values(&self) -> Vec<&'a str> {
        parts(self.args, &[','])
    }
}

pub(super) fn has_macro(text: &str) -> bool {
    let mut starts = text.match_indices('(');
    starts.any(|(at, _)| Macro::read(&text[at..]).is_some())
}

/// The text that `value` is, or `value` itself when that's worked out.
fn plain(value: &str) -> &str {
    match quoted(value) {
        Some((text, "")) => text,
        _ => value,
    }
}

pub(super) fn read<'a>(reader: &mut Reader<'a>, items: &mut Items<'a>) -> bool {
    let rest = reader.rest();
    let at = reader.at();
    match rest.as_bytes()[0] {
        b'(' => {
            let Some(found) = Macro::read(rest) else {
                return false;
            };
            reader.offset += found.len;
            reader.harlowe_macro(at, &found, items);
        }
        b'$' | b'_' => {
            let is_in_word = reader.body.text[..reader.offset].ends_with(char::is_alphanumeric);
            // Harlowe's properties have a `'s`, and a dot only ends the sentence.
            let Some(len) = variable_len(rest).filter(|_| rest.starts_with('$') || !is_in_word)
            else {
                return false;
            };
            let end = rest[..len].find(['.', '[']).unwrap_or(len);
            reader.offset += end;
            // A variable before a hook has a style in it.
            if rest[end..].starts_with('[') && !rest[end..].starts_with("[[") {
                reader.lose_looks(at, &rest[..end]);
            } else {
                items.push(at, ItemKind::Show(&rest[..end]));
            }
        }
        b'[' => {
            let hook = reader.hook(at);
            items.append(hook);
        }
        b'{' => {
            reader.offset += 1;
            let joined = std::mem::replace(&mut reader.joins_lines, true);
            items.append(reader.items(Until::Collapsed));
            reader.joins_lines = joined;
            reader.offset += usize::from(!reader.rest().is_empty());
        }
        b'`' => {
            let mark = &rest[..rest.len() - rest.trim_start_matches('`').len()];
            let inner = &rest[mark.len()..];
            let Some(end) = inner.find(mark) else {
                return false;
            };
            items.text(at, &inner[..end]);
            reader.offset += end + 2 * mark.len();
        }
        b'|' => return reader.named_hook(at, items),
        _ => return reader.is_line_start() && reader.line_mark(),
    }
    true
}

impl<'a> Reader<'a> {
    /// Skips what a line starts with that only changes how it looks.
    fn line_mark(&mut self) -> bool {
        let rest = self.rest();
        let line = rest.lines().next().unwrap_or_default();
        let is_all = |marks: &str| {
            line.trim()
                .chars()
                .all(|character| marks.contains(character))
        };
        let is_rule = line.starts_with("---") && is_all("-");
        let is_layout = line.starts_with(['=', '<']) && is_all("=<>") && line.contains(['<', '>']);
        let bullets = rest.trim_start_matches("0.").trim_start_matches(['#', '*']);
        let len = if is_rule || is_layout {
            line.len()
        } else {
            rest.len() - bullets.len()
        };
        self.offset += len;
        len > 0
    }

    /// The contents of a hook, and any name after it.
    fn hook(&mut self, at: SourceLine<'a>) -> Vec<Item<'a>> {
        self.offset += 1;
        let is_open = self.rest().starts_with("=");
        if is_open {
            self.offset += self.rest().len() - self.rest().trim_start_matches('=').len();
            return self.items(Until::End);
        }
        let items = self.items(Until::Hook);
        if self.rest().is_empty() {
            let problem = Problem::new(at, "This `[` has no `]`.");
            self.problems.push(problem);
            return items;
        }
        self.offset += 1;
        if let Some((name, _)) = self
            .rest()
            .strip_prefix('<')
            .and_then(|rest| rest.split_once('|'))
            && name
                .chars()
                .all(|character| character.is_alphanumeric() || character == '_')
        {
            self.offset += name.len() + "<|".len();
        }
        items
    }

    /// The hook after a macro, if there's one.
    fn attached(&mut self, at: SourceLine<'a>) -> Option<Vec<Item<'a>>> {
        let rest = self.rest();
        let start = rest.trim_start();
        if !start.starts_with('[') || start.starts_with("[[") {
            return None;
        }
        self.offset += rest.len() - start.len();
        Some(self.hook(at))
    }

    /// Reads a hook that starts with its name, as in `|name>[…]`.
    fn named_hook(&mut self, at: SourceLine<'a>, items: &mut Items<'a>) -> bool {
        let inner = &self.rest()[1..];
        let is_name = |character: char| character.is_alphanumeric() || character == '_';
        let end = inner.find(|character| !is_name(character));
        let Some((name, after)) = end.map(|end| inner.split_at(end)) else {
            return false;
        };
        if !(after.starts_with(">[") || after.starts_with(")[")) {
            return false;
        }
        self.offset += name.len() + "|>".len();
        let hook = self.hook(at);
        if after.starts_with('>') {
            items.append(hook);
        } else {
            let detail = "Recite can't hide text and show it later. Write it as a line of its \
                          own, where the story shows it.";
            self.push_from(at, ItemKind::Unsupported(detail.into()), items);
        }
        true
    }

    fn harlowe_macro(&mut self, at: SourceLine<'a>, found: &Macro<'a>, items: &mut Items<'a>) {
        let kind = match &found.kind {
            HarloweMacro::Set | HarloweMacro::Put => {
                for change in found.values() {
                    items.push(at, ItemKind::Logic(change));
                }
                return;
            }
            HarloweMacro::If => self.harlowe_if(at, Asks::Condition(found.args)),
            HarloweMacro::Unless => self.harlowe_if(at, Asks::Not(found.args)),
            HarloweMacro::ElseIf | HarloweMacro::Else => {
                self.attached(at);
                let detail = format!("Put this `({}:)` straight after its `(if:)`.", found.name);
                ItemKind::Unsupported(detail.into())
            }
            HarloweMacro::Print => ItemKind::Show(found.args),
            HarloweMacro::GoTo => ItemKind::GoTo(plain(found.args).into()),
            HarloweMacro::LinkGoTo | HarloweMacro::LinkRevealGoTo | HarloweMacro::Link => {
                self.harlowe_link(at, found)
            }
            HarloweMacro::TextStyle | HarloweMacro::Looks => {
                self.looks(at, found, items);
                return;
            }
            HarloweMacro::Unsupported(detail) => {
                self.attached(at);
                ItemKind::Unsupported((*detail).into())
            }
        };
        self.push_from(at, kind, items);
    }

    fn harlowe_if(&mut self, at: SourceLine<'a>, asks: Asks<'a>) -> ItemKind<'a> {
        let mut branches = Vec::new();
        let mut next = Some((at, asks));
        while let Some((branch_at, asks)) = next.take() {
            let Some(items) = self.attached(branch_at) else {
                let detail = "This condition has no `[` after it.";
                return ItemKind::Unsupported(detail.into());
            };
            branches.push(Branch {
                at: branch_at,
                asks,
                items,
            });
            if asks == Asks::Nothing {
                break;
            }
            let rest = self.rest();
            let start = rest.trim_start();
            let Some(found) = Macro::read(start) else {
                break;
            };
            let asks = match found.kind {
                HarloweMacro::ElseIf => Asks::Condition(found.args),
                HarloweMacro::Else => Asks::Nothing,
                _ => break,
            };
            self.offset += rest.len() - start.len();
            next = Some((self.at(), asks));
            self.offset += found.len;
        }
        ItemKind::If(branches)
    }

    fn harlowe_link(&mut self, at: SourceLine<'a>, found: &Macro<'a>) -> ItemKind<'a> {
        let values = found.values();
        let Some(text) = values.first().map(|text| plain(text)) else {
            return ItemKind::Unsupported("This link has no text.".into());
        };
        let target = match (&found.kind, values.get(1)) {
            (HarloweMacro::Link, _) => "",
            (_, Some(target)) => plain(target),
            (_, None) => text,
        };
        let link = Link {
            source: text,
            label: self.label(at, text),
            target: target.into(),
            actions: Vec::new(),
            needs: None,
        };
        let has_hook = !matches!(found.kind, HarloweMacro::LinkGoTo);
        let actions = has_hook.then(|| self.attached(at)).flatten();
        match actions {
            None if target.is_empty() => ItemKind::Unsupported(STAYS.into()),
            actions => picked(link, actions.unwrap_or_default()),
        }
    }

    /// Reads a macro that changes how a hook looks, any more that are added to it, and the hook.
    fn looks(&mut self, at: SourceLine<'a>, first: &Macro<'a>, items: &mut Items<'a>) {
        let mut style = self.look(at, first);
        while let Some(rest) = self.rest().trim_start().strip_prefix('+') {
            let start = rest.trim_start();
            let Some(found) = Macro::read(start) else {
                break;
            };
            self.offset = self.body.text.len() - start.len() + found.len;
            style = style.or(self.look(at, &found));
        }
        if let Some(name) = style {
            self.turn(items, name, true);
        }
        items.append(self.attached(at).unwrap_or_default());
        if let Some(name) = style {
            self.turn(items, name, false);
        }
    }

    fn look(&mut self, at: SourceLine<'a>, found: &Macro<'a>) -> Option<&'static str> {
        const LOOKS: [(&str, &str); 8] = [
            ("bold", "b"),
            ("strong", "b"),
            ("italic", "i"),
            ("emphasis", "i"),
            ("underline", "u"),
            ("strike", "s"),
            ("subscript", "sub"),
            ("superscript", "sup"),
        ];
        let style = plain(found.args).to_ascii_lowercase();
        if matches!(found.kind, HarloweMacro::TextStyle)
            && let Some((_, name)) = LOOKS.iter().find(|(look, _)| *look == style)
        {
            return Some(name);
        }
        self.lose_looks(at, &format!("({}:)", found.name));
        None
    }

    pub(super) fn lose_looks(&mut self, at: SourceLine<'a>, style: &str) {
        let detail = format!("Recite leaves out `{style}`. To style the text, use a markup tag.");
        self.lose(at, detail);
    }
}
